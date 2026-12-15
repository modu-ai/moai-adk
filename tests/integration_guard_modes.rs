//! SPEC-20261213-integration-guard-modes, the baseline pins: what the integration branch guard,
//! the hook text and the hook install do before the guard modes exist. With no mode record every
//! refusal is these words (AC-1), neither the hook install nor `moai update` writes a mode record
//! (AC-10) and the shipped hook text is these bytes (AC-11). Every test runs a real git and the
//! built binary in a temporary repository and a temporary HOME; nothing here touches a real
//! repository, hook or ledger.
//!
//! The repository: `a` is the first commit and `Integ` points at it; `lane` points at `b`, a child
//! of `a`; `d` is a child of `b` and `x` a commit with no history in common with them. The primary
//! worktree is detached.

#![cfg(unix)]

mod common;

use common::home::TempHome;
use common::CleanEnv;
use moai_cli::card::guard;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const INTEG: &str = "Integ";
const ZERO: &str = "0000000000000000000000000000000000000000";
/// The mode record of SPEC D-1, in the common git folder.
const MODE_RECORD: &str = guard::mode::MODE_RECORD;
/// The sha256 of the hook text at the base revision (AC-11).
const HOOK_SHA256: &str = "b45b7a938b0f9790c6f8558da16a513a2b3f485f9bbf07965bd189a1b97feac7";

/// The frame the guard puts around the reason of a refusal.
fn refusal(why: &str) -> String {
    format!(
        "moai ref guard refused: {why}. The integration branch `Integ` moves only through the \
         landing command (`moai card land`), which writes the intent record this guard checks."
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn git_executable() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|p| p.is_file())
        .expect("a git on PATH")
}

fn path_var() -> String {
    std::env::join_paths([
        git_executable().parent().unwrap().to_path_buf(),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
    ])
    .unwrap()
    .to_string_lossy()
    .into_owned()
}

/// The profile of a project that names `branch` as its integration branch.
fn write_profile(project: &Path, branch: &str) {
    write_work_flow(
        project,
        serde_json::json!({"flow": "next-flow", "integration_branch": branch}),
    );
}

/// [`write_profile`] with a `work_flow.guard` declaration.
fn write_profile_with_guard(project: &Path, branch: &str, guard: Value) {
    write_work_flow(
        project,
        serde_json::json!({"flow": "next-flow", "integration_branch": branch, "guard": guard}),
    );
}

fn write_work_flow(project: &Path, work_flow: Value) {
    let cfg = moai_cli::state_root::path(project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(
        &cfg,
        serde_json::json!({
            "schema_version": 1, "project_id": "demo", "purpose": "fixture", "tools": ["rust"],
            "development_methods": ["sdd"], "hosts": ["claude"], "work_flow": work_flow,
        })
        .to_string(),
    )
    .unwrap();
}

struct Fx {
    home: TempHome,
    dir: tempfile::TempDir,
    repo: PathBuf,
    a: String,
    b: String,
    d: String,
    x: String,
}

impl Fx {
    /// The repository of the module comment, with no record and no hook.
    fn new() -> Self {
        let home = TempHome::new();
        let dir = tempfile::Builder::new()
            .prefix("moai-test-modes-")
            .tempdir()
            .unwrap();
        let repo = dir.path().join("r");
        fs::create_dir_all(&repo).unwrap();
        let mut fx = Fx {
            home,
            dir,
            repo: repo.clone(),
            a: String::new(),
            b: String::new(),
            d: String::new(),
            x: String::new(),
        };
        fx.git(&repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join("a.txt"), "a\n").unwrap();
        fx.git(&repo, &["add", "a.txt"]);
        fx.git(&repo, &["commit", "-q", "-m", "init"]);
        fx.a = fx.git(&repo, &["rev-parse", "HEAD"]);
        let a = fx.a.clone();
        fx.b = fx.commit_tree(&a, &[&a], "lane head");
        let b = fx.b.clone();
        fx.d = fx.commit_tree(&a, &[&b], "after the lane head");
        fx.x = fx.commit_tree(&a, &[], "no history in common");
        fx.git(&repo, &["branch", INTEG, &a]);
        fx.git(&repo, &["branch", "lane", &b]);
        fx.git(&repo, &["checkout", "-q", "--detach"]);
        fx
    }

    /// Protects `Integ`: the record, the hook text and the `moai` of this build where the hook
    /// looks when none is on the path.
    fn protect(&self) {
        let record = self.common().join(guard::RECORD_FILE);
        fs::create_dir_all(record.parent().unwrap()).unwrap();
        fs::write(record, "refs/heads/Integ\n").unwrap();
        let hooks = self.common().join("hooks");
        fs::create_dir_all(&hooks).unwrap();
        common::write_executable(&hooks.join("reference-transaction"), guard::hook_text());
        let bin = self.moai_bin_dir();
        fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(common::MOAI_BIN, bin.join("moai")).unwrap();
    }

    fn guarded() -> Self {
        let fx = Self::new();
        fx.protect();
        fx
    }

    fn moai_bin_dir(&self) -> PathBuf {
        moai_cli::home_root::path(self.home.path()).join("bin")
    }

    fn common(&self) -> PathBuf {
        self.repo.join(".git")
    }

    /// A linked worktree in the folder `name` with `branch` checked out.
    fn worktree(&self, name: &str, branch: &str) -> PathBuf {
        let wt = self.dir.path().join(name);
        self.git(
            &self.repo,
            &["worktree", "add", "-q", wt.to_str().unwrap(), branch],
        );
        wt
    }

    /// `program` in `dir` with a clean environment and the HOME of this fixture.
    fn run_in(&self, program: &Path, dir: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(dir)
            .clean_env()
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("PATH", path_var())
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null");
        cmd
    }

    fn try_git(&self, dir: &Path, args: &[&str]) -> Output {
        self.try_git_with(dir, args, &[])
    }

    /// [`Fx::try_git`] with `env` added.
    fn try_git_with(&self, dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
        self.run_in(&git_executable(), dir)
            .envs(env.iter().copied())
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
            ])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.try_git(dir, args);
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A commit with the tree of `tree_of` and the given parents; no ref moves.
    fn commit_tree(&self, tree_of: &str, parents: &[&str], message: &str) -> String {
        let tree = self.git(&self.repo, &["rev-parse", &format!("{tree_of}^{{tree}}")]);
        let mut args = vec!["commit-tree", tree.as_str()];
        for parent in parents {
            args.push("-p");
            args.push(parent);
        }
        args.push("-m");
        args.push(message);
        self.git(&self.repo, &args)
    }

    /// Every branch with its value and, for a symbolic one, its target.
    fn refs(&self) -> String {
        self.git(
            &self.repo,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname) %(symref)",
                "refs/heads",
            ],
        )
    }

    /// The guard asked directly, with the transaction lines the hook would pass on.
    fn ask(&self, dir: &Path, lines: &str) -> Output {
        let mut child = self
            .run_in(Path::new(common::MOAI_BIN), dir)
            .args(["card", "guard", "prepared"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, lines.as_bytes());
        child.wait_with_output().unwrap()
    }

    /// The guard refuses `lines` with exit 1, and `line` is all it writes to stderr.
    fn assert_guard_says(&self, dir: &Path, lines: &str, line: &str) {
        self.assert_guard_answers(dir, lines, line);
        self.assert_no_mode_record();
    }

    /// [`Fx::assert_guard_says`] with or without a mode record.
    fn assert_guard_answers(&self, dir: &Path, lines: &str, line: &str) {
        let out = self.ask(dir, lines);
        assert_eq!(out.status.code(), Some(1), "{lines}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("{line}\n"),
            "{lines}"
        );
    }

    /// A real git call the hook refuses: no branch changes and the one guard line in git's
    /// stderr is `line`.
    fn assert_git_refused(&self, dir: &Path, args: &[&str], line: &str) {
        self.assert_git_answers_no(dir, args, line);
        self.assert_no_mode_record();
    }

    /// [`Fx::assert_git_refused`] with or without a mode record.
    fn assert_git_answers_no(&self, dir: &Path, args: &[&str], line: &str) {
        let before = self.refs();
        let out = self.try_git(dir, args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success(),
            "git {args:?} was not refused: {stderr}"
        );
        let said: Vec<&str> = stderr
            .lines()
            .filter(|l| l.starts_with("moai ref guard"))
            .collect();
        assert_eq!(said, [line], "git {args:?}: {stderr}");
        assert_eq!(self.refs(), before, "git {args:?} changed a branch");
    }

    /// A real git call that goes through without a word.
    fn assert_git_passes_quietly(&self, dir: &Path, args: &[&str]) {
        let out = self.try_git(dir, args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "git {args:?}: {stderr}");
        assert_eq!(stderr, "", "git {args:?}");
    }

    fn assert_no_mode_record(&self) {
        let record = self.common().join(MODE_RECORD);
        assert!(
            fs::symlink_metadata(&record).is_err(),
            "{} exists",
            record.display()
        );
    }
}

// ---- AC-1: the refusals with no mode record ----------------------------------------------------

/// AC-1: a move the intent record does not allow because there is none: a fast-forward, a
/// non-fast-forward, and a commit and a reset where the branch is checked out.
#[test]
fn ac1_a_move_with_no_intent_is_refused_in_these_words() {
    let fx = Fx::guarded();
    let (a, b, x) = (fx.a.clone(), fx.b.clone(), fx.x.clone());
    let line = refusal("no intent record names this move");

    fx.assert_git_refused(&fx.repo, &["update-ref", "refs/heads/Integ", &b, &a], &line);
    fx.assert_git_refused(&fx.repo, &["update-ref", "refs/heads/Integ", &x, &a], &line);
    fx.assert_git_refused(&fx.repo, &["branch", "-f", INTEG, "lane"], &line);
    fx.assert_guard_says(&fx.repo, &format!("{a} {b} refs/heads/Integ\n"), &line);
    fx.assert_guard_says(&fx.repo, &format!("{a} {x} refs/heads/Integ\n"), &line);

    let wt = fx.worktree("integ-wt", INTEG);
    fx.assert_git_refused(
        &wt,
        &["commit", "-q", "--allow-empty", "-m", "by hand"],
        &line,
    );
    fx.assert_git_refused(&wt, &["reset", "-q", "--hard", &b], &line);
    fx.assert_git_refused(&wt, &["reset", "-q", "--hard", &x], &line);
}

