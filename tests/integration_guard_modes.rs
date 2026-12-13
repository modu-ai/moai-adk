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
const MODE_RECORD: &str = "moai/guard-mode";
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
    let cfg = moai_cli::state_root::path(project, "project.yaml");
    fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    fs::write(
        &cfg,
        format!(
            "{{\"schema_version\": 1, \"project_id\": \"demo\", \"purpose\": \"fixture\", \"tools\": [\"rust\"], \"development_methods\": [\"sdd\"], \"hosts\": [\"claude\"], \"work_flow\": {{\"flow\": \"next-flow\", \"integration_branch\": \"{branch}\"}}}}"
        ),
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
        self.run_in(&git_executable(), dir)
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
        let out = self.ask(dir, lines);
        assert_eq!(out.status.code(), Some(1), "{lines}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("{line}\n"),
            "{lines}"
        );
        self.assert_no_mode_record();
    }

    /// A real git call the hook refuses: no branch changes and the one guard line in git's
    /// stderr is `line`.
    fn assert_git_refused(&self, dir: &Path, args: &[&str], line: &str) {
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
        self.assert_no_mode_record();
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
