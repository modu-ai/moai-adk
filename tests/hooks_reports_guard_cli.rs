//! SPEC-20261126-reports-staged-guard: the tool-preflight guard refuses a Bash `git commit` that
//! would take an added or changed file under the `reports` folder of a root state folder.
//!
//! Every case runs the real binary against temporary repositories. Each child starts from a
//! cleared environment with a temporary HOME and Claude config folder and no global or system
//! git configuration ([`Fixture::isolate`]). The state folder names come from the resolver
//! constants.
#![cfg(unix)]
mod common;

use common::home::TempHome;
use common::CleanEnv;
use moai_cli::state_root::{EARLIER_PROJECT_DIR, MOAI_DIR};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A temporary HOME and a temporary folder that holds the case's repositories.
struct Fixture {
    home: TempHome,
    _dir: tempfile::TempDir,
    base: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(dir.path()).unwrap();
        Self {
            home: TempHome::new(),
            _dir: dir,
            base,
        }
    }

    /// Gives a child nothing of the caller's environment but its `PATH`: HOME and the Claude
    /// config folder are temporary, and git reads no global or system configuration.
    fn isolate<'c>(&self, cmd: &'c mut Command) -> &'c mut Command {
        cmd.clean_env()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path())
            .env("CLAUDE_CONFIG_DIR", self.home.path().join(".claude"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("LC_ALL", "C")
    }

    fn git_command(&self, cwd: &Path, args: &[&str]) -> Command {
        let mut cmd = common::git::command();
        self.isolate(&mut cmd)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::null());
        cmd
    }

    fn git(&self, cwd: &Path, args: &[&str]) -> String {
        let out = self.git_command(cwd, args).output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// An empty repository (no commit yet) called `name` on `branch`.
    fn unborn(&self, name: &str, branch: &str) -> PathBuf {
        let root = self.base.join(name);
        fs::create_dir_all(&root).unwrap();
        self.git(&root, &["init", "-q", "-b", branch]);
        self.git(&root, &["config", "user.name", "fixture"]);
        self.git(&root, &["config", "user.email", "fixture@example.invalid"]);
        self.git(&root, &["config", "commit.gpgsign", "false"]);
        root
    }

    /// A repository with one commit that holds `a.txt` and `sub/b.txt`.
    fn repo(&self, name: &str, branch: &str) -> PathBuf {
        let root = self.unborn(name, branch);
        write(&root, "a.txt", "a\n");
        write(&root, "sub/b.txt", "b\n");
        self.git(&root, &["add", "a.txt", "sub/b.txt"]);
        self.git(&root, &["commit", "-q", "-m", "init"]);
        root
    }

    /// Commits `path` without the hook, so a case starts from a tracked file.
    fn track(&self, root: &Path, path: &str) {
        write(root, path, "tracked\n");
        self.git(root, &["add", "-f", "--", path]);
        self.git(root, &["commit", "-q", "-m", "track"]);
    }

    fn stage(&self, root: &Path, path: &str) {
        write(root, path, "staged\n");
        self.git(root, &["add", "-f", "--", path]);
    }

    fn commits(&self, root: &Path) -> usize {
        self.git(root, &["rev-list", "--all", "--count"])
            .parse()
            .unwrap()
    }

    /// The tool-preflight answer for a Bash call of `command` in `cwd`: the refusal sentence,
    /// or `None` when the call is let through.
    fn preflight(&self, cwd: &Path, command: &str) -> Option<String> {
        let path = std::env::var("PATH").unwrap_or_default();
        self.preflight_on(&path, cwd, command)
    }

    /// [`Fixture::preflight`] with `path` as the hook's `PATH`.
    fn preflight_on(&self, path: &str, cwd: &Path, command: &str) -> Option<String> {
        let input = json!({"session_id": "s", "hook_event_name": "PreToolUse",
                           "tool_name": "Bash", "tool_use_id": "t1",
                           "tool_input": {"command": command}, "cwd": cwd})
        .to_string();
        let mut hook = self.home.command(&[
            "hook-dispatch",
            "--host",
            "claude",
            "--event",
            "tool-preflight",
        ]);
        let mut child = self
            .isolate(&mut hook)
            .current_dir(cwd)
            .env("PATH", path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, input.as_bytes());
        let out = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{command}: {stderr}");
        let stdout = String::from_utf8_lossy(&out.stdout);
        if stdout.is_empty() {
            return None;
        }
        let v: Value = serde_json::from_str(stdout.trim()).expect("one JSON object");
        let answer = &v["hookSpecificOutput"];
        assert_eq!(answer["permissionDecision"], "deny", "{command}: {stdout}");
        Some(
            answer["permissionDecisionReason"]
                .as_str()
                .unwrap()
                .to_string(),
        )
    }

    /// The raw tool-preflight answer for a Bash call of `command` in `cwd` under the permission
    /// mode `mode`: the decision (empty when there is none) and its reason.
    fn decision(&self, cwd: &Path, command: &str, mode: Option<&str>) -> (String, String) {
        let mut input = json!({"session_id": "s", "hook_event_name": "PreToolUse",
                               "tool_name": "Bash", "tool_use_id": "t1",
                               "tool_input": {"command": command}, "cwd": cwd});
        if let Some(mode) = mode {
            input["permission_mode"] = json!(mode);
        }
        let mut hook = self.home.command(&[
            "hook-dispatch",
            "--host",
            "claude",
            "--event",
            "tool-preflight",
        ]);
        let mut child = self
            .isolate(&mut hook)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        common::feed_stdin(&mut child, input.to_string().as_bytes());
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{command}");
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        let answer = &v["hookSpecificOutput"];
        (
            answer["permissionDecision"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            answer["permissionDecisionReason"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        )
    }

    /// The call is refused by this guard, with its one fixed sentence.
    #[track_caller]
    fn refused(&self, cwd: &Path, command: &str) -> String {
        let reason = self
            .preflight(cwd, command)
            .unwrap_or_else(|| panic!("must be refused: {command:?}"));
        assert_reports_sentence(&reason);
        reason
    }

    #[track_caller]
    fn allowed(&self, cwd: &Path, command: &str) {
        let answer = self.preflight(cwd, command);
        assert_eq!(answer, None, "must pass: {command:?}");
    }

    /// A host following the documented rules: the tool command runs only when the hook did not
    /// refuse it. Returns whether it ran.
    fn host_runs(&self, root: &Path, command: &str) -> bool {
        if self.preflight(root, command).is_some() {
            return false;
        }
        let mut shell = Command::new("sh");
        let status = self
            .isolate(&mut shell)
            .args(["-c", command])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "tool command failed: {command}");
        true
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

/// A report path under the state folder `folder`.
fn report_in(folder: &str) -> String {
    format!("{folder}/reports/r.md")
}

fn report() -> String {
    report_in(MOAI_DIR)
}

/// The sentence is one line, says where reports belong and how to unstage the file.
#[track_caller]
fn assert_reports_sentence(reason: &str) {
    assert!(reason.starts_with("MoAI tool-preflight: "), "{reason}");
    assert!(!reason.contains('\n'), "one line: {reason}");
    for part in [
        format!("~/{MOAI_DIR}/reports/<project>/"),
        "in its own command".to_string(),
        "git restore --staged -- <path>".to_string(),
        "before the first commit".to_string(),
        "git rm --cached -- <path>".to_string(),
    ] {
        assert!(reason.contains(&part), "{part}: {reason}");
    }
}

/// Every line of every engine log below `root`.
fn engine_log_lines(root: &Path) -> Vec<Value> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                stack.push(path);
            } else if entry.file_name() == moai_cli::hook_engine::ENGINE_LOG {
                let text = fs::read_to_string(path).unwrap();
                out.extend(text.lines().map(|l| serde_json::from_str(l).unwrap()));
            }
        }
    }
    out
}