/// AC-1: a create of the protected branch.
#[test]
fn ac1_a_create_is_refused_in_these_words() {
    let fx = Fx::new();
    let a = fx.a.clone();
    fx.git(&fx.repo, &["branch", "-D", INTEG]);
    fx.protect();
    let line = refusal("no intent record names this move");

    fx.assert_git_refused(&fx.repo, &["update-ref", "refs/heads/Integ", &a], &line);
    fx.assert_git_refused(&fx.repo, &["branch", INTEG, "lane"], &line);
    fx.assert_guard_says(&fx.repo, &format!("{ZERO} {a} refs/heads/Integ\n"), &line);
}

/// AC-1: a delete and a rename away, with the branch loose and packed.
#[test]
fn ac1_a_delete_is_refused_in_these_words() {
    let fx = Fx::guarded();
    let a = fx.a.clone();
    let line =
        refusal("the integration branch cannot be deleted, and no intent record allows a deletion");

    fx.assert_git_refused(&fx.repo, &["update-ref", "-d", "refs/heads/Integ"], &line);
    fx.assert_git_refused(&fx.repo, &["branch", "-D", INTEG], &line);
    fx.assert_git_refused(&fx.repo, &["branch", "-m", INTEG, "Gone"], &line);
    fx.assert_guard_says(&fx.repo, &format!("{a} {ZERO} refs/heads/Integ\n"), &line);

    fx.git(&fx.repo, &["pack-refs", "--all"]);
    fx.assert_git_refused(&fx.repo, &["branch", "-D", INTEG], &line);
}

/// AC-1: an intent record that does not fit the move: another new value, another old value,
/// another ref, a move that is no fast-forward and a restore that names another landing.
#[test]
fn ac1_an_intent_that_does_not_fit_is_refused_in_these_words() {
    let fx = Fx::guarded();
    let (a, b, d, x) = (fx.a.clone(), fx.b.clone(), fx.d.clone(), fx.x.clone());
    let common = fx.common();
    let assert_refused = |new: &str, why: String| {
        let line = refusal(&why);
        fx.assert_git_refused(
            &fx.repo,
            &["update-ref", "refs/heads/Integ", new, &a],
            &line,
        );
        fx.assert_guard_says(&fx.repo, &format!("{a} {new} refs/heads/Integ\n"), &line);
    };

    guard::write_intent(&common, "refs/heads/Integ", &a, &d).unwrap();
    assert_refused(
        &b,
        format!("the intent record names refs/heads/Integ {a} -> {d}, not this move ({a} -> {b})"),
    );
    guard::write_intent(&common, "refs/heads/Integ", &b, &d).unwrap();
    assert_refused(
        &d,
        format!("the intent record names refs/heads/Integ {b} -> {d}, not this move ({a} -> {d})"),
    );
    guard::write_intent(&common, "refs/heads/lane", &a, &b).unwrap();
    assert_refused(
        &b,
        format!("the intent record names refs/heads/lane {a} -> {b}, not this move ({a} -> {b})"),
    );
    guard::write_intent(&common, "refs/heads/Integ", &a, &x).unwrap();
    assert_refused(
        &x,
        "the intent record names a move that is not a fast-forward (the current value is not an \
         ancestor of the new one)"
            .to_string(),
    );
    guard::write_restore_intent(&common, "refs/heads/Integ", &a, &x, &b, 7).unwrap();
    assert_refused(
        &x,
        format!("the restore intent names landing {b} of row 7, not this move to {x}"),
    );
}

/// AC-1: a case variant of the protected name, made new or already there.
#[test]
fn ac1_a_case_variant_is_refused_in_these_words() {
    let line = |branch: &str| {
        refusal(&format!(
            "a branch named `{branch}` differs from the integration branch `Integ` only in letter \
             case, and on a case-insensitive file system it would overwrite the branch's own file; \
             the right spelling is `Integ`, which is never created, moved or deleted by hand"
        ))
    };
    let fx = Fx::guarded();
    let b = fx.b.clone();
    // Packed, so that git itself does not refuse the other spelling on a case-insensitive disk.
    fx.git(&fx.repo, &["pack-refs", "--all"]);
    fx.assert_git_refused(&fx.repo, &["branch", "integ"], &line("integ"));
    fx.assert_git_refused(&fx.repo, &["branch", "INTEG"], &line("INTEG"));
    fx.assert_git_refused(&fx.repo, &["branch", "integ/x"], &line("integ/x"));
    fx.assert_git_refused(
        &fx.repo,
        &["update-ref", "refs/heads/integ", &b],
        &line("integ"),
    );
    fx.assert_guard_says(
        &fx.repo,
        &format!("{ZERO} {b} refs/heads/INTEG\n"),
        &line("INTEG"),
    );

    // A variant made before the hook: moving and deleting it.
    let old = Fx::new();
    let (b, d) = (old.b.clone(), old.d.clone());
    old.git(&old.repo, &["pack-refs", "--all"]);
    old.git(&old.repo, &["update-ref", "refs/heads/INTEG", &b]);
    old.git(&old.repo, &["pack-refs", "--all"]);
    old.protect();
    old.assert_git_refused(
        &old.repo,
        &["update-ref", "refs/heads/INTEG", &d],
        &line("INTEG"),
    );
    old.assert_git_refused(&old.repo, &["branch", "-D", "INTEG"], &line("INTEG"));
}

/// AC-1: a symbolic alias of the protected branch, and the branch itself made symbolic.
#[test]
fn ac1_a_symbolic_alias_is_refused_in_these_words() {
    let fx = Fx::guarded();
    let a = fx.a.clone();
    let alias = refusal(
        "`alias` would be an alias of the integration branch `Integ`; an alias is never made, \
         because the name it hides is the branch's own",
    );
    let symbolic = refusal("the integration branch `Integ` cannot be made a symbolic ref");

    fx.assert_git_refused(
        &fx.repo,
        &["symbolic-ref", "refs/heads/alias", "refs/heads/Integ"],
        &alias,
    );
    fx.assert_git_refused(
        &fx.repo,
        &["symbolic-ref", "refs/heads/Integ", "refs/heads/lane"],
        &symbolic,
    );
    fx.assert_guard_says(
        &fx.repo,
        &format!("{ZERO} ref:refs/heads/Integ refs/heads/alias\n"),
        &alias,
    );
    fx.assert_guard_says(
        &fx.repo,
        &format!("{a} ref:refs/heads/lane refs/heads/Integ\n"),
        &symbolic,
    );
}

/// AC-1: a worktree whose profile names another branch gets one more sentence.
#[test]
fn ac1_a_profile_that_names_another_branch_adds_this_sentence() {
    let fx = Fx::guarded();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    let wt = fx.worktree("lane-wt", "lane");
    write_profile(&wt, "Old");
    let line = format!(
        "{} The profile of this worktree names `Old`; the record names `Integ` and wins.",
        refusal("no intent record names this move")
    );

    fx.assert_git_refused(&wt, &["update-ref", "refs/heads/Integ", &b, &a], &line);
    fx.assert_guard_says(&wt, &format!("{a} {b} refs/heads/Integ\n"), &line);
}

/// AC-1: what the hook refuses in shell, a rename onto the branch and a missing program, and what
/// the guard says outside a repository (git's own words follow and are not pinned).
#[test]
fn ac1_the_refusals_before_the_judgement_are_these_words() {
    let fx = Fx::guarded();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    fx.git(&fx.repo, &["branch", "side", &b]);
    fx.assert_git_refused(
        &fx.repo,
        &["branch", "-M", "side", INTEG],
        "moai ref guard refused: this command renames a branch onto the integration branch, and \
         git deletes the source branch before it touches the integration branch; nothing was \
         changed. The integration branch moves only through the landing command (`moai card land`)",
    );

    fs::remove_file(fx.moai_bin_dir().join("moai")).unwrap();
    let looked_in = moai_cli::home_root::path(Path::new("$HOME")).join("bin");
    fx.assert_git_refused(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &format!(
            "moai ref guard refused: the moai program was not found on PATH or in {}, so a change \
             of the integration branch cannot be checked",
            looked_in.display()
        ),
    );

    let outside = fx.dir.path().join("no-repository");
    fs::create_dir_all(&outside).unwrap();
    let ceiling = fs::canonicalize(fx.dir.path()).unwrap();
    let mut child = fx
        .run_in(Path::new(common::MOAI_BIN), &outside)
        .args(["card", "guard", "prepared"])
        .env("GIT_CEILING_DIRECTORIES", ceiling)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    common::feed_stdin(&mut child, format!("{a} {b} refs/heads/Integ\n").as_bytes());
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.starts_with("moai ref guard refused: git cannot find the repository: "),
        "{stderr}"
    );
}

/// AC-1, the other direction: what passes today passes and writes nothing to stderr.
#[test]
fn ac1_what_passes_today_passes_without_a_word() {
    let fx = Fx::guarded();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    let common = fx.common();
    let lane = fx.worktree("lane-wt", "lane");

    // Other branches.
    fx.assert_git_passes_quietly(&fx.repo, &["branch", "other", &a]);
    fx.assert_git_passes_quietly(&lane, &["commit", "-q", "--allow-empty", "-m", "lane work"]);
    // The move the intent record names.
    guard::write_intent(&common, "refs/heads/Integ", &a, &b).unwrap();
    fx.assert_git_passes_quietly(&fx.repo, &["update-ref", "refs/heads/Integ", &b, &a]);
    assert!(!common.join(guard::INTENT_FILE).exists());
    // Packing and gc.
    fx.assert_git_passes_quietly(&fx.repo, &["pack-refs", "--all"]);
    fx.assert_git_passes_quietly(&fx.repo, &["gc", "-q"]);
    // The restore the intent record names.
    guard::write_restore_intent(&common, "refs/heads/Integ", &b, &a, &a, 1).unwrap();
    fx.assert_git_passes_quietly(&fx.repo, &["update-ref", "refs/heads/Integ", &a, &b]);
    assert_eq!(fx.git(&fx.repo, &["rev-parse", "refs/heads/Integ"]), a);
    // An unchanged value, asked directly.
    let out = fx.ask(&fx.repo, &format!("{a} {a} refs/heads/Integ\n"));
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    fx.assert_no_mode_record();
}