#[test]
fn a_denied_report_commit_makes_no_commit() {
    let fx = Fixture::new();
    let branches = ["main", "spec/demo-20261126", "issue/77-k", "feature/x"];
    for (i, branch) in branches.into_iter().enumerate() {
        let root = fx.repo(&format!("r{i}"), branch);
        fx.stage(&root, &report());
        let before = fx.commits(&root);
        assert!(!fx.host_runs(&root, "git commit -q -m x"), "{branch}");
        assert_eq!(fx.commits(&root), before, "side effect despite deny");
        // The allowed control: the report leaves the staged set, another file goes in.
        fx.git(&root, &["restore", "--staged", "--", &report()]);
        write(&root, "a.txt", "changed\n");
        fx.git(&root, &["add", "a.txt"]);
        assert!(fx.host_runs(&root, "git commit -q -m ok"), "{branch}");
        assert_eq!(fx.commits(&root), before + 1, "{branch}");
    }

    // Detached HEAD.
    let root = fx.repo("detached", "main");
    fx.git(&root, &["checkout", "-q", "--detach"]);
    fx.stage(&root, &report());
    fx.refused(&root, "git commit -q -m x");

    // The first commit of a repository: the way out the sentence names works there.
    let root = fx.unborn("unborn", "main");
    fx.stage(&root, &report());
    fx.stage(&root, "a.txt");
    assert!(!fx.host_runs(&root, "git commit -q -m x"));
    assert_eq!(fx.commits(&root), 0);
    fx.git(&root, &["rm", "-q", "--cached", "--", &report()]);
    assert!(fx.host_runs(&root, "git commit -q -m ok"));
    assert_eq!(fx.commits(&root), 1);

    // The deny line keeps the fixed sentence and neither the command nor a path.
    let root = fx.repo("logged", "main");
    fs::create_dir_all(root.join(MOAI_DIR)).unwrap();
    fx.stage(&root, &report());
    let reason = fx.refused(&root, "git commit -q -m UNIQUEMARK7");
    assert!(
        !reason.contains("UNIQUEMARK7") && !reason.contains("r.md"),
        "{reason}"
    );
    let lines = engine_log_lines(&root);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["kind"], "deny");
    assert_eq!(lines[0]["reason"], Value::String(reason));
}

#[test]
fn add_modify_type_change_and_rename_in_are_refused() {
    let fx = Fixture::new();

    // Added; every spelling of a commit that takes the staged set.
    let root = fx.repo("add", "main");
    fx.allowed(&root, "git commit -m x");
    fx.stage(&root, &report());
    for command in [
        "git commit -m x",
        "git commit",
        "git commit --amend --no-edit",
        "git commit --dry-run",
        "git commit --dry-run -m x",
        "git -c core.quotepath=true commit -m x",
        "git -c alias.ci=commit ci -m x",
        "env LC_ALL=C git commit -m x",
        "echo start; git commit -m x",
        "sh -c 'git commit -m x'",
        "if true; then git commit -m x; fi",
        "echo `git commit -m x`",
        "git commit -m x # a note about this commit",
        "git commit \\\n  -m x",
        // A comment in a script handed to a shell names no path.
        "sh -c 'git commit -m x # note'",
        "bash <<'EOF'\ngit commit -m x # note\nEOF",
        "bash <<'EOF'\n# don't stop\ngit commit -m x\nEOF",
    ] {
        fx.refused(&root, command);
    }
    // The hook reads the state before the line runs.
    fx.refused(
        &root,
        &format!("git restore --staged -- {} && git commit -m x", report()),
    );
    // Commands that make no commit are not this guard's.
    fx.allowed(&root, "git status");
    fx.allowed(&root, "git log --grep commit");
    fx.allowed(&root, "echo git commit");

    // Modified.
    let root = fx.repo("modify", "main");
    fx.track(&root, &report());
    fx.allowed(&root, "git commit -m x");
    fx.stage(&root, &report());
    fx.refused(&root, "git commit -m x");

    // Type change: the tracked file becomes a link.
    let root = fx.repo("type", "main");
    fx.track(&root, &report());
    fs::remove_file(root.join(report())).unwrap();
    std::os::unix::fs::symlink("elsewhere", root.join(report())).unwrap();
    fx.git(&root, &["add", "-f", "--", &report()]);
    assert!(
        fx.git(&root, &["diff", "--cached", "--name-status"])
            .starts_with('T'),
        "fixture: a type change"
    );
    fx.refused(&root, "git commit -m x");

    // Renamed into the folder.
    let root = fx.repo("rename", "main");
    fs::create_dir_all(root.join(MOAI_DIR).join("reports")).unwrap();
    fx.git(&root, &["config", "diff.renames", "true"]);
    fx.git(&root, &["mv", "a.txt", &report()]);
    fx.refused(&root, "git commit -m x");

    // A name outside ASCII is still a file under the folder.
    let root = fx.repo("unicode", "main");
    fx.stage(&root, &format!("{MOAI_DIR}/reports/보고 서.md"));
    fx.refused(&root, "git commit -m x");
}

#[test]
fn deletions_rename_out_and_other_paths_pass() {
    let fx = Fixture::new();

    let root = fx.repo("delete", "main");
    fx.track(&root, &report());
    fx.git(&root, &["rm", "-q", "--", &report()]);
    fx.allowed(&root, "git commit -m x");
    fx.allowed(&root, "git commit -am x");

    // A deletion only in the work tree, taken by -a or a pathspec.
    let root = fx.repo("worktree-delete", "main");
    fx.track(&root, &report());
    fs::remove_file(root.join(report())).unwrap();
    fx.allowed(&root, "git commit -am x");
    fx.allowed(&root, &format!("git commit -m x -- {}", report()));
    fx.allowed(&root, "git add -A && git commit -m x");

    let root = fx.repo("rename-out", "main");
    fx.track(&root, &report());
    fx.git(&root, &["config", "diff.renames", "true"]);
    fx.git(&root, &["mv", &report(), "moved.md"]);
    fx.allowed(&root, "git commit -m x");

    // Look-alikes: none is a file below `reports` of a root state folder.
    let root = fx.repo("others", "main");
    for path in [
        "docs/reports/x.md".to_string(),
        "reports/x.md".to_string(),
        format!("{MOAI_DIR}/reports-index.md"),
        format!("{MOAI_DIR}/specs/reports/x.md"),
        format!("{MOAI_DIR}x/reports/x.md"),
        format!("{MOAI_DIR}/report/x.md"),
        format!("nested/{MOAI_DIR}/reports/x.md"),
        format!("{EARLIER_PROJECT_DIR}/reports"),
    ] {
        fx.stage(&root, &path);
    }
    fx.allowed(&root, "git commit -m x");
    fx.allowed(&root, "git commit -am x");
    fx.allowed(&root, "git add -A && git commit -m x");
    // The control: the same set with one report is refused.
    fx.stage(&root, &report());
    fx.refused(&root, "git commit -m x");
}

#[test]
fn commit_all_and_pathspec_changes_are_judged() {
    let fx = Fixture::new();

    // A report changed only in the work tree; a second tracked file changed too.
    let root = fx.repo("worktree", "main");
    fx.track(&root, &report());
    fx.track(&root, "#a");
    write(&root, &report(), "changed\n");
    write(&root, "a.txt", "changed\n");
    let path = report();
    for command in [
        // A quoted file name that starts with `#` hides no path after it.
        format!("git commit -m m '#a' {path}"),
        // Nor does it use up the reading of a comment written after it.
        format!("sh -c \"git commit -m m '#a' {path} # see ../x\""),
        "git commit -a -m x".to_string(),
        "git commit -am x".to_string(),
        "git commit -qam x".to_string(),
        "git commit -m x -a".to_string(),
        "git commit --all -m x".to_string(),
        "git commit -a -m x 2>&1".to_string(),
        format!("git commit -i -m x {path}"),
        format!("git commit -im x -- {path}"),
        format!("git commit --include -m x -- {path}"),
        format!("git commit -m x {path}"),
        format!("git commit -m x -- {path}"),
        format!("git commit -o -m x -- {path}"),
        format!("git commit -m x -- a.txt {MOAI_DIR}"),
        format!("git commit -m x {path}>out.log"),
        // An option after a redirection written with `&` or `|` is still the commit's.
        "git commit 2>&1 -a -m x".to_string(),
        "git commit &> out.log -a -m x".to_string(),
        "git commit >| out.log -a -m x".to_string(),
        // A shell structure word used as an argument cuts off no later option.
        "git commit -m done -a".to_string(),
        "git commit -m if -a".to_string(),
    ] {
        fx.refused(&root, &command);
    }
    for command in [
        "git commit -m x",
        "git commit -uall -m x",
        "git commit -Sabc -m x",
        "git commit --allow-empty -m x",
        "git commit --allow-empty-message -m x",
        "git commit -m -a",
        "git commit --message --all",
        "git commit -F --all",
        "git commit -m x a.txt",
        "git commit -i -m x a.txt",
    ] {
        fx.allowed(&root, command);
    }

    // A report that is staged: only a pathspec commit without -i leaves it out.
    let root = fx.repo("staged", "main");
    fx.stage(&root, &report());
    write(&root, "a.txt", "changed\n");
    for command in [
        "git commit -m x a.txt",
        "git commit -m x -- a.txt",
        "git commit a.txt -m x",
        "git commit --author 'A U <a@example.invalid>' -m x a.txt",
        "git commit --mess x a.txt",
        "git commit -C HEAD a.txt",
        "git commit -m x a.txt > out.log",
        "git commit -m x a.txt >out.log 2>&1",
        "git commit -m x a.txt 2> /dev/null",
        "git commit -m x a.txt < /dev/null",
        "git commit -m x 2>&1 a.txt",
        "git commit -m x >& out.log a.txt",
        "git commit -m x &>> out.log a.txt",
        "git commit -F - a.txt <<'EOF'\nfix the \"quoted\" thing\nEOF",
        "git commit -m x a.txt # the report stays staged",
        "git commit -m \"$(cat <<'EOF'\nfix the \"quoted thing\n\nmore words\nEOF\n)\" a.txt",
        "sh -c 'git commit -m x a.txt # note'",
        "if true; then git commit -m x a.txt; fi",
    ] {
        fx.allowed(&root, command);
    }
    for command in [
        "git commit -i -m x a.txt".to_string(),
        // A `#` word may start a comment after `--` too, so the cut list is judged as well.
        "sh -c 'git commit -m x -- # note'".to_string(),
        "git commit -m x -- '#notes.md'".to_string(),
        "git commit --include -m x a.txt".to_string(),
        "git commit -a -m x".to_string(),
        format!("git commit -m x -- {}", report()),
        // Redirections and heredoc text are no pathspecs: the whole staged set is taken.
        "git commit -m x > out.log".to_string(),
        "git commit -m x >> out.log 2>&1".to_string(),
        "git commit -m x 2> /dev/null".to_string(),
        "git commit -m x &> out.log".to_string(),
        "git commit -F - <<'EOF'\nfix the \"quoted\" thing\nEOF".to_string(),
        "git commit -F - << EOF\nmore words here\nEOF".to_string(),
        "git commit -F - <<-END\n\tmore words here\n\tEND\ngit status".to_string(),
        "git commit -F - <<< 'one line'".to_string(),
        "git commit -m \"$(cat <<'EOF'\nfix the \"quoted\" thing\n\nbody words\nEOF\n)\""
            .to_string(),
        "git commit -m \"$(cat <<'EOF'\nan odd \" quote and more words\nEOF\n)\"".to_string(),
        // A quoted or commented mention of a heredoc hides no later command, and a quote in
        // a comment swallows no later line.
        "echo '<<EOF'\ngit commit -m x\nEOF".to_string(),
        "git status # see <<EOF\ngit commit -m x\nEOF".to_string(),
        "git status # don't stop\ngit commit -m x".to_string(),
        "echo $((1<<2))\ngit commit -m x".to_string(),
        // A script handed to a shell runs.
        "bash <<'EOF'\ngit commit -m x\nEOF".to_string(),
    ] {
        fx.refused(&root, &command);
    }

    // A failed worktree query (a pathspec outside the repository) hides no staged report.
    fx.refused(&root, "git commit -i -m x ../outside.txt");
    // And alone it adds no refusal.
    let root = fx.repo("failing", "main");
    fx.allowed(&root, "git commit -i -m x ../outside.txt");
    fx.allowed(&root, "git commit -m x ../outside.txt");
}

#[test]
fn an_add_on_the_same_line_is_judged() {
    let fx = Fixture::new();
    let path = report();

    // An untracked report.
    let root = fx.repo("untracked", "main");
    fx.track(&root, "#a");
    write(&root, &path, "new\n");
    for command in [
        // A quoted file name that starts with `#` hides no path after it.
        format!("git add '#a' {path} && git commit -m x"),
        // Nor does it use up the reading of a comment written after it.
        format!("sh -c \"git add '#a' {path} # -n\" && git commit -m x"),
        format!("git add {path} && git commit -m x"),
        format!("git add -- {path}; git commit -m x"),
        format!("git stage {path} && git commit -m x"),
        "git add . && git commit -m x".to_string(),
        "git add -A && git commit -m x".to_string(),
        // Cut at a `#` word after `--`, the add takes the whole work tree.
        "sh -c 'git add -A -- # note' && git commit -m x".to_string(),
        "git add -A -- '#notes.md' && git commit -m x".to_string(),
        "git add --all && git commit -m x".to_string(),
        format!("git add -A {MOAI_DIR} && git commit -m x"),
        // Whatever the later commit names.
        format!("git add {path} && git commit -m x a.txt"),
        format!("git add {path} 2>/dev/null && git commit -m x a.txt"),
        format!("sh -c 'git add {path} && git commit -m x'"),
    ] {
        fx.refused(&root, &command);
    }
    for command in [
        "git add -u && git commit -m x".to_string(),
        "git add --update && git commit -m x".to_string(),
        format!("git add -u {MOAI_DIR} && git commit -m x"),
        format!("git add -n {path} && git commit -m x"),
        format!("git add --dry-run {path} && git commit -m x"),
        "git add a.txt && git commit -m x".to_string(),
        "git add && git commit -m x".to_string(),
        format!("git commit -m x && git add {path}"),
        format!("git add {path}"),
    ] {
        fx.allowed(&root, &command);
    }
    // From a subfolder, -A without a pathspec is the whole work tree.
    let sub = root.join("sub");
    fx.refused(&sub, "git add -A && git commit -m x");
    fx.refused(&sub, &format!("git add ../{path} && git commit -m x"));
    fx.allowed(&sub, "git add . && git commit -m x");

    // An ignored report: only a forced add stages it.
    let root = fx.repo("ignored", "main");
    write(&root, ".gitignore", &format!("{MOAI_DIR}/reports/\n"));
    fx.git(&root, &["add", ".gitignore"]);
    fx.git(&root, &["commit", "-q", "-m", "ignore"]);
    write(&root, &path, "new\n");
    for command in [
        format!("git add -f {path} && git commit -m x"),
        format!("git add --force {path} && git commit -m x a.txt"),
        "git add -fA && git commit -m x".to_string(),
        format!("git add -f {MOAI_DIR} && git commit -m x"),
    ] {
        fx.refused(&root, &command);
    }
    fx.allowed(&root, &format!("git add {path} && git commit -m x"));
    fx.allowed(&root, "git add -A && git commit -m x");

    // A tracked report changed in the work tree.
    let root = fx.repo("tracked", "main");
    fx.track(&root, &path);
    write(&root, &path, "changed\n");
    for command in [
        "git add -u && git commit -m x".to_string(),
        format!("git add -u {path} && git commit -m x"),
        format!("git add {path} && git commit -m x"),
    ] {
        fx.refused(&root, &command);
    }
    fx.refused(&root.join("sub"), "git add -u && git commit -m x");

    // A file the line has not made yet is outside the rule.
    let root = fx.repo("later", "main");
    fx.allowed(
        &root,
        &format!("cp a.txt {path} && git add {path} && git commit -m x"),
    );

    // The add's own -C names the work tree it stages in.
    let root = fx.repo("here", "main");
    let other = fx.repo("there", "main");
    write(&other, &path, "new\n");
    fx.refused(
        &root,
        &format!("git -C ../there add {path} && git commit -m x"),
    );
    fx.allowed(&root, &format!("git add {path} && git commit -m x"));
}

#[test]
fn dash_c_and_linked_worktrees_read_their_own_index() {
    let fx = Fixture::new();
    let primary = fx.repo("primary", "main");
    fx.git(&primary, &["worktree", "add", "-q", "-b", "work", "../wt"]);
    let linked = fx.base.join("wt");

    // Staged in the linked worktree only.
    fx.stage(&linked, &report());
    fx.refused(&linked, "git commit -m x");
    fx.refused(&primary, "git -C ../wt commit -m x");
    fx.refused(
        &primary,
        &format!("git -C {} commit -m x", linked.display()),
    );
    fx.refused(&primary, "git -C .. -C wt commit -m x");
    // Each commit of a line is judged in its own folder.
    fx.refused(&primary, "git commit -m a && git -C ../wt commit -m b");
    fx.allowed(&primary, "git commit -m x");
    fx.allowed(&linked, "git -C ../primary commit -m x");

    // Staged in the primary checkout only.
    fx.git(&linked, &["rm", "-q", "-f", "--", &report()]);
    fx.stage(&primary, &report());
    fx.refused(&primary, "git commit -m x");
    fx.refused(&linked, "git -C ../primary commit -m x");
    fx.allowed(&linked, "git commit -m x");
    fx.allowed(&primary, "git -C ../wt commit -m x");
}