// ---- AC-2: a record that cannot be used means enforce ------------------------------------------

/// The fields of a mode record as `card guard-mode --apply` writes them.
fn record(mode: &str, committers: &[&str]) -> Value {
    serde_json::json!({
        "schema": 1,
        "ref": "refs/heads/Integ",
        "mode": mode,
        "committers": committers,
        "applied_at": "2026-12-13T00:00:00Z",
        "permission_reference": "user-pick-1",
    })
}

/// [`record`] with one field replaced.
fn record_with(mode: &str, field: &str, value: Value) -> String {
    let mut text = record(mode, &[]);
    text[field] = value;
    text.to_string()
}

/// The sentence a refusal gets when the mode record cannot be used.
fn unusable(why: &str) -> String {
    format!("The guard mode record `moai/guard-mode` cannot be used ({why}), so enforce applies.")
}

/// A valid JSON record followed by spaces up to `len` bytes.
fn padded(record: &Value, len: usize) -> String {
    let mut text = record.to_string();
    text.push_str(&" ".repeat(len - text.len()));
    text
}

impl Fx {
    fn mode_path(&self) -> PathBuf {
        self.common().join(MODE_RECORD)
    }

    fn write_mode(&self, text: &str) {
        let path = self.mode_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Takes away whatever stands where the mode record goes.
    fn clear_mode(&self) {
        let path = self.mode_path();
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => fs::remove_dir(&path).unwrap(),
            Ok(_) => fs::remove_file(&path).unwrap(),
            Err(_) => {}
        }
    }

    /// A move no intent record names is refused, by git and asked directly, in exactly `line`,
    /// and so is a delete (in the delete's own words plus the same ending).
    fn assert_move_refused_as(&self, line: &str) {
        let (a, b) = (self.a.clone(), self.b.clone());
        self.assert_git_answers_no(
            &self.repo,
            &["update-ref", "refs/heads/Integ", &b, &a],
            line,
        );
        self.assert_guard_answers(&self.repo, &format!("{a} {b} refs/heads/Integ\n"), line);
    }
}

/// AC-2: every record that is not a readable regular file of bounded size with known fields, a
/// known mode and the protected ref is enforce, and the refusal says what is wrong with it. Each
/// case would let the move through if it were read.
#[test]
fn ac2_a_record_that_cannot_be_used_is_enforce_and_named() {
    let fx = Fx::guarded();
    let today = refusal("no intent record names this move");
    let named = |why: &str| format!("{today} {}", unusable(why));
    let fields = "it is not a mode record with known fields";

    let mut missing = record("warn", &[]);
    missing
        .as_object_mut()
        .unwrap()
        .remove("permission_reference");
    let cases = [
        ("warn".to_string(), fields),
        (String::new(), fields),
        (format!("{}x", record("warn", &[])), fields),
        (record_with("warn", "extra", Value::Bool(true)), fields),
        (record_with("warn", "committers", Value::Null), fields),
        (missing.to_string(), fields),
        (
            record_with("warn", "schema", 2.into()),
            "its schema is not 1",
        ),
        (
            record("observe", &[]).to_string(),
            "its mode is not enforce, warn or allow",
        ),
        (
            record("Warn", &[]).to_string(),
            "its mode is not enforce, warn or allow",
        ),
        (
            record_with("warn", "ref", "refs/heads/lane".into()),
            "it names another ref than `refs/heads/Integ`",
        ),
        (
            record_with("warn", "ref", "Integ".into()),
            "it names another ref than `refs/heads/Integ`",
        ),
        (
            record("allow", &[]).to_string(),
            "its committers are not usable: allow needs at least one committer",
        ),
        (
            record("warn", &["nobody"]).to_string(),
            "its committers are not usable: committers must be email addresses",
        ),
        (
            record_with("enforce", "accepted_tip", "abc".into()),
            "its accepted_tip is not a commit id",
        ),
        (
            record_with("enforce", "accepted_tip", "A".repeat(40).into()),
            "its accepted_tip is not a commit id",
        ),
        (
            padded(&record("warn", &[]), 65537),
            "it is larger than 65536 bytes",
        ),
    ];
    for (text, why) in cases {
        fx.write_mode(&text);
        fx.assert_move_refused_as(&named(why));
    }
}

/// AC-2: something else than a regular file where the record goes: a folder, a link to a record
/// that would pass, a pipe (which is never opened) and a file nobody may read.
#[test]
fn ac2_a_folder_a_link_a_pipe_and_an_unreadable_file_are_enforce() {
    use std::os::unix::fs::PermissionsExt;
    let fx = Fx::guarded();
    let today = refusal("no intent record names this move");
    let not_regular = format!("{today} {}", unusable("it is not a regular file"));

    fs::create_dir_all(fx.mode_path()).unwrap();
    fx.assert_move_refused_as(&not_regular);

    fx.clear_mode();
    let elsewhere = fx.dir.path().join("a-warn-record");
    fs::write(&elsewhere, record("warn", &[]).to_string()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, fx.mode_path()).unwrap();
    fx.assert_move_refused_as(&not_regular);

    fx.clear_mode();
    let made = Command::new("mkfifo").arg(fx.mode_path()).status().unwrap();
    assert!(made.success(), "mkfifo");
    fx.assert_move_refused_as(&not_regular);

    fx.clear_mode();
    fx.write_mode(&record("warn", &[]).to_string());
    fs::set_permissions(fx.mode_path(), fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(fx.mode_path()).is_err() {
        // Root reads any file, and then there is nothing to see here.
        fx.assert_move_refused_as(&format!("{today} {}", unusable("it cannot be read")));
    }
    fs::set_permissions(fx.mode_path(), fs::Permissions::from_mode(0o644)).unwrap();
}

/// AC-2, the other direction: a record of exactly the largest size is read, and an enforce record
/// refuses in today's words with nothing added.
#[test]
fn ac2_a_record_of_the_largest_size_is_read() {
    let fx = Fx::guarded();
    let text = padded(&record("enforce", &[]), 65536);
    assert_eq!(text.len(), 65536);
    fx.write_mode(&text);
    fx.assert_move_refused_as(&refusal("no intent record names this move"));
}

/// AC-2: a place for the record that cannot even be looked at is no absent record.
#[test]
fn ac2_a_record_path_that_cannot_be_looked_at_is_named() {
    let common = tempfile::tempdir().unwrap();
    assert_eq!(
        guard::mode::read(common.path(), "refs/heads/Integ"),
        Ok(None)
    );
    // A file where the record's folder goes.
    fs::write(common.path().join("moai"), "x").unwrap();
    assert_eq!(
        guard::mode::read(common.path(), "refs/heads/Integ"),
        Err("it cannot be read".to_string())
    );
}

/// AC-2 (REQ-3): a profile that declares warn switches nothing on: with no record the refusal is
/// today's.
#[test]
fn ac2_a_profile_that_declares_warn_alone_is_still_enforced() {
    let fx = Fx::guarded();
    write_profile_with_guard(&fx.repo, INTEG, serde_json::json!({"mode": "warn"}));
    moai_cli::profile::read_profile(&fx.repo).expect("the declaration is a valid profile");
    let line = refusal("no intent record names this move");
    fx.assert_move_refused_as(&line);
    fx.assert_git_refused(&fx.repo, &["branch", "-D", INTEG], &refusal(DELETE));
    fx.assert_no_mode_record();
}

/// The reason of a refused delete.
const DELETE: &str =
    "the integration branch cannot be deleted, and no intent record allows a deletion";

// ---- AC-3 to AC-6: warn and allow --------------------------------------------------------------

/// The one committer the allow records of these tests list: the identity of every fixture commit.
const LISTED: &str = "fixture@example.invalid";
/// A committer no list holds.
const UNLISTED: &str = "codex@example.invalid";

/// The line `warn` writes for a move it lets through.
fn warning(why: &str, old: &str, new: &str, tail: &str) -> String {
    format!(
        "moai ref guard warning (guard mode warn): allowed, but enforce would refuse: {why}. \
         {}..{} on Integ{tail}. See moai card guard-mode.",
        &old[..7],
        &new[..7]
    )
}

/// The line `allow` writes for a move its list lets through.
fn allowed(n: usize) -> String {
    format!("moai ref guard: allowed by the allow list: {n} commit(s) on Integ.")
}

/// An `allow` refusal: today's words and the condition that failed.
fn not_listed(why: &str, condition: &str) -> String {
    format!("{} Not on the allow list: {condition}.", refusal(why))
}

const NO_INTENT: &str = "no intent record names this move";

impl Fx {
    fn warn(&self) {
        self.write_mode(&record("warn", &[]).to_string());
    }

    fn allow(&self) {
        self.write_mode(&record("allow", &[LISTED]).to_string());
    }

    /// A commit on `parents` by the committer `email`; no ref moves.
    fn commit_by(&self, email: &str, parents: &[&str], message: &str) -> String {
        let tree = self.git(&self.repo, &["rev-parse", &format!("{}^{{tree}}", self.a)]);
        let identity = format!("user.email={email}");
        let mut args = vec!["-c", identity.as_str(), "commit-tree", tree.as_str()];
        for parent in parents {
            args.push("-p");
            args.push(parent);
        }
        args.push("-m");
        args.push(message);
        self.git(&self.repo, &args)
    }

    fn integ(&self) -> String {
        self.git(&self.repo, &["rev-parse", "refs/heads/Integ"])
    }

    /// A real git call with `env` added that goes through, and every line the guard writes is
    /// `line`, at least once.
    fn assert_git_passes_saying_with(
        &self,
        dir: &Path,
        args: &[&str],
        env: &[(&str, &str)],
        line: &str,
    ) {
        let out = self.try_git_with(dir, args, env);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "git {args:?}: {stderr}");
        let said: Vec<&str> = stderr
            .lines()
            .filter(|l| l.starts_with("moai ref guard"))
            .collect();
        assert!(!said.is_empty(), "git {args:?}: the guard said nothing");
        assert!(said.iter().all(|l| *l == line), "git {args:?}: {stderr}");
    }

    fn assert_git_passes_saying(&self, dir: &Path, args: &[&str], line: &str) {
        self.assert_git_passes_saying_with(dir, args, &[], line);
    }

    /// The guard asked directly lets `lines` through with exactly `said` on stderr.
    fn assert_guard_passes(&self, dir: &Path, lines: &str, said: &str) {
        let out = self.ask(dir, lines);
        assert_eq!(String::from_utf8_lossy(&out.stderr), said, "{lines}");
        assert_eq!(out.status.code(), Some(0), "{lines}");
    }
}