#[test]
fn both_folders_match_in_any_case_from_the_root() {
    let fx = Fixture::new();
    let mut case = 0;
    for folder in [MOAI_DIR, EARLIER_PROJECT_DIR] {
        for (state, reports) in [
            (folder.to_string(), "reports"),
            (folder.to_ascii_uppercase(), "Reports"),
            (folder.to_string(), "REPORTS"),
        ] {
            case += 1;
            let path = format!("{state}/{reports}/r.md");
            let root = fx.repo(&format!("staged-{case}"), "main");
            fx.git(&root, &["config", "diff.relative", "true"]);
            fx.allowed(&root.join("sub"), "git commit -m x");
            fx.stage(&root, &path);
            fx.refused(&root, "git commit -m x");
            fx.refused(&root.join("sub"), "git commit -m x");

            let root = fx.repo(&format!("worktree-{case}"), "main");
            fx.git(&root, &["config", "diff.relative", "true"]);
            fx.track(&root, &path);
            write(&root, &path, "changed\n");
            let sub = root.join("sub");
            fx.refused(&sub, "git commit -am x");
            fx.refused(&sub, &format!("git commit -m x -- ../{path}"));

            let root = fx.repo(&format!("added-{case}"), "main");
            fx.git(&root, &["config", "diff.relative", "true"]);
            write(&root, &path, "new\n");
            fx.refused(&root.join("sub"), "git add -A && git commit -m x");
        }
    }
}

#[test]
fn an_unreadable_folder_adds_no_refusal() {
    let fx = Fixture::new();
    let plain = fx.base.join("plain");
    write(&plain, &report(), "new\n");
    write(&plain, "a.txt", "a\n");
    let probe = fx
        .git_command(&plain, &["rev-parse", "--git-dir"])
        .output()
        .unwrap();
    assert!(!probe.status.success(), "fixture: no repository here");
    let path = report();
    for command in [
        "git commit -m x".to_string(),
        "git commit -am x".to_string(),
        format!("git commit -m x -- {path}"),
        // Outside a repository `git diff` compares two files; that is no staged change.
        format!("git commit -m x -- {path} a.txt"),
        "git add -A && git commit -m x".to_string(),
        format!("git add -f {path} && git commit -m x"),
        "git -C missing commit -m x".to_string(),
    ] {
        fx.allowed(&plain, &command);
    }
    // The other guards still judge the call.
    let reason = fx
        .preflight(&plain, "git push --force origin main && git commit -m x")
        .expect("the force push guard refuses");
    assert!(reason.contains("force push"), "{reason}");

    // A folder git cannot answer for does not hide a report staged elsewhere on the line.
    let root = fx.repo("beside", "main");
    fx.stage(&root, &report());
    fx.refused(&root, "git -C missing commit -m a; git commit -m b");
}

#[test]
fn capabilities_name_the_reports_guard() {
    let caps = moai_cli::hook_engine::capabilities("claude");
    let entry = |list: &str| -> String {
        let found: Vec<&str> = caps["tool-preflight"][list]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .filter(|text| text.contains("reports/"))
            .collect();
        assert_eq!(found.len(), 1, "{list}: {found:?}");
        found[0].to_string()
    };
    let guard = entry("guards");
    for part in [
        "git commit",
        "added or changed",
        "root state folder",
        "every branch",
        "dry run",
        "git add or git stage",
    ] {
        assert!(guard.contains(part), "{part}: {guard}");
    }
    let open = entry("not_guarded");
    for part in [
        "cp",
        "redirections",
        "git mv",
        "after a cd",
        "git config aliases",
        "--git-dir",
        "--work-tree",
        "GIT_INDEX_FILE",
        "-p",
        "--interactive",
        "--pathspec-from-file",
        "merge",
        "cherry-pick",
        "revert",
        "rebase",
        "commit-tree",
        "terminal",
        "nested",
    ] {
        assert!(open.contains(part), "{part}: {open}");
    }
    // A structure word used as an argument is read, so it is not listed as unread.
    assert!(!open.contains("-m done -a"), "{open}");
}

/// A repository whose configuration names a program for the ways git could run one while it
/// answers a query. Each program leaves its own file in `markers`.
struct Hostile {
    root: PathBuf,
    markers: PathBuf,
}

impl Hostile {
    /// The names of the programs that ran, sorted.
    fn ran(&self) -> Vec<String> {
        let mut out: Vec<String> = fs::read_dir(&self.markers)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        out.sort();
        out
    }
}

/// A shell command that leaves the marker `name`.
fn mark(markers: &Path, name: &str) -> String {
    format!("touch '{}'", markers.join(name).display())
}

/// An executable that leaves the marker `name` and ends.
fn marking_program(fx: &Fixture, markers: &Path, name: &str) -> String {
    let file = fx.base.join(format!(
        "{}-{name}.sh",
        markers.file_name().unwrap().to_str().unwrap()
    ));
    common::write_executable(&file, &format!("#!/bin/sh\n{}\n", mark(markers, name)));
    file.display().to_string()
}

/// Gives the file a time that differs from the one the index recorded.
fn make_stat_dirty(file: &Path) {
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(old)
        .unwrap();
}

/// The files are committed first, so no program runs while the fixture is built.
fn hostile(fx: &Fixture, name: &str, stage_a_report: bool) -> Hostile {
    let root = fx.repo(name, "main");
    let markers = fx.base.join(format!("markers-{name}"));
    fs::create_dir_all(&markers).unwrap();

    // A nested repository, tracked as a submodule entry, with its own filter.
    let nested = fx.repo(&format!("{name}/sm"), "main");
    write(&nested, ".gitattributes", "* filter=nested\n");
    fx.git(&nested, &["add", ".gitattributes"]);
    fx.git(&nested, &["commit", "-q", "-m", "attributes"]);

    let report = report();
    write(&root, "p.txt", "p\n");
    write(&root, "q.txt", "q\n");
    write(&root, &report, "tracked\n");
    write(
        &root,
        ".gitattributes",
        "* filter=x diff=t\np.txt filter=p\nq.txt filter=e=q\n",
    );
    fx.git(&root, &["add", "-f", "--", ".gitattributes", "p.txt"]);
    fx.git(&root, &["add", "-f", "--", "q.txt", "sm", &report]);
    fx.git(&root, &["commit", "-q", "-m", "files"]);
    if stage_a_report {
        fx.stage(&root, &format!("{MOAI_DIR}/reports/new.md"));
    }

    let set = |repo: &Path, key: &str, value: &str| {
        fx.git(repo, &["config", key, value]);
    };
    let cat = |name: &str| format!("{}; cat", mark(&markers, name));
    set(&root, "filter.x.clean", &cat("filter-x-clean"));
    set(&root, "filter.x.required", "true");
    // A refused handshake: git gives the driver up and goes on, so the later programs run too.
    let process = format!(
        "{}; printf '0008bad\\n0000'; cat >/dev/null",
        mark(&markers, "filter-p-process")
    );
    set(&root, "filter.p.process", &process);
    set(&root, "filter.e=q.clean", &cat("filter-e=q-clean"));
    set(&root, "filter.e=q.required", "true");
    set(&nested, "filter.nested.clean", &cat("submodule-clean"));
    let external = marking_program(fx, &markers, "diff-external");
    set(&root, "diff.external", &external);
    let textconv = marking_program(fx, &markers, "textconv");
    set(&root, "diff.t.textconv", &textconv);
    let hook = mark(&markers, "config-hook-post-index-change");
    set(&root, "hook.indexed.command", &hook);
    set(&root, "hook.indexed.event", "post-index-change");
    common::write_executable(
        &root.join(".git/hooks/post-index-change"),
        &format!("#!/bin/sh\n{}\n", mark(&markers, "hook-post-index-change")),
    );
    set(&root, "core.untrackedCache", "true");
    // Last: from here on, a git call that reads the index would run it.
    let fsmonitor = marking_program(fx, &markers, "fsmonitor");
    set(&root, "core.fsmonitor", &fsmonitor);

    for file in ["a.txt", "p.txt", "q.txt", "sm/a.txt", report.as_str()] {
        make_stat_dirty(&root.join(file));
    }
    Hostile { root, markers }
}

/// A partial clone that lacks one blob and whose remote runs a program.
fn hostile_partial_clone(fx: &Fixture, name: &str) -> Hostile {
    let root = fx.repo(name, "main");
    let markers = fx.base.join(format!("markers-{name}"));
    fs::create_dir_all(&markers).unwrap();
    let blob = fx.git(&root, &["rev-parse", "HEAD:a.txt"]);
    let object = root.join(".git/objects").join(&blob[..2]).join(&blob[2..]);
    fs::remove_file(object).unwrap();
    let remote = format!("ext::{}", marking_program(fx, &markers, "lazy-fetch"));
    for (key, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
        ("remote.origin.url", remote.as_str()),
        // Wins over a `protocol.allow` override.
        ("protocol.ext.allow", "always"),
    ] {
        fx.git(&root, &["config", key, value]);
    }
    make_stat_dirty(&root.join("a.txt"));
    Hostile { root, markers }
}

/// A `git` first on `PATH` that runs `before` and then the real one.
fn git_wrapper(fx: &Fixture, name: &str, before: &str) -> String {
    let mut shell = Command::new("sh");
    let found = fx
        .isolate(&mut shell)
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let real = String::from_utf8(found.stdout).unwrap().trim().to_string();
    let bin = fx.base.join(name);
    fs::create_dir_all(&bin).unwrap();
    common::write_executable(
        &bin.join("git"),
        &format!("#!/bin/sh\n{before}\nexec '{real}' \"$@\"\n"),
    );
    let path = std::env::var("PATH").unwrap_or_default();
    format!("{}:{path}", bin.display())
}

#[test]
fn the_queries_run_no_program_the_repository_names() {
    let fx = Fixture::new();
    let elsewhere = fx.base.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();

    // The fixtures are live: git itself runs these programs for plain questions.
    let control = hostile(&fx, "control", false);
    for args in [&["diff", "--name-only"][..], &["status"][..]] {
        fx.git_command(&control.root, args).output().unwrap();
    }
    let live = control.ran();
    for name in [
        "config-hook-post-index-change",
        "filter-e=q-clean",
        "filter-p-process",
        "filter-x-clean",
        "fsmonitor",
        "hook-post-index-change",
        "submodule-clean",
    ] {
        assert!(
            live.iter().any(|r| r == name),
            "{name} is not live: {live:?}"
        );
    }
    let control = hostile_partial_clone(&fx, "control-partial");
    fx.git_command(&control.root, &["diff", "--name-only"])
        .output()
        .unwrap();
    assert_eq!(control.ran(), ["lazy-fetch"], "the partial clone is live");

    // Lines that reach every query: staged, work tree and untracked, here and through -C.
    let lines = |repo: &Hostile| -> Vec<(PathBuf, String)> {
        let at = repo.root.display();
        vec![
            (repo.root.clone(), "git commit -a -m x".to_string()),
            (
                repo.root.clone(),
                "git add . && git commit -m x".to_string(),
            ),
            (repo.root.clone(), "git commit -m x -- .".to_string()),
            (elsewhere.clone(), format!("git -C {at} commit -a -m x")),
            (
                elsewhere.clone(),
                format!("git -C {at} add . && git -C {at} commit -m x"),
            ),
        ]
    };
    let unchanged = hostile(&fx, "unchanged", false);
    let changed = hostile(&fx, "changed", false);
    write(&changed.root, &report(), "changed\n");
    let staged = hostile(&fx, "staged", true);
    let partial = hostile_partial_clone(&fx, "partial");
    let mut ran = Vec::new();
    let mut wrong = Vec::new();
    for (name, repo, refused) in [
        ("unchanged", &unchanged, false),
        ("changed", &changed, true),
        ("staged", &staged, true),
        ("partial", &partial, false),
    ] {
        for (cwd, line) in lines(repo) {
            let answer = fx.preflight(&cwd, &line);
            answer
                .iter()
                .for_each(|reason| assert_reports_sentence(reason));
            if answer.is_some() != refused {
                wrong.push((name, line, refused));
            }
        }
        ran.push((name, repo.ran()));
    }
    assert!(
        ran.iter().all(|(_, programs)| programs.is_empty()),
        "programs ran: {ran:?}"
    );
    assert_eq!(wrong, Vec::new(), "(fixture, line, must be refused)");

    // Every query carries the overrides, those git would not need today included.
    let log = fx.base.join("git-calls");
    let record = format!(
        "printf '%s lazy=%s transports=[%s]\\n' \"$*\" \"${{GIT_NO_LAZY_FETCH-unset}}\" \
         \"${{GIT_ALLOW_PROTOCOL-unset}}\" >> '{}'",
        log.display()
    );
    let logging = git_wrapper(&fx, "logging", &record);
    let logged = hostile(&fx, "logged", false);
    fx.preflight_on(&logging, &logged.root, "git add . && git commit -a -m x");
    let calls = fs::read_to_string(&log).unwrap();
    // Told apart from other git calls by what only these queries pass.
    let queries: Vec<&str> = calls
        .lines()
        .filter(|l| {
            [
                "--no-relative",
                "--untracked-files=no",
                "--full-name",
                "(filter|hook)",
            ]
            .iter()
            .any(|own| l.contains(own))
        })
        .collect();
    for kind in [" config -z ", " ls-files ", " diff --cached ", " status "] {
        assert!(queries.iter().any(|q| q.contains(kind)), "{kind}: {calls}");
    }
    for query in &queries {
        for part in [
            "--no-optional-locks",
            "-c core.fsmonitor=false",
            "-c core.untrackedCache=false",
            "-c core.hooksPath=/dev/null",
            "-c protocol.allow=never",
            "lazy=1",
            "transports=[]",
        ] {
            assert!(query.contains(part), "{part}: {query}");
        }
        if query.contains(" diff ") {
            for part in ["--no-ext-diff", "--no-textconv"] {
                assert!(query.contains(part), "{part}: {query}");
            }
        }
        if query.contains(" diff ") || query.contains(" status ") {
            let part = "--ignore-submodules=dirty";
            assert!(query.contains(part), "{part}: {query}");
        }
    }

    // Without the list of filter drivers no work tree content is compared; the staged set
    // still decides.
    let unlisted = git_wrapper(
        &fx,
        "unlisted",
        "case \"$*\" in *'(filter|hook)'*) exit 128 ;; esac",
    );
    let changed = hostile(&fx, "unlisted-changed", false);
    write(&changed.root, &report(), "changed\n");
    let answer = fx.preflight_on(&unlisted, &changed.root, "git commit -a -m x");
    assert_eq!(answer, None);
    assert_eq!(changed.ran(), Vec::<String>::new());
    let staged = hostile(&fx, "unlisted-staged", true);
    let answer = fx.preflight_on(&unlisted, &staged.root, "git commit -a -m x");
    assert!(answer.is_some(), "the staged report is still refused");
    assert_eq!(staged.ran(), Vec::<String>::new());
}

/// Commits a report that holds `content`.
fn track_bytes(fx: &Fixture, root: &Path, path: &str, content: &[u8]) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
    fx.git(root, &["add", "-f", "--", path]);
    fx.git(root, &["commit", "-q", "-m", "track"]);
}

/// Lines on which only the work tree can hold the report: nothing of it is staged.
const WORKTREE_ONLY_LINES: [&str; 2] =
    ["git commit -a -m x", "git add -u && git commit -m x a.txt"];

#[test]
fn each_kind_of_work_tree_change_is_judged() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let fx = Fixture::new();
    let path = report();
    let text: &[u8] = b"one\n";
    let binary: &[u8] = b"a\0b\n";
    let judged = |root: &Path, kind: &str, refused: bool| {
        for line in WORKTREE_ONLY_LINES {
            let answer = fx.preflight(root, line);
            assert_eq!(answer.is_some(), refused, "{kind}: {line}: {answer:?}");
        }
    };

    // A change of a tracked report, whatever its kind, is taken.
    type Change = fn(&Path);
    let changes: [(&str, &[u8], Change); 5] = [
        ("content", text, |file| fs::write(file, "two\n").unwrap()),
        ("emptied", text, |file| fs::write(file, "").unwrap()),
        ("mode", text, |file| {
            fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap()
        }),
        ("binary", binary, |file| fs::write(file, b"a\0c\n").unwrap()),
        // The file's bytes are the link's target, so only the type differs.
        ("type", b"a.txt", |file| {
            fs::remove_file(file).unwrap();
            symlink("a.txt", file).unwrap();
        }),
    ];
    for (kind, committed, change) in changes {
        let root = fx.repo(kind, "main");
        track_bytes(&fx, &root, &path, committed);
        change(&root.join(&path));
        judged(&root, kind, true);
    }

    // A file added with the intent to add it, with and without content.
    for (kind, content) in [("intent", "new\n"), ("intent-empty", "")] {
        let root = fx.repo(kind, "main");
        write(&root, &path, content);
        fx.git(&root, &["add", "-N", "-f", "--", &path]);
        judged(&root, kind, true);
    }

    // A report changed here and deleted by the other side of a merge: it is still there.
    let root = fx.repo("unmerged", "main");
    fx.track(&root, &path);
    fx.git(&root, &["checkout", "-q", "-b", "side"]);
    fx.git(&root, &["rm", "-q", "--", &path]);
    fx.git(&root, &["commit", "-q", "-m", "remove"]);
    fx.git(&root, &["checkout", "-q", "main"]);
    write(&root, &path, "ours\n");
    fx.git(&root, &["commit", "-q", "-a", "-m", "ours"]);
    let merged = fx.git_command(&root, &["merge", "side"]).output().unwrap();
    assert!(!merged.status.success(), "the merge must conflict");
    fx.refused(&root, "git add -u && git commit -m x a.txt");

    // Only the time differs, or the report is gone: the commit takes no change of it.
    for (kind, committed) in [
        ("time", text),
        ("time-binary", binary),
        ("time-empty", b"".as_slice()),
    ] {
        let root = fx.repo(kind, "main");
        track_bytes(&fx, &root, &path, committed);
        make_stat_dirty(&root.join(&path));
        judged(&root, kind, false);
        // Why the query is `status`: these other ways to ask list a change of time alone,
        // `diff-files --numstat` only for a binary file.
        let unrefreshed = fx.git(
            &root,
            &["-c", "diff.autoRefreshIndex=false", "diff", "--name-only"],
        );
        assert!(unrefreshed.contains(&path), "{kind}: {unrefreshed:?}");
        let numstat = fx.git(&root, &["diff-files", "--numstat"]);
        assert_eq!(
            numstat.contains(&path),
            kind == "time-binary",
            "{kind}: {numstat:?}"
        );
    }
    let root = fx.repo("removed", "main");
    track_bytes(&fx, &root, &path, text);
    fs::remove_file(root.join(&path)).unwrap();
    judged(&root, "removed", false);
}