/// AC-3: warn lets a commit, a reset, a delete, a create and an update-ref pass and says each
/// time why enforce would refuse it.
#[test]
fn ac3_warn_lets_every_move_pass_and_says_why_enforce_would_refuse() {
    let fx = Fx::guarded();
    fx.warn();
    let (a, b) = (fx.a.clone(), fx.b.clone());

    fx.assert_guard_passes(
        &fx.repo,
        &format!("{a} {b} refs/heads/Integ\n"),
        &format!("{}\n", warning(NO_INTENT, &a, &b, "")),
    );
    fx.assert_git_passes_saying(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &warning(NO_INTENT, &a, &b, ""),
    );
    assert_eq!(fx.integ(), b);

    let wt = fx.worktree("integ-wt", INTEG);
    let out = fx.try_git(&wt, &["commit", "-q", "--allow-empty", "-m", "by hand"]);
    let c = fx.integ();
    assert_ne!(c, b);
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!("{}\n", warning(NO_INTENT, &b, &c, ""))
    );

    fx.assert_git_passes_saying(
        &wt,
        &["reset", "-q", "--hard", &a],
        &warning(NO_INTENT, &c, &a, " (2 commit(s) dropped)"),
    );
    assert_eq!(fx.integ(), a);

    fx.git(&wt, &["checkout", "-q", "--detach"]);
    let zeros = ZERO.to_string();
    let deleted = warning(DELETE, &a, &zeros, "");
    fx.assert_git_passes_saying(&fx.repo, &["branch", "-D", INTEG], &deleted);
    assert!(fx
        .try_git(&fx.repo, &["rev-parse", "--verify", "refs/heads/Integ"])
        .stdout
        .is_empty());

    fx.assert_git_passes_saying(
        &fx.repo,
        &["branch", INTEG, "lane"],
        &warning(NO_INTENT, &zeros, &b, ""),
    );
    assert_eq!(fx.integ(), b);

    fx.git(&fx.repo, &["pack-refs", "--all"]);
    fx.assert_git_passes_saying(
        &fx.repo,
        &["update-ref", "-d", "refs/heads/Integ"],
        &warning(DELETE, &b, &zeros, ""),
    );
}

/// AC-3: a move whose intent record does not fit passes in warn and is reported.
#[test]
fn ac3_warn_lets_a_move_that_fails_the_intent_pass() {
    let fx = Fx::guarded();
    fx.warn();
    let (a, b, d) = (fx.a.clone(), fx.b.clone(), fx.d.clone());
    guard::write_intent(&fx.common(), "refs/heads/Integ", &a, &d).unwrap();
    let why =
        format!("the intent record names refs/heads/Integ {a} -> {d}, not this move ({a} -> {b})");
    fx.assert_git_passes_saying(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &warning(&why, &a, &b, ""),
    );
}

/// AC-3: what enforce lets through passes warn without a word, and the intent is consumed.
#[test]
fn ac3_warn_says_nothing_for_what_enforce_lets_through() {
    let fx = Fx::guarded();
    fx.warn();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    guard::write_intent(&fx.common(), "refs/heads/Integ", &a, &b).unwrap();
    fx.assert_git_passes_quietly(&fx.repo, &["update-ref", "refs/heads/Integ", &b, &a]);
    assert!(!fx.common().join(guard::INTENT_FILE).exists());
    fx.assert_git_passes_quietly(&fx.repo, &["pack-refs", "--all"]);
    fx.assert_git_passes_quietly(&fx.repo, &["gc", "-q"]);
    fx.assert_git_passes_quietly(&fx.repo, &["branch", "other", &a]);
}

/// AC-4: a fast-forward whose new commits a listed committer made passes, with the count.
#[test]
fn ac4_a_listed_committers_fast_forward_passes() {
    let fx = Fx::guarded();
    fx.allow();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    fx.assert_git_passes_saying(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &allowed(1),
    );
    let wt = fx.worktree("integ-wt", INTEG);
    fx.assert_git_passes_saying(
        &wt,
        &["commit", "-q", "--allow-empty", "-m", "by hand"],
        &allowed(1),
    );
    let c = fx.integ();
    let one = fx.commit_by(LISTED, &[&c], "one");
    let two = fx.commit_by(LISTED, &[&one], "two");
    fx.assert_guard_passes(
        &fx.repo,
        &format!("{c} {two} refs/heads/Integ\n"),
        &format!("{}\n", allowed(2)),
    );
}

/// AC-4: one committer that is not listed refuses the whole range, wherever its commit sits, and
/// neither the author nor a `.mailmap` counts; the address must be exactly the listed one.
#[test]
fn ac4_a_committer_that_is_not_listed_is_refused() {
    let fx = Fx::guarded();
    fx.allow();
    let a = fx.a.clone();
    // A mailmap that would rewrite the unlisted address into the listed one.
    fs::write(
        fx.repo.join(".mailmap"),
        format!("fixture <{LISTED}> <{UNLISTED}>\n"),
    )
    .unwrap();
    let other = fx.commit_by(UNLISTED, &[&a], "another tool");
    let after_other = fx.commit_by(LISTED, &[&other], "listed on top");
    let listed = fx.commit_by(LISTED, &[&a], "listed");
    let other_on_top = fx.commit_by(UNLISTED, &[&listed], "another tool on top");
    let side = fx.commit_by(UNLISTED, &[&a], "on a side line");
    let merge = fx.commit_by(LISTED, &[&listed, &side], "a listed merge");
    let case = fx.commit_by("Fixture@example.invalid", &[&a], "another case");
    let longer = fx.commit_by("a-fixture@example.invalid", &[&a], "a longer address");
    for (new, culprit) in [
        (&other, &other),
        (&after_other, &other),
        (&other_on_top, &other_on_top),
        (&merge, &side),
        (&case, &case),
        (&longer, &longer),
    ] {
        let line = not_listed(
            NO_INTENT,
            &format!(
                "commit {} is by a committer that is not listed",
                &culprit[..7]
            ),
        );
        fx.assert_git_answers_no(
            &fx.repo,
            &["update-ref", "refs/heads/Integ", new, &a],
            &line,
        );
    }
}

/// AC-4: a replace ref neither lends a commit a listed committer nor makes it a descendant.
#[test]
fn ac4_a_replace_ref_does_not_count() {
    let fx = Fx::guarded();
    fx.allow();
    let (a, b, x) = (fx.a.clone(), fx.b.clone(), fx.x.clone());
    let other = fx.commit_by(UNLISTED, &[&a], "another tool");
    let listed = fx.commit_by(LISTED, &[&a], "listed");
    fx.git(&fx.repo, &["replace", &other, &listed]);
    let line = not_listed(
        NO_INTENT,
        &format!(
            "commit {} is by a committer that is not listed",
            &other[..7]
        ),
    );
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &other, &a],
        &line,
    );

    // `x` has no history in common with `a`; replaced, it looks like the child `b`.
    fx.git(&fx.repo, &["replace", &x, &b]);
    let line = not_listed(NO_INTENT, "the move is not a fast-forward");
    fx.assert_git_answers_no(&fx.repo, &["update-ref", "refs/heads/Integ", &x, &a], &line);
}

/// AC-4: with `CLAUDECODE` set, even empty, the list is not consulted.
#[test]
fn ac4_an_agent_session_is_not_on_the_list() {
    let fx = Fx::guarded();
    fx.allow();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    let line = not_listed(
        NO_INTENT,
        "`CLAUDECODE` is set, and an agent session moves the branch with `moai card land`",
    );
    for value in ["1", ""] {
        let out = fx.try_git_with(
            &fx.repo,
            &["update-ref", "refs/heads/Integ", &b, &a],
            &[("CLAUDECODE", value)],
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{value}: {stderr}");
        assert!(stderr.lines().any(|l| l == line), "{value}: {stderr}");
        assert_eq!(fx.integ(), a);
    }
}

/// AC-4: a rewind, a move to an unrelated commit, a delete and a rename away are refused whoever
/// committed.
#[test]
fn ac4_a_rewind_and_a_delete_are_refused() {
    let fx = Fx::guarded();
    fx.allow();
    let (a, b, x) = (fx.a.clone(), fx.b.clone(), fx.x.clone());
    fx.assert_git_passes_saying(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &allowed(1),
    );
    let not_forward = not_listed(NO_INTENT, "the move is not a fast-forward");
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &a, &b],
        &not_forward,
    );
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &x, &b],
        &not_forward,
    );
    let wt = fx.worktree("integ-wt", INTEG);
    fx.assert_git_answers_no(&wt, &["reset", "-q", "--hard", &a], &not_forward);
    fx.git(&wt, &["checkout", "-q", "--detach"]);

    let deletion = not_listed(DELETE, "a deletion is never on the list");
    fx.assert_git_answers_no(&fx.repo, &["branch", "-D", INTEG], &deletion);
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "-d", "refs/heads/Integ"],
        &deletion,
    );
    fx.assert_git_answers_no(&fx.repo, &["branch", "-m", INTEG, "Gone"], &deletion);
}