#[test]
fn the_queries_leave_the_index_as_it_is() {
    let fx = Fixture::new();
    let root = fx.repo("index", "main");
    let binary = format!("{MOAI_DIR}/reports/b.bin");
    track_bytes(&fx, &root, &report(), b"one\n");
    track_bytes(&fx, &root, &binary, b"a\0b\n");
    let elsewhere = fx.base.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    let through = format!("git -C {} commit -a -m x", root.display());
    let index = root.join(".git/index");
    let dirty = || {
        for file in [report(), binary.clone(), "a.txt".to_string()] {
            make_stat_dirty(&root.join(file));
        }
    };
    // Together the lines reach the staged, work tree and untracked queries.
    for (cwd, line) in [
        (&root, "git commit -a -m x"),
        (&root, "git add . && git commit -m x"),
        (&root, "git commit -m x"),
        (&root, "git commit -m x -- ."),
        (&elsewhere, through.as_str()),
    ] {
        dirty();
        let before = fs::read(&index).unwrap();
        assert_eq!(fx.preflight(cwd, line), None, "{line}");
        assert!(
            fs::read(&index).unwrap() == before,
            "{line}: the index was rewritten"
        );
    }
    // The fixture is live: a plain `git diff` rewrites this index.
    dirty();
    let before = fs::read(&index).unwrap();
    fx.git(&root, &["diff", "--name-only"]);
    assert!(fs::read(&index).unwrap() != before, "the fixture is live");
}

#[test]
fn text_the_shell_may_run_is_judged() {
    let fx = Fixture::new();
    let root = fx.repo("staged", "main");
    fx.stage(&root, &report());
    write(&root, "a.txt", "changed\n");
    let refused = [
        // A `sh` without ANSI-C words (dash) closes `$'\'` at the second quote and runs the
        // substitution. The quotes pair up in that reading, so no open-quote fallback applies:
        // only the reading made without ANSI-C words sees the commit.
        "echo $'\\'; echo \"$(git commit -m x)\"; echo ' #'",
        // A `#` that starts no comment.
        "echo $(date)#x; git commit -m x",
        "echo ${x:- #}; git commit -m x",
        "x=`date # now`; git commit -m x",
        "echo a\\ #b; git commit -m x",
        // A here-document body that runs.
        "if true; then bash <<EOF\ngit commit -m x\nEOF\nfi",
        "bash<<EOF\ngit commit -m x\nEOF",
        ". /dev/stdin <<EOF\ngit commit -m x\nEOF",
        "cat <<EOF | sh\ngit commit -m x\nEOF",
        "cat <<EOF\n$(git commit -m x)\nEOF",
        "cat <<EOF\nit's $(git commit -m x)\nEOF",
        // An unquoted body expands `$(…)` and backticks whatever its quote marks say.
        "cat <<EOF\nit's $(git commit -m x) isn't\nEOF",
        "cat <<EOF\nit's `git commit -m x` isn't\nEOF",
        "cat <<'A' <<B\nx\nA\nit's $(git commit -m x) isn't\nB",
        // A second here-document behind quote marks that pair up.
        "cat <<EOF\nit's\nEOF\ncat <<EOF\n$(git commit -m x) isn't\nEOF",
        // Quote marks, backslashes and a continuation inside the names.
        "cat <<EOF\nit's $(g''it commit -m x) isn't\nEOF",
        "echo $'it\\'s'; g\\it c''ommit -m x",
        "cat <<EOF\nit's $(g\\\nit commit -m x) isn't\nEOF",
        // `<<` that opens no here-document.
        "echo $((1<<2))\ngit commit -m x\n2",
        // A body is left out only when it is certainly a commit message. Each commit written
        // outside a body names `a.txt`, so the body alone decides.
        "git commit -F - a.txt <<EOF\n$(git commit -m x)\nEOF",
        ". /dev/stdin <<'EOF'\ngit commit -m x\nEOF",
        "git commit -F - a.txt <<'EOF' && . /dev/stdin\ngit commit -m x\nEOF",
        "git commit -F - a.txt; . /dev/stdin <<'EOF'\ngit commit -m x\nEOF",
        "git commit -F - a.txt <<'A' <<'B'\nwords\nA\ngit commit -m x\nB",
        "cat <<EOF\ngit commit -F - a.txt <<'X'\n$(git commit -m x)\nX\nEOF",
        // A substitution inside double quotes runs, nested ones too.
        "echo \"$(git commit -m x)\"",
        "x=\"$(git commit -m x)\"",
        "echo \"`git commit -m x`\"",
        "echo \"$(echo \"$(git commit -m x)\")\"",
        "echo \"$(echo \"$(echo \"$(git commit -m x)\")\")\"",
        "echo \"$(echo \"`git commit -m x`\")\"",
        "git commit -m \"$(git commit -m y)\" a.txt",
        // A script handed to a shell or `eval` is read as a line of its own.
        "sh -c \"cat <<EOF\nit's \\$(git commit -m x) isn't\nEOF\"",
        "bash -c 'echo $(date)#x; git commit -m x'",
        "bash -c \"echo hi # don't\ngit commit -m x\"",
        "eval \"echo hi # don't\ngit commit -m x\"",
        // Double quotes inside a double-quoted substitution break the line's own words, so the
        // double-quoted word counts as one word. The first line is refused without that.
        "git commit -m \"$(date +%F)\"",
        "git commit -m \"$(date \"+%F %T\")\"",
        "git commit -m \"fix: $(git log -1 --format=\"%h %s\")\"",
        "X=\"$(echo \"a b\")\" git commit -m x",
        // An ANSI-C quote ends at a quote mark that no backslash takes: `$'\''` is one quote
        // mark, so the commit after it is not inside a quote.
        "echo $'\\''; git commit -m x; echo \\'",
        // `$$` is the process id, so the quote after it is a plain one (bash run on echo
        // stand-ins: the commands run). Only the third dollar of `$$$'\''` starts an ANSI-C word.
        "echo $$'\\'; git commit -m x; echo ''",
        "echo $$'\\'$(git commit -m x)''",
        "echo $$'\\'; echo ' # '; git commit -m x",
        "echo $$$'\\''; git commit -m x",
        // Words the zsh puts before a command.
        "noglob git commit -m x",
        "nocorrect git commit -m x",
        "repeat 1 git commit -m x",
        "noglob nocorrect git commit -m x",
    ];
    // The report stays staged: each line commits `a.txt` alone. Where a message is a
    // here-document, reading it as commands would refuse the line.
    let allowed = [
        "git commit -m \"$(cat <<'EOF'\nfix the \"quoted thing\nEOF\n)\" a.txt",
        "git commit --message=\"$(cat <<'EOF'\nfix the \"quoted thing\nEOF\n)\" a.txt",
        "git commit --message \"$(cat <<'EOF'\nfix the \"quoted thing\nEOF\n)\" a.txt",
        "git commit -qm \"$(cat <<\"EOF\"\nfix the \"quoted thing\nEOF\n)\" a.txt",
        "git commit -F - a.txt <<'EOF'\nthe guard doesn't read this\nEOF",
        "git commit -F- a.txt <<\\EOF\nthe guard doesn't read this\nEOF",
        "git commit --file=- a.txt <<-'EOF'\n\tthe guard doesn't read this\n\tEOF",
        "git commit a.txt --file - <<'EOF'\nthe guard doesn't read this\nEOF",
        "git commit -m x a.txt # the report stays staged",
        // A message that names a commit is still a message.
        "git commit -F - a.txt <<'EOF'\ngit commit doesn't need this\nEOF",
        "git commit -m \"$(cat <<'EOF'\ngit commit doesn't need this\nEOF\n)\" a.txt",
        // A substitution that takes no report.
        "echo \"$(git commit -m x a.txt)\"",
        "echo \"$(git rev-parse HEAD)\"",
        // An open quote in a script says nothing about the commit beside it.
        "bash -c \"echo it's\" && git commit -m x a.txt",
        // The one-word reading adds no refusal where the commit names `a.txt`.
        "git commit -m \"$(date \"+%F %T\")\" a.txt",
        "git commit -m \"fix: $(git log -1 --format=\"%h %s\")\" a.txt",
        "X=\"$(echo \"a b\")\" git commit -m x a.txt",
        "echo $'\\''; git commit -m x a.txt; echo \\'",
        // The quote after `$$` ends where bash ends it, so the ` # ` is inside a quote and the
        // text after it is no comment: a commit that the line really runs, of `a.txt` only.
        "echo $$'\\'; echo ' # '; git commit -m x a.txt",
        "echo $$'\\'; git commit -m x a.txt; echo ''",
        "noglob git commit -m x a.txt",
        "repeat 2 git commit -m x a.txt",
    ];
    // A commit that cannot be split out may stage and take reports that are not staged yet.
    let modified = fx.repo("modified", "main");
    fx.track(&modified, &report());
    write(&modified, &report(), "changed\n");
    let untracked = fx.repo("untracked", "main");
    write(&untracked, &report(), "new\n");
    let ignored = fx.repo("ignored", "main");
    write(&ignored, ".gitignore", &format!("{MOAI_DIR}/reports/\n"));
    write(&ignored, &report(), "new\n");
    let [added, forced] = ["", "-f "].map(|flag| {
        format!(
            "cat <<EOF\nit's $(git add {flag}{} && git commit -m x) isn't\nEOF",
            report()
        )
    });
    let all = "cat <<EOF\nit's $(git commit -a -m x) isn't\nEOF";
    // The add and the commit on either side of a substitution or a script.
    let path = report();
    let add_then_substitution = format!("git add {path} && echo \"$(git commit -m x)\"");
    let substitution_then_commit = format!("echo \"$(git add {path})\" && git commit -m x");
    let add_then_script = format!("git add {path} && sh -c 'echo \"$(git commit -m x)\"'");
    // A forced add, spelled in a cluster and in full.
    let [cluster, long] = ["-Af", "--force"].map(|flag| {
        format!("cat <<EOF\nit's $(git add {flag} {path} && git commit -m x) isn't\nEOF")
    });
    // A force option dressed by the shell: `$'…'`, the default value of a variable, and an
    // expansion inside a cluster.
    let [dollar, default, inside] = ["$'-f'", "${F:--f}", "-A${x}f"].map(|flag| {
        format!("cat <<EOF\nit's $(git add {flag} {path} && git commit -m x) isn't\nEOF")
    });
    // A force option written inside, or against, a variable expansion.
    let joined = ["$F-f", "${F:+-f}", "${F-\"-f\"}", "${F/x/-f}"].map(|flag| {
        format!("cat <<EOF\nit's $(git add {flag} {path} && git commit -m x) isn't\nEOF")
    });
    // The session folder is clean, so only the reading that keeps a doubtful `#` finds the commit
    // in the other folder.
    let clean = fx.repo("clean", "main");
    // An unquoted substitution among a command's words is one word: the words after it count.
    let before_path = format!("git commit -m $(date +%s) -- {path}");
    let added_after = format!("git add $(pwd)/a.txt {path} && git commit -m x");
    // The same force options on an add written on the line itself, and one that is the only word
    // after `-A`.
    let on_the_line = ["${F:--f}", "${F:+-f}", "$F-f", "${F-\"-f\"}"]
        .map(|flag| format!("git add {flag} {path} && git commit -m x"));
    // A substitution leaves the other words of its command as they are.
    let kept = [
        format!("git commit -m\"$(date)\" {path}"),
        format!("git commit -m\"`date`\" {path}"),
        format!("git commit -m x \"$(pwd)/a\" {path}"),
        format!("git add \"$(pwd)/a\" {path} && git commit -m x"),
    ];
    // An abbreviated long option of `git add` that widens what it stages (git 2.54.0,
    // `git add -h`): `--f` and `--fo` are `--force`, `--al` is `--all`, `--up` is `--update`.
    // `--d` is `--dry-run` for git, and still counts as a real add here.
    let abbreviated = [
        format!("git add --f {path} && git commit -m x"),
        format!("git add --fo {path} && git commit -m x"),
        format!("git add --d {path} && git commit -m x"),
    ];
    // The prefixes of zsh before a command, on an add and a commit.
    let prefixed = format!("noglob git add -f {path} && noglob git commit -m x");
    let unstaged = [
        (&ignored, abbreviated[0].as_str()),
        (&ignored, abbreviated[1].as_str()),
        (&untracked, abbreviated[2].as_str()),
        (&untracked, "git add --al && git commit -m x"),
        (&modified, "git add --up && git commit -m x"),
        (&ignored, prefixed.as_str()),
        (&modified, kept[0].as_str()),
        (&modified, kept[1].as_str()),
        (&modified, kept[2].as_str()),
        (&modified, kept[3].as_str()),
        (&modified, all),
        (&modified, "echo $'it\\'s'; git commit -a -m x"),
        (&untracked, added.as_str()),
        (&ignored, forced.as_str()),
        (&untracked, add_then_substitution.as_str()),
        (&untracked, substitution_then_commit.as_str()),
        (&untracked, add_then_script.as_str()),
        (&ignored, cluster.as_str()),
        (&ignored, long.as_str()),
        (&ignored, dollar.as_str()),
        (&ignored, default.as_str()),
        (&ignored, inside.as_str()),
        (&ignored, joined[0].as_str()),
        (&ignored, joined[1].as_str()),
        (&ignored, joined[2].as_str()),
        (&ignored, joined[3].as_str()),
        (&clean, "echo $(date)#x; git -C ../staged commit -m x"),
        (&modified, "git commit -m $(date +%s) -a"),
        (&modified, "git commit -m $((1+1)) -a"),
        (&modified, "git commit -F <(echo x) -a"),
        (&modified, "echo $(git commit -m $(date +%s) -a)"),
        (&modified, "if true; then git commit -m $(date +%s) -a; fi"),
        (&modified, before_path.as_str()),
        (&untracked, added_after.as_str()),
        (&ignored, on_the_line[0].as_str()),
        (&ignored, on_the_line[1].as_str()),
        (&ignored, on_the_line[2].as_str()),
        (&ignored, on_the_line[3].as_str()),
        (&ignored, "git add -A ${F:--f} && git commit -m x"),
    ];
    // Every case is asked before any is judged, so one run names them all.
    let mut passed = Vec::new();
    let mut other = Vec::new();
    let staged = refused.iter().map(|command| (&root, *command));
    for (cwd, command) in staged.chain(unstaged) {
        match fx.preflight(cwd, command) {
            None => passed.push(command),
            Some(reason) if !reason.contains("reports/") => other.push((command, reason)),
            Some(reason) => assert_reports_sentence(&reason),
        }
    }
    let mut denied: Vec<_> = allowed
        .iter()
        .filter(|command| fx.preflight(&root, command).is_some())
        .map(|command| ("report staged", *command))
        .collect();
    // With no staged report the same lines add no refusal.
    let plain = fx.repo("nothing-staged", "main");
    for command in [
        "echo $(date)#x; git commit -m x",
        "cat <<EOF\nit's $(git commit -m x)\nEOF",
        "cat <<EOF\nit's $(git commit -m x) isn't\nEOF",
    ] {
        if fx.preflight(&plain, command).is_some() {
            denied.push(("nothing staged", command));
        }
    }
    // A report that is only deleted, and one that only a forced add would stage.
    let removed = fx.repo("removed", "main");
    fx.track(&removed, &report());
    fs::remove_file(removed.join(report())).unwrap();
    for (kind, cwd, command) in [
        ("deleted", &removed, all),
        ("ignored", &ignored, added.as_str()),
        // The path after a substitution names no report.
        ("modified", &modified, "git commit -m $(date +%s) a.txt"),
        // Only the words of the add are asked for a force option.
        (
            "ignored",
            &ignored,
            "git add a.txt && git commit -m x; tail -f log",
        ),
        // `--file` is no force option.
        (
            "ignored",
            &ignored,
            "cat <<EOF\nit's $(git commit --file=notes) isn't\nEOF",
        ),
    ] {
        if fx.preflight(cwd, command).is_some() {
            denied.push((kind, command));
        }
    }
    assert!(
        passed.is_empty() && other.is_empty() && denied.is_empty(),
        "passed, must be refused: {passed:#?}\nrefused by another sentence: {other:#?}\n\
         refused, must pass: {denied:#?}"
    );
}