/// AC-4: a create of the branch is refused: only a fast-forward of the branch there is passes.
#[test]
fn ac4_a_create_is_refused() {
    let fx = Fx::new();
    fx.git(&fx.repo, &["branch", "-D", INTEG]);
    fx.protect();
    fx.allow();
    fx.assert_git_answers_no(
        &fx.repo,
        &["branch", INTEG, "lane"],
        &not_listed(
            NO_INTENT,
            "the branch does not exist yet, and only a fast-forward passes",
        ),
    );
}

/// AC-4: committers that cannot be read are no listed committers: git fails, or answers nothing.
#[test]
fn ac4_committers_that_cannot_be_read_are_refused() {
    let fx = Fx::guarded();
    fx.allow();
    let (a, b) = (fx.a.clone(), fx.b.clone());
    let real = git_executable();
    // A git that fails after it named a listed committer is a failure all the same.
    let listed = format!("echo '{b} {LISTED}'; exit 1");
    for (name, on_log) in [("failing", listed.as_str()), ("silent", "exit 0")] {
        let wrapper = fx.dir.path().join(name);
        common::write_executable(
            &wrapper,
            &format!(
                "#!/bin/sh\nfor arg in \"$@\"; do\n  if [ \"$arg\" = log ]; then {on_log}; fi\ndone\nexec '{}' \"$@\"\n",
                real.display()
            ),
        );
        let mut child = fx
            .run_in(Path::new(common::MOAI_BIN), &fx.repo)
            .args(["card", "guard", "prepared"])
            .env("MOAI_GIT_BIN", &wrapper)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, format!("{a} {b} refs/heads/Integ\n").as_bytes());
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{name}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!(
                "{}\n",
                not_listed(
                    NO_INTENT,
                    "the committers of the new commits cannot be read"
                )
            ),
            "{name}"
        );
    }
}

/// AC-5: a move the intent record names is judged by the intent alone: a failed check refuses
/// though the committer is listed, in today's words.
#[test]
fn ac5_an_intent_that_fails_is_refused_without_the_list() {
    let fx = Fx::guarded();
    fx.allow();
    let (a, b, d) = (fx.a.clone(), fx.b.clone(), fx.d.clone());
    let common = fx.common();

    guard::write_intent(&common, "refs/heads/Integ", &d, &b).unwrap();
    let why =
        format!("the intent record names refs/heads/Integ {d} -> {b}, not this move ({a} -> {b})");
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &refusal(&why),
    );
    guard::write_restore_intent(&common, "refs/heads/Integ", &a, &b, &d, 3).unwrap();
    let why = format!("the restore intent names landing {d} of row 3, not this move to {b}");
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &refusal(&why),
    );

    // An intent for another ref or another new value does not name this move: the list is asked.
    guard::write_intent(&common, "refs/heads/lane", &a, &b).unwrap();
    fx.assert_guard_passes(
        &fx.repo,
        &format!("{a} {b} refs/heads/Integ\n"),
        &format!("{}\n", allowed(1)),
    );
    guard::write_intent(&common, "refs/heads/Integ", &a, &d).unwrap();
    fx.assert_guard_passes(
        &fx.repo,
        &format!("{a} {b} refs/heads/Integ\n"),
        &format!("{}\n", allowed(1)),
    );
}

/// AC-5: a move the intent names passes by the intent, for any committer and in an agent session,
/// and the intent is consumed.
#[test]
fn ac5_the_intents_own_move_passes_and_is_consumed() {
    let fx = Fx::guarded();
    fx.allow();
    let a = fx.a.clone();
    let landed = fx.commit_by(UNLISTED, &[&a], "a landing");
    guard::write_intent(&fx.common(), "refs/heads/Integ", &a, &landed).unwrap();
    let out = fx.try_git_with(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &landed, &a],
        &[("CLAUDECODE", "1")],
    );
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    assert!(!fx.common().join(guard::INTENT_FILE).exists());
}

/// AC-6: in warn and allow a case variant, a symbolic alias and the branch made symbolic are
/// refused in the words of enforce.
#[test]
fn ac6_variants_and_aliases_are_refused_in_warn_and_allow() {
    let variant = |branch: &str| {
        refusal(&format!(
            "a branch named `{branch}` differs from the integration branch `Integ` only in letter \
             case, and on a case-insensitive file system it would overwrite the branch's own file; \
             the right spelling is `Integ`, which is never created, moved or deleted by hand"
        ))
    };
    let alias = refusal(
        "`alias` would be an alias of the integration branch `Integ`; an alias is never made, \
         because the name it hides is the branch's own",
    );
    let symbolic = refusal("the integration branch `Integ` cannot be made a symbolic ref");
    for mode in ["warn", "allow"] {
        let fx = Fx::guarded();
        fx.write_mode(&record(mode, &[LISTED]).to_string());
        let (a, b) = (fx.a.clone(), fx.b.clone());
        fx.git(&fx.repo, &["pack-refs", "--all"]);
        fx.assert_git_answers_no(&fx.repo, &["branch", "integ"], &variant("integ"));
        fx.assert_git_answers_no(
            &fx.repo,
            &["update-ref", "refs/heads/INTEG", &b],
            &variant("INTEG"),
        );
        fx.assert_git_answers_no(
            &fx.repo,
            &["symbolic-ref", "refs/heads/alias", "refs/heads/Integ"],
            &alias,
        );
        fx.assert_git_answers_no(
            &fx.repo,
            &["symbolic-ref", "refs/heads/Integ", "refs/heads/lane"],
            &symbolic,
        );
        fx.assert_guard_answers(
            &fx.repo,
            &format!("{a} ref:refs/heads/lane refs/heads/Integ\n"),
            &symbolic,
        );
        // A variant line beside a move warn and allow would let through: nothing passes and
        // nothing is announced.
        fx.assert_guard_answers(
            &fx.repo,
            &format!("{a} {b} refs/heads/Integ\n{ZERO} {b} refs/heads/INTEG\n"),
            &variant("INTEG"),
        );
    }
}

// ---- AC-8: `card guard-mode` --------------------------------------------------------------------

const SESSION_VAR: &str = "CLAUDE_CODE_SESSION_ID";
const S_LANE: &str = "aaaaaaaa-0000-4000-8000-00000000000a";
const S_REVIEW: &str = "cccccccc-0000-4000-8000-00000000000c";
const S_LEAD: &str = "dddddddd-0000-4000-8000-00000000000d";
const PICK: &str = "user-pick-1";

impl Fx {
    /// A guarded repository with a ledger and a profile that declares `guard`.
    fn declaring(guard: Value) -> Self {
        let fx = Self::guarded();
        moai_cli::ledger::register(fx.home.path(), "demo").unwrap();
        fx.declare(guard);
        fx
    }

    fn declare(&self, guard: Value) {
        write_profile_with_guard(&self.repo, INTEG, guard);
    }

    /// `moai card <args>` in `dir` as `session`.
    fn card_in(&self, dir: &Path, session: Option<&str>, args: &[&str]) -> Output {
        let mut cmd = self.run_in(Path::new(common::MOAI_BIN), dir);
        cmd.arg("card").args(args).stdin(Stdio::null());
        if let Some(id) = session {
            cmd.env(SESSION_VAR, id);
        }
        cmd.output().unwrap()
    }

    /// The result of `moai card <args>` as `session`, which must succeed.
    fn card_as(&self, session: Option<&str>, args: &[&str]) -> Value {
        let out = self.card_in(&self.repo, session, args);
        let envelope = envelope(&out);
        assert_eq!(envelope["ok"], true, "{args:?}: {envelope}");
        envelope["result"].clone()
    }

    /// The message of a `moai card <args>` in `dir` that must be refused.
    fn card_refused(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.card_in(dir, None, args);
        let envelope = envelope(&out);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {envelope}");
        assert_eq!(envelope["ok"], false, "{args:?}: {envelope}");
        envelope["error"]["message"].as_str().unwrap().to_string()
    }

    fn preview(&self) -> Value {
        self.card_as(None, &["guard-mode"])
    }

    fn apply(&self, preview: &Value) -> Value {
        let digest = text(&preview["plan_digest"], "plan digest");
        self.card_as(
            None,
            &[
                "guard-mode",
                "--apply",
                "--plan-digest",
                digest,
                "--permission-reference",
                PICK,
            ],
        )
    }

    fn stored_mode(&self) -> Value {
        serde_json::from_slice(&fs::read(self.mode_path()).unwrap()).unwrap()
    }

    /// Every file under the guard's folder with its bytes.
    fn guard_folder(&self) -> Vec<(String, Vec<u8>)> {
        let folder = self.common().join("moai");
        let mut found: Vec<(String, Vec<u8>)> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                let bytes = fs::read(&path).unwrap_or_default();
                (name, bytes)
            })
            .collect();
        found.sort();
        found
    }

    /// Lands the card `n` onto the tip of the branch with the real commands, under the hook, and
    /// answers the landed head.
    fn lands(&self, n: usize) -> String {
        let scope = format!("apps/{n}/");
        let added = self.card_as(
            None,
            &[
                "add",
                "--title",
                "fixture card",
                "--kind",
                "task",
                "--scope",
                &scope,
                "--ac",
                "one",
            ],
        );
        let name = added["name"].as_str().unwrap().to_string();
        self.card_as(None, &["ready", &name]);
        self.card_as(Some(S_LANE), &["take", &name]);
        self.card_as(Some(S_LANE), &["review", &name, "--generation", "1"]);
        let tip = self.integ();
        let head = self.commit_tree(
            &tip,
            &[&tip],
            &format!("card {n}\n\nMoai-Session: {S_LANE}:0123456789ab"),
        );
        let ledger = moai_cli::ledger::ledger_path(self.home.path(), "demo").unwrap();
        let conn = rusqlite::Connection::open(ledger).unwrap();
        conn.execute(
            "INSERT INTO event (event_key, at, actor, card_id, kind, payload) \
             VALUES (?1, unixepoch(), ?2, ?3, 'card.verdict', ?4)",
            rusqlite::params![
                format!("test-verdict-{n}"),
                S_REVIEW,
                name.trim_start_matches("C-").parse::<i64>().unwrap(),
                serde_json::json!({
                    "head": head, "base": tip, "verdict": "pass", "tier": 0,
                    "evidence": "the fixture's evidence", "receipt": null, "reviewer": S_REVIEW,
                })
                .to_string(),
            ],
        )
        .unwrap();
        let got = self.card_as(
            Some(S_LEAD),
            &[
                "land",
                &name,
                "--head",
                &head,
                "--met",
                "1=the test",
                "--by",
                "leader",
            ],
        );
        assert_eq!(got["moved"], true, "{got}");
        assert_eq!(self.integ(), head);
        head
    }

    /// A commit by hand on the tip through the hook, which the mode in force lets through.
    fn commit_by_hand(&self, subject: &str) -> String {
        let tip = self.integ();
        let new = self.commit_tree(&tip, &[&tip], subject);
        self.git(&self.repo, &["update-ref", "refs/heads/Integ", &new, &tip]);
        new
    }
}

fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "no envelope: {} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// AC-8: the preview shows the active and the declared mode and the command that applies them,
/// and writes nothing.
#[test]
fn ac8_the_preview_writes_nothing() {
    let fx = Fx::declaring(serde_json::json!({"mode": "allow", "committers": [LISTED]}));
    let before = fx.guard_folder();
    let got = fx.preview();
    assert_eq!(got["writes"], false, "{got}");
    assert_eq!(got["state"], "change", "{got}");
    assert_eq!(got["ref"], "refs/heads/Integ", "{got}");
    assert_eq!(got["worktree"], "primary", "{got}");
    assert_eq!(got["active"]["mode"], "enforce", "{got}");
    assert_eq!(got["active"]["problem"], Value::Null, "{got}");
    assert_eq!(got["declared"]["mode"], "allow", "{got}");
    assert_eq!(got["declared"]["committers"][0], LISTED, "{got}");
    assert_eq!(got["accepted_tip"], Value::Null, "{got}");
    let digest = text(&got["plan_digest"], "plan digest");
    assert_eq!(digest.len(), 64, "{got}");
    assert_eq!(
        got["apply"],
        format!(
            "moai card guard-mode --apply --plan-digest {digest} --permission-reference \
             <the user's pick reference>"
        )
    );
    assert_eq!(fx.guard_folder(), before);
    fx.assert_no_mode_record();
    for flags in [["--plan-digest", digest], ["--permission-reference", PICK]] {
        let why = fx.card_refused(&fx.repo, &["guard-mode", flags[0], flags[1]]);
        assert!(why.contains("belong to --apply"), "{why}");
    }
}

/// AC-8: the apply writes the record from the declaration, the hook follows it, and a second
/// apply has nothing to change. A reference of 80 characters is taken.
#[test]
fn ac8_apply_writes_the_record_and_the_hook_follows_it() {
    let fx = Fx::declaring(serde_json::json!({"mode": "warn"}));
    let preview = fx.preview();
    let long = "r".repeat(80);
    let got = fx.card_as(
        None,
        &[
            "guard-mode",
            "--apply",
            "--plan-digest",
            text(&preview["plan_digest"], "plan digest"),
            "--permission-reference",
            &long,
        ],
    );
    assert_eq!(got["applied"], true, "{got}");
    assert_eq!(got["writes"], true, "{got}");
    assert_eq!(got["mode"], "warn", "{got}");
    let stored = fx.stored_mode();
    assert_eq!(stored["schema"], 1);
    assert_eq!(stored["ref"], "refs/heads/Integ");
    assert_eq!(stored["mode"], "warn");
    assert_eq!(stored["committers"], serde_json::json!([]));
    assert_eq!(stored["permission_reference"], long.as_str());
    assert!(stored["applied_at"]
        .as_str()
        .is_some_and(|at| at.ends_with('Z')));
    assert!(stored.get("accepted_tip").is_none(), "{stored}");

    let (a, b) = (fx.a.clone(), fx.b.clone());
    fx.assert_git_passes_saying(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &b, &a],
        &warning(NO_INTENT, &a, &b, ""),
    );

    let again = fx.preview();
    assert_eq!(again["state"], "current", "{again}");
    assert_eq!(again["active"]["mode"], "warn", "{again}");
    assert!(again.get("plan_digest").is_none(), "{again}");
    let why = fx.card_refused(
        &fx.repo,
        &[
            "guard-mode",
            "--apply",
            "--plan-digest",
            text(&preview["plan_digest"], "plan digest"),
            "--permission-reference",
            PICK,
        ],
    );
    assert!(why.contains("already active"), "{why}");

    // Declaring another list is no change in warn, and one in allow.
    fx.declare(serde_json::json!({"mode": "warn", "committers": [LISTED]}));
    assert_eq!(fx.preview()["state"], "current");
    fx.declare(serde_json::json!({"mode": "allow", "committers": [LISTED]}));
    fx.apply(&fx.preview());
    assert_eq!(fx.stored_mode()["committers"], serde_json::json!([LISTED]));
    fx.declare(serde_json::json!({"mode": "allow", "committers": [UNLISTED]}));
    assert_eq!(fx.preview()["state"], "change");
}

/// AC-8: each refusal of the apply, and after each of them the guard's folder is as it was.
#[test]
fn ac8_apply_is_refused_and_writes_nothing() {
    let fx = Fx::declaring(serde_json::json!({"mode": "warn"}));
    let digest = text(&fx.preview()["plan_digest"], "plan digest").to_string();
    let before = fx.guard_folder();
    let refused = |dir: &Path, tail: &[&str], needle: &str| {
        let mut args = vec!["guard-mode", "--apply"];
        args.extend_from_slice(tail);
        let why = fx.card_refused(dir, &args);
        assert!(why.starts_with("card guard-mode refused: "), "{why}");
        assert!(why.contains(needle), "{needle}: {why}");
        fx.assert_no_mode_record();
    };
    let with = |reference: &'static str| {
        [
            "--plan-digest",
            digest.as_str(),
            "--permission-reference",
            reference,
        ]
    };

    refused(&fx.repo, &["--permission-reference", PICK], "--plan-digest");
    refused(
        &fx.repo,
        &["--plan-digest", &digest],
        "--permission-reference",
    );
    refused(&fx.repo, &with(""), "--permission-reference");
    refused(&fx.repo, &with("two words"), "--permission-reference");
    let long = "r".repeat(81);
    refused(
        &fx.repo,
        &["--plan-digest", &digest, "--permission-reference", &long],
        "--permission-reference",
    );
    let wrong = "0".repeat(64);
    refused(
        &fx.repo,
        &["--plan-digest", &wrong, "--permission-reference", PICK],
        "plan digest",
    );
    assert_eq!(fx.guard_folder(), before);

    // The declaration changed since the preview.
    fx.declare(serde_json::json!({"mode": "allow", "committers": [LISTED]}));
    refused(&fx.repo, &with(PICK), "plan digest");
    fx.declare(serde_json::json!({"mode": "warn"}));

    // A linked worktree, whose profile declares the same.
    let wt = fx.worktree("lane-wt", "lane");
    write_profile_with_guard(&wt, INTEG, serde_json::json!({"mode": "warn"}));
    refused(&wt, &with(PICK), "linked worktree");
    assert_eq!(fx.guard_folder(), before);

    // A landing is in flight.
    guard::write_intent(&fx.common(), "refs/heads/Integ", &fx.a, &fx.b).unwrap();
    refused(&fx.repo, &with(PICK), "land-intent");
    fs::remove_file(fx.common().join(guard::INTENT_FILE)).unwrap();

    // A profile that cannot be read declares nothing.
    fx.declare(serde_json::json!({"mode": "observe"}));
    refused(&fx.repo, &with(PICK), "profile");
    fx.declare(serde_json::json!({"mode": "warn"}));

    // No record of a protected branch.
    let record = fx.common().join(guard::RECORD_FILE);
    fs::remove_file(&record).unwrap();
    refused(&fx.repo, &with(PICK), "no guard record");
    fs::write(&record, "refs/heads/Integ\n").unwrap();
    assert_eq!(fx.guard_folder(), before);
}

/// AC-8 (REQ-13): while an intent record exists, an apply with the digest of the state and a good
/// reference is refused and writes nothing; the very same command applies once the intent is gone.
#[test]
fn ac8_an_intent_refuses_an_apply_that_is_otherwise_right() {
    let fx = Fx::declaring(serde_json::json!({"mode": "warn"}));
    let preview = fx.preview();
    guard::write_intent(&fx.common(), "refs/heads/Integ", &fx.a, &fx.b).unwrap();
    // A preview made while the intent is there gives the same digest.
    assert_eq!(fx.preview()["plan_digest"], preview["plan_digest"]);
    let before = fx.guard_folder();
    let why = fx.card_refused(
        &fx.repo,
        &[
            "guard-mode",
            "--apply",
            "--plan-digest",
            text(&preview["plan_digest"], "plan digest"),
            "--permission-reference",
            PICK,
        ],
    );
    assert!(why.contains("land-intent"), "{why}");
    assert_eq!(fx.guard_folder(), before);
    fx.assert_no_mode_record();

    fs::remove_file(fx.common().join(guard::INTENT_FILE)).unwrap();
    assert_eq!(fx.apply(&preview)["applied"], true);
    assert_eq!(fx.stored_mode()["mode"], "warn");
}