/// How many words that start with `#` the cost cases put behind a command.
const MANY_HASH_WORDS: usize = 600;

/// How many hash words the reference judgment carries: the same preflight and reading path at
/// a tiny size, measured in this process right before the judged run (C-737).
const REFERENCE_HASH_WORDS: usize = 3;

/// The absolute ceiling for one preflight of a many-hash-word line: well over the worst run
/// measured under heavy machine load (9.0 s at a 1-minute load of 173, 2026-12-04), so only a
/// real slowdown trips it — a startup-cost regression included, which the relative judgment
/// below cannot see because it slows the reference just the same (C-737).
const HASH_WORDS_CEILING: Duration = Duration::from_secs(20);

/// How many times the reference judgment a judged run may take. Reference and judged run slow
/// down together under machine load, so the multiple stays stable where the old fixed 5 s
/// budget failed; an input-dependent regression breaks it. Calibrated on 2026-12-04 (the
/// READY note carries the numbers): the clean-tree ratio measured 4.0 and 3.5 in two machine
/// states; a 10x-queries uniform mutant kept the ratio at 4.2 (it is the ceiling's catch);
/// an input-dependent mutant that re-reads the line per quoted chunk moved the ratio to 16.0
/// and must fail.
const HASH_WORDS_MULTIPLE: u32 = 12;

/// `head` followed by `words` quoted `#` words, each of which may start a comment in a script
/// a shell reads, so each adds a reading of the arguments.
fn with_hash_words(head: &str, words: usize) -> String {
    format!("{head}{}", " '#'".repeat(words))
}

/// [`with_hash_words`] at the cost size.
fn with_many_hash_words(head: &str) -> String {
    with_hash_words(head, MANY_HASH_WORDS)
}

/// Times one preflight of `command` in `cwd`.
fn timed_preflight(fx: &Fixture, cwd: &Path, command: &str) -> (Duration, Option<String>) {
    let started = Instant::now();
    let answer = fx.preflight(cwd, command);
    (started.elapsed(), answer)
}

/// The reference judgment: the slowest of three preflights of the tiny reference line in the
/// same process. The slowest of the three keeps a scheduling jitter from shrinking the
/// reference and turning the relative judgment into a false pass.
fn reference_judgment(fx: &Fixture, cwd: &Path, head: &str) -> Duration {
    let line = with_hash_words(head, REFERENCE_HASH_WORDS);
    let mut worst = Duration::ZERO;
    for _ in 0..3 {
        let (took, answer) = timed_preflight(fx, cwd, &line);
        assert_eq!(answer, None, "the reference line passes");
        if took > worst {
            worst = took;
        }
    }
    worst
}

/// The budget judgment: the generous absolute ceiling first, then the in-process multiple of
/// the reference. Both measured values go into the failure message (C-737).
fn assert_within_budget(judged: Duration, reference: Duration, what: &str) {
    let ratio = judged.as_secs_f64() / reference.as_secs_f64().max(1e-6);
    assert!(
        judged <= HASH_WORDS_CEILING,
        "{what}: {judged:?} is over the absolute ceiling {HASH_WORDS_CEILING:?}"
    );
    assert!(
        ratio <= f64::from(HASH_WORDS_MULTIPLE),
        "{what}: {judged:?} is {ratio:.1}x the reference {reference:?}, over the {}x budget",
        HASH_WORDS_MULTIPLE
    );
}

/// TEMPORARY C-737 sampling probe — deleted before any commit. Runs one judged preflight,
/// samples the hook child from inside the test, and prints the hot frames so the word-cost
/// site is named from measurement.
#[test]
fn budget_sample_probe_prints_only() {
    let fx = Fixture::new();
    let clean = fx.repo("probe", "main");
    let line = with_many_hash_words("git commit -m x");
    let input = serde_json::json!({"session_id": "s", "hook_event_name": "PreToolUse",
        "tool_name": "Bash", "tool_use_id": "t1",
        "tool_input": {"command": line}, "cwd": clean})
    .to_string();
    let mut hook = fx.home.command(&[
        "hook-dispatch",
        "--host",
        "claude",
        "--event",
        "tool-preflight",
    ]);
    let mut child = fx
        .isolate(&mut hook)
        .current_dir(&clean)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    common::feed_stdin(&mut child, input.as_bytes());
    let report = std::env::temp_dir().join("c737-sample.txt");
    let _ = std::process::Command::new("sample")
        .arg(pid.to_string())
        .arg("3")
        .arg("-file")
        .arg(&report)
        .status();
    let out = child.wait_with_output().unwrap();
    eprintln!(
        "PROBE child exit {:?} stdout {}b stderr {}",
        out.status,
        out.stdout.len(),
        String::from_utf8_lossy(&out.stderr)
    );
    if let Ok(text) = std::fs::read_to_string(&report) {
        let lines: Vec<&str> = text.lines().collect();
        for (i, l) in lines.iter().enumerate() {
            if l.contains("Call graph") {
                for l in &lines[i..(i + 40).min(lines.len())] {
                    eprintln!("PROBE {l}");
                }
                break;
            }
        }
    }
}

#[test]
fn many_hash_words_are_judged_within_a_limit() {
    let fx = Fixture::new();
    let line = with_many_hash_words("git commit -m x");

    // The reference judgment is measured in this process first: the same preflight on a
    // three-hash-word line (C-737).
    let clean = fx.repo("clean", "main");
    let reference = reference_judgment(&fx, &clean, "git commit -m x");

    // A clean folder: nothing to refuse, and the answer comes in time.
    let (took, answer) = timed_preflight(&fx, &clean, &line);
    assert_eq!(answer, None, "a clean folder passes");
    assert_within_budget(took, reference, "clean folder");

    // A staged report: refused, and in time.
    let staged = fx.repo("staged", "main");
    fx.stage(&staged, &report());
    let started = Instant::now();
    let reason = fx.refused(&staged, &line);
    let took = started.elapsed();
    assert_within_budget(took, reference, "staged report");
    assert_reports_sentence(&reason);
}

/// A line cut off by the reading cap is judged on the session folder as broadly as a hidden
/// commit, and forced: an ignored report that a `git add -f` would stage refuses it.
#[test]
fn a_line_cut_off_by_the_cap_is_judged_forced_on_the_session_folder() {
    let fx = Fixture::new();
    let line = with_many_hash_words("git commit -m x");
    let ignored = fx.repo("ignored", "main");
    write(&ignored, ".gitignore", &format!("{MOAI_DIR}/reports/\n"));
    fx.git(&ignored, &["add", ".gitignore"]);
    fx.git(&ignored, &["commit", "-q", "-m", "ignore"]);
    write(&ignored, &report(), "ignored\n");
    // Nothing is staged or changed, and the report is ignored: a plain commit takes none.
    fx.allowed(&ignored, "git commit -m x");
    let reference = reference_judgment(&fx, &ignored, "git commit -m x");
    let started = Instant::now();
    fx.refused(&ignored, &line);
    let took = started.elapsed();
    assert_within_budget(took, reference, "ignored report");
}

#[test]
fn many_hash_words_keep_the_force_push_answer() {
    let fx = Fixture::new();
    let clean = fx.repo("clean", "main");
    let line = with_many_hash_words("git push --force origin feature/x && git commit -m x");
    let reference = reference_judgment(&fx, &clean, "git commit -m x");
    for (mode, decision) in [(None, "ask"), (Some("bypassPermissions"), "deny")] {
        let started = Instant::now();
        let (answer, reason) = fx.decision(&clean, &line, mode);
        let took = started.elapsed();
        assert_within_budget(took, reference, &format!("{mode:?}"));
        assert_eq!(answer, decision, "{mode:?}: {reason}");
        assert!(reason.contains("force push"), "{mode:?}: {reason}");
    }
}