/// AC-8: after a landing, an apply of warn lets a commit by hand through and the next landing
/// works; going back to enforce lists that commit, records the tip as accepted and lands again,
/// with the hook refusing by hand as before.
#[test]
fn ac8_tightening_to_enforce_lists_the_outside_commits_and_landings_go_on() {
    let fx = Fx::declaring(serde_json::json!({"mode": "warn"}));
    fx.lands(1);
    fx.apply(&fx.preview());
    fx.commit_by_hand("first by hand");
    fx.lands(2);
    let outside = fx.commit_by_hand("second by hand");

    fx.declare(serde_json::json!({"mode": "enforce"}));
    let stale = fx.preview();
    assert_eq!(stale["state"], "change", "{stale}");
    assert_eq!(stale["active"]["mode"], "warn", "{stale}");
    assert_eq!(stale["accepted_tip"], outside.as_str(), "{stale}");
    assert_eq!(stale["outside_total"], 1, "{stale}");
    assert_eq!(
        stale["outside_commits"],
        serde_json::json!([format!("{} second by hand", &outside[..12])]),
        "{stale}"
    );
    // The tip moves after the preview: its digest no longer holds.
    let further = fx.commit_by_hand("third by hand");
    let why = fx.card_refused(
        &fx.repo,
        &[
            "guard-mode",
            "--apply",
            "--plan-digest",
            text(&stale["plan_digest"], "plan digest"),
            "--permission-reference",
            PICK,
        ],
    );
    assert!(why.contains("plan digest"), "{why}");
    assert_eq!(fx.stored_mode()["mode"], "warn");

    let preview = fx.preview();
    assert_eq!(preview["accepted_tip"], further.as_str(), "{preview}");
    assert_eq!(preview["outside_total"], 2, "{preview}");
    let got = fx.apply(&preview);
    assert_eq!(got["accepted_tip"], further.as_str(), "{got}");
    assert_eq!(fx.stored_mode()["mode"], "enforce");
    assert_eq!(fx.stored_mode()["accepted_tip"], further.as_str());

    // Enforce again: the same words by hand, and the landing commands take the accepted tip.
    let next = fx.commit_tree(&further, &[&further], "by hand, refused");
    fx.assert_git_answers_no(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &next, &further],
        &refusal(NO_INTENT),
    );
    assert_eq!(fx.card_as(None, &["drift"])["state"], "ok");
    fx.lands(3);
    // Declared and active agree, and the accepted tip stays in the record.
    assert_eq!(fx.preview()["state"], "current");
}

/// AC-8: an apply of enforce accepts no tip unless it comes from warn or allow and the tip holds
/// the last landing: not from a record that cannot be used, and not a rewind.
#[test]
fn ac8_enforce_accepts_no_tip_from_a_broken_record_or_a_rewind() {
    let fx = Fx::declaring(serde_json::json!({"mode": "warn"}));
    let first = fx.a.clone();
    let landed = fx.lands(1);
    fx.apply(&fx.preview());
    let outside = fx.commit_by_hand("by hand");
    fx.declare(serde_json::json!({"mode": "enforce"}));

    fx.write_mode("broken");
    let preview = fx.preview();
    assert_eq!(preview["state"], "change", "{preview}");
    assert_eq!(preview["accepted_tip"], Value::Null, "{preview}");
    assert_eq!(
        preview["active"]["problem"], "it is not a mode record with known fields",
        "{preview}"
    );
    fx.apply(&preview);
    assert!(fx.stored_mode().get("accepted_tip").is_none());
    assert_eq!(fx.card_as(None, &["drift"])["state"], "drift");
    // Enforce over enforce has nothing to apply.
    assert_eq!(fx.preview()["state"], "current");

    // Warn again, then a rewind past the landing.
    fx.declare(serde_json::json!({"mode": "warn"}));
    fx.apply(&fx.preview());
    fx.git(
        &fx.repo,
        &["update-ref", "refs/heads/Integ", &first, &outside],
    );
    fx.declare(serde_json::json!({"mode": "enforce"}));
    let preview = fx.preview();
    assert_eq!(preview["accepted_tip"], Value::Null, "{preview}");
    assert_eq!(preview["outside_total"], 0, "{preview}");
    fx.apply(&preview);
    assert!(fx.stored_mode().get("accepted_tip").is_none());
    assert_ne!(landed, first);
    assert_eq!(fx.card_as(None, &["drift"])["state"], "drift");
}

// ---- AC-10: nothing but `card guard-mode` writes the mode record --------------------------------

/// A version folder under the temporary HOME with a minimal package, so `moai update` plans.
/// Answers the `moai` of that folder.
fn stage_installed(fx: &Fx) -> PathBuf {
    let folder = moai_cli::home_root::path(fx.home.path()).join("versions/a");
    let (_, moai) = common::install_both_names(&folder.join("bin"));
    let package = folder.join("skills/moai");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("SKILL.md"), "# FAKE skill\n").unwrap();
    let agents = folder.join("agents");
    fs::create_dir_all(&agents).unwrap();
    fs::write(
        agents.join("fixture.md"),
        "---\nname: moai-fixture\ndescription: FAKE agent fixture\nreadonly: true\nisolation: \
         none\nshape: sequential\n---\n\nFAKE agent body.\n",
    )
    .unwrap();
    moai
}

/// The result of a `moai` command in the repository that must succeed.
fn result_of(fx: &Fx, moai: &Path, args: &[&str]) -> Value {
    let out = fx
        .run_in(moai, &fx.repo)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "{args:?}: no envelope: {} / {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(envelope["ok"], true, "{args:?}: {envelope}");
    envelope["result"].clone()
}

fn text<'a>(value: &'a Value, what: &str) -> &'a str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("no {what} in the answer"))
}

/// The install happened in this repository: the shipped hook and the branch record are there.
fn assert_guard_installed(fx: &Fx) {
    let hook = fx.common().join("hooks/reference-transaction");
    assert_eq!(sha256_hex(&fs::read(hook).unwrap()), HOOK_SHA256);
    assert_eq!(
        fs::read_to_string(fx.common().join(guard::RECORD_FILE)).unwrap(),
        "refs/heads/Integ\n"
    );
}

/// AC-10: the hook install by `git-hooks-apply`, then a preview and a confirmed `moai update`.
#[test]
fn ac10_the_hook_install_and_a_later_update_write_no_mode_record() {
    let fx = Fx::new();
    write_profile(&fx.repo, INTEG);
    let moai = stage_installed(&fx);
    let repo = fx.repo.to_str().unwrap();

    let plan = result_of(&fx, &moai, &["git-hooks-plan", repo]);
    let token = text(&plan["confirm_token"], "git-hook token");
    result_of(
        &fx,
        &moai,
        &["git-hooks-apply", repo, "--confirm-git-hooks", token],
    );
    assert_guard_installed(&fx);
    fx.assert_no_mode_record();

    let preview = result_of(&fx, &moai, &["update", "--json"]);
    fx.assert_no_mode_record();
    let digest = text(&preview["plan_digest"], "plan digest");
    result_of(&fx, &moai, &["update", "--json", "--confirm", digest]);
    fx.assert_no_mode_record();
}

/// AC-10: `moai update` installs the hook and the branch record itself, and no mode record.
#[test]
fn ac10_moai_update_installs_the_hook_and_writes_no_mode_record() {
    let fx = Fx::new();
    write_profile(&fx.repo, INTEG);
    let moai = stage_installed(&fx);

    let preview = result_of(&fx, &moai, &["update", "--json"]);
    fx.assert_no_mode_record();
    let digest = text(&preview["plan_digest"], "plan digest");
    let token = text(&preview["git_hooks"]["confirm_token"], "git-hook token");
    let applied = result_of(
        &fx,
        &moai,
        &[
            "update",
            "--json",
            "--confirm",
            digest,
            "--confirm-git-hooks",
            token,
        ],
    );
    assert_eq!(applied["git_hooks_result"]["state"], "applied", "{applied}");
    assert_guard_installed(&fx);
    fx.assert_no_mode_record();
}

/// The reasons of the guard mode notices of an update preview made in `dir`.
fn mode_notices(fx: &Fx, moai: &Path, dir: &Path) -> (Vec<String>, Value) {
    let out = fx
        .run_in(moai, dir)
        .args(["update", "--json"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let envelope = envelope(&out);
    assert_eq!(envelope["ok"], true, "{envelope}");
    let preview = envelope["result"].clone();
    let reasons = preview["notices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "guard_mode_pending")
        .map(|n| n["reason"].as_str().unwrap().to_string())
        .collect();
    (reasons, preview["plan_digest"].clone())
}

/// AC-10 (REQ-17): the update preview names `card guard-mode` exactly while the declared mode is
/// not the active one; it writes no record and the notice is no part of the digest.
#[test]
fn ac10_the_update_preview_names_a_declared_mode_that_is_not_active() {
    let fx = Fx::new();
    write_profile(&fx.repo, INTEG);
    fs::create_dir_all(fx.common().join("moai")).unwrap();
    fs::write(fx.common().join(guard::RECORD_FILE), "refs/heads/Integ\n").unwrap();
    let moai = stage_installed(&fx);
    let notice = |what: &str| format!("{what}. Preview the change with: moai card guard-mode");

    // No key and no record agree.
    assert_eq!(mode_notices(&fx, &moai, &fx.repo).0, Vec::<String>::new());

    write_profile_with_guard(&fx.repo, INTEG, serde_json::json!({"mode": "warn"}));
    let (said, digest) = mode_notices(&fx, &moai, &fx.repo);
    assert_eq!(
        said,
        [notice(
            "the profile declares guard mode warn but the active mode is enforce"
        )]
    );
    fx.assert_no_mode_record();

    fx.write_mode("broken");
    assert_eq!(mode_notices(&fx, &moai, &fx.repo).0, said);

    fx.write_mode(&record("warn", &[]).to_string());
    let (none, same) = mode_notices(&fx, &moai, &fx.repo);
    assert_eq!(none, Vec::<String>::new());
    assert_eq!(same, digest, "the notice is in no digest");

    write_profile(&fx.repo, INTEG);
    assert_eq!(
        mode_notices(&fx, &moai, &fx.repo).0,
        [notice(
            "the profile declares guard mode enforce but the active mode is warn"
        )]
    );

    let allow = serde_json::json!({"mode": "allow", "committers": [LISTED]});
    write_profile_with_guard(&fx.repo, INTEG, allow.clone());
    let stored = record("allow", &[UNLISTED]).to_string();
    fx.write_mode(&stored);
    assert_eq!(
        mode_notices(&fx, &moai, &fx.repo).0,
        [notice(
            "the profile lists other committers for guard mode allow than the active record"
        )]
    );
    assert_eq!(fs::read_to_string(fx.mode_path()).unwrap(), stored);
    fx.write_mode(&record("allow", &[LISTED]).to_string());
    assert_eq!(mode_notices(&fx, &moai, &fx.repo).0, Vec::<String>::new());

    // A linked worktree cannot apply, and says nothing.
    fx.write_mode(&record("warn", &[]).to_string());
    let wt = fx.worktree("lane-wt", "lane");
    write_profile_with_guard(&wt, INTEG, allow);
    assert_eq!(mode_notices(&fx, &moai, &wt).0, Vec::<String>::new());
}

/// AC-10 (REQ-16): the hook install, a confirmed update and a landing leave an applied record
/// byte for byte, though the profile declares something else.
#[test]
fn ac10_install_update_and_land_leave_the_record_as_it_is() {
    let fx = Fx::declaring(serde_json::json!({"mode": "warn"}));
    fx.apply(&fx.preview());
    let stored = fs::read(fx.mode_path()).unwrap();
    fx.declare(serde_json::json!({"mode": "allow", "committers": [LISTED]}));
    let moai = stage_installed(&fx);
    let repo = fx.repo.to_str().unwrap();

    // The install writes the hook again.
    fs::remove_file(fx.common().join("hooks/reference-transaction")).unwrap();
    let plan = result_of(&fx, &moai, &["git-hooks-plan", repo]);
    let token = text(&plan["confirm_token"], "git-hook token");
    result_of(
        &fx,
        &moai,
        &["git-hooks-apply", repo, "--confirm-git-hooks", token],
    );
    assert_guard_installed(&fx);
    let preview = result_of(&fx, &moai, &["update", "--json"]);
    let digest = text(&preview["plan_digest"], "plan digest");
    result_of(&fx, &moai, &["update", "--json", "--confirm", digest]);
    assert_eq!(fs::read(fx.mode_path()).unwrap(), stored);

    fx.lands(1);
    assert_eq!(fs::read(fx.mode_path()).unwrap(), stored);
}

// ---- AC-12: the site and the skill describe the modes -------------------------------------------

/// The language folder of each copy of the site and the heading of its section on the modes.
const SITE_SECTIONS: [(&str, &str); 4] = [
    ("", "### Guard modes"),
    ("ko/", "### 가드 모드"),
    ("ja/", "### ガードのモード"),
    ("zh/", "### 守卫模式"),
];

const MODE_COMMAND: &str = "moai card guard-mode";

const APPLY_FLAGS: [&str; 3] = ["--apply", "--plan-digest", "--permission-reference"];

fn every_mode() -> [guard::mode::Mode; 3] {
    use guard::mode::Mode;
    [Mode::Enforce, Mode::Warn, Mode::Allow]
}

fn checked_in(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn site_page(lang: &str, page: &str) -> String {
    checked_in(&format!("docs-site/src/content/docs/{lang}{page}.md"))
}

/// What `text` holds under the heading `head`, up to the next heading of that level or higher.
fn section<'a>(text: &'a str, head: &str) -> &'a str {
    let start = format!("\n{head}\n");
    let at = text
        .find(&start)
        .unwrap_or_else(|| panic!("no section {head:?}"));
    let body = &text[at + start.len()..];
    let end = ["\n## ", "\n### "]
        .iter()
        .filter_map(|next| body.find(next))
        .min()
        .unwrap_or(body.len());
    &body[..end]
}

/// The body of the one fenced block of `text` that opens with the line `open`.
fn fence<'a>(text: &'a str, open: &str) -> &'a str {
    let blocks: Vec<&str> = text.split(open).skip(1).collect();
    assert_eq!(blocks.len(), 1, "one block opening with {open:?}: {text}");
    blocks[0].split("```").next().unwrap()
}

/// The `work_flow.guard` the profile reader reads when the keys of `example`, a JSON object as
/// the site shows it, are in a profile.
fn guard_declared_by(example: &str) -> moai_cli::profile::GuardSettings {
    let shown: Value = serde_json::from_str(example)
        .unwrap_or_else(|why| panic!("the example is no JSON ({why}): {example}"));
    let project = tempfile::tempdir().unwrap();
    write_work_flow(project.path(), shown["work_flow"].clone());
    let (profile, _) = moai_cli::profile::read_profile(project.path())
        .unwrap_or_else(|why| panic!("the example is no profile ({why}): {example}"));
    profile
        .work_flow
        .and_then(|work_flow| work_flow.guard)
        .unwrap_or_else(|| panic!("the example declares no guard: {example}"))
}

/// The help of `card guard-mode` as this build prints it.
fn mode_help() -> String {
    let home = TempHome::new();
    let out = Command::new(common::MOAI_BIN)
        .clean_env()
        .env("HOME", home.path())
        .env("USERPROFILE", home.path())
        .args(["card", "guard-mode", "--help"])
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// AC-12: each of the four copies of the site has a section with the three modes, the command and
/// its flags, a profile example the profile reader takes and only flags the command has.
#[test]
fn ac12_the_site_section_names_the_modes_the_command_and_a_profile_that_reads() {
    let help = mode_help();
    for (lang, head) in SITE_SECTIONS {
        let page = site_page(lang, "setup/host-settings");
        let part = section(&page, head);
        for mode in every_mode() {
            let word = format!("`{}`", mode.word());
            assert!(part.contains(&word), "{lang}: {word}: {part}");
        }
        for text in ["`work_flow.guard`", "`CLAUDECODE`"] {
            assert!(part.contains(text), "{lang}: {text}: {part}");
        }
        let declared = guard_declared_by(fence(part, "```json\n"));
        assert_eq!(declared.mode, guard::mode::Mode::Allow.word(), "{lang}");
        assert!(!declared.committers.is_empty(), "{lang}");
        let commands: Vec<&str> = fence(part, "```sh\n").lines().collect();
        assert_eq!(commands.len(), 2, "{lang}: a preview and an apply: {part}");
        assert_eq!(commands[0], MODE_COMMAND, "{lang}: the preview");
        assert!(commands[1].starts_with(MODE_COMMAND), "{lang}: {part}");
        for flag in APPLY_FLAGS {
            assert!(commands[1].contains(flag), "{lang}: {flag}: {part}");
            assert!(help.contains(flag), "{flag} is no flag of the command");
        }
    }
}

/// AC-12: the pages of each language that say the hook refuses every change name `warn` and
/// `allow` there and link to that language's host settings page.
#[test]
fn ac12_the_pages_that_name_the_hook_name_the_modes_in_four_languages() {
    for (lang, _) in SITE_SECTIONS {
        let link = format!("](/{lang}setup/host-settings/)");
        for (page, mark) in [
            ("concepts/agentic-git-flow", "`reference-transaction`"),
            ("workflow/review-and-merge", "`reference-transaction`"),
            ("help/glossary", "- **guard**"),
        ] {
            let text = site_page(lang, page);
            let line = text
                .lines()
                .find(|line| line.contains(mark))
                .unwrap_or_else(|| panic!("{lang}{page}: no line with {mark:?}"));
            for mode in every_mode() {
                let word = format!("`{}`", mode.word());
                assert!(line.contains(&word), "{lang}{page}: {word}: {line}");
            }
            assert!(line.contains(&link), "{lang}{page}: {link}: {line}");
        }
    }
}

/// AC-12: the protection hook part of the project workflow names the three modes, the profile key
/// and the command with its apply flags.
#[test]
fn ac12_the_project_workflow_names_the_modes_and_the_command() {
    let text = checked_in("skills/moai/workflows/project.md");
    let part = text
        .lines()
        .find(|line| line.starts_with("   - Protection hook."))
        .expect("the protection hook bullet");
    for mode in every_mode() {
        let word = format!("`{}`", mode.word());
        assert!(part.contains(&word), "{word}: {part}");
    }
    let preview = format!("`{MODE_COMMAND}`");
    let apply = format!("`{MODE_COMMAND} {}", APPLY_FLAGS[0]);
    for text in [preview.as_str(), apply.as_str(), "`work_flow.guard`"] {
        assert!(part.contains(text), "{text}: {part}");
    }
    for flag in APPLY_FLAGS {
        assert!(part.contains(flag), "{flag}: {part}");
    }
}

/// AC-12: the flow reference's protection hook bullet names the three modes and the command, so it
/// does not claim that every mode refuses.
#[test]
fn ac12_the_flow_reference_names_the_modes_and_the_command() {
    let text = checked_in("skills/moai/references/flows/next-flow.md");
    let part = text
        .lines()
        .find(|line| line.starts_with("- The protection hook is"))
        .expect("the protection hook bullet");
    for mode in every_mode() {
        let word = format!("`{}`", mode.word());
        assert!(part.contains(&word), "{word}: {part}");
    }
    let command = format!("`{MODE_COMMAND}`");
    assert!(part.contains(&command), "{command}: {part}");
}

// ---- AC-11: the hook text ------------------------------------------------------------------------

/// AC-11: the shipped hook text (`install/git-hooks/reference-transaction`, compiled into the
/// guard) is byte for byte the text of the base revision, so an installed hook stays current.
#[test]
fn ac11_the_shipped_hook_text_is_the_base_text() {
    assert_eq!(sha256_hex(guard::hook_text().as_bytes()), HOOK_SHA256);
    assert_eq!(
        guard::hook_text(),
        moai_cli::git_hooks::REFERENCE_TRANSACTION_TEXT
    );
}
