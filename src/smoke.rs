//! The smoke harness the lanes and the auditors share (SPEC-20261119-smoke-harness, moved to
//! Rust by SPEC-20261210-rust-smoke-harness).
//!
//! Usage (through the wrapper, `tools/smoke/run.sh`, or directly):
//!   moai smoke <area> [--bin PATH] [--repo ROOT] [--keep]
//!   area: install | update | project | launcher | all
//!
//! It boots the built binary in an empty temporary HOME and a temporary git project, runs the
//! steps of the area and prints one trace line per step:
//!
//!   smoke: start area=update bin=... root=...
//!   [ok]   stage-package (0.02s)
//!   [FAIL] preview (0.31s): exit code 1
//!     command: ...
//!     exit: 1
//!     stdout: ...
//!     stderr: ...
//!   smoke: update fail steps=2 failed=preview time=0.4s
//!
//! The last line is always `smoke: <area> pass|fail steps=<n> ...`. Exit codes: 0 = pass,
//! 1 = a step failed, 2 = usage error or a refused temporary base.
//!
//! Isolation: the environment of every step is built from nothing but HOME, PATH, TMPDIR, the
//! locale, the terminal and the git settings, so the caller's keys, host variables and HOME
//! never reach a step; the step PATH is the harness's own folder plus /usr/bin and /bin (on
//! Windows: plus the folder of git.exe, and USERPROFILE, TEMP and TMP name the temporary
//! folders too, with SystemRoot passed on, see `isolated_env`). The
//! temporary base must not lie inside the caller's real home folder (it is refused before
//! anything is created); the harness compares file identity, by `stat` on the base's ancestors
//! and on the real home (HOME and the account entry), so another letter case or a firmlink
//! spelling is refused too. It lists and opens nothing under the real home. If the temporary
//! root cannot be removed the harness names it and fails. No network, no real host: the
//! launcher's host is a fake executable the harness writes. PATH is never used to find the
//! binary under test: a `moai` wrapper on PATH follows `$HOME/.moai-cli/path`, which an empty
//! HOME does not have.
//!
//! The behavior contract is `tools/smoke/smoke.py`, ported byte-compatibly (trace format and
//! exit codes, D-5); the area and step structure is the Python harness's own (D-6).

use serde_json::Value;
#[cfg(unix)]
use std::ffi::{CStr, CString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The areas in the order `all` runs them (the Python harness's own order, D-6).
const AREAS: [&str; 4] = ["install", "update", "project", "launcher"];

/// The FAIL block keeps at most this many characters of one stream's tail.
const TAIL: usize = 4000;
/// One step's command is ended after this many seconds (`STEP_TIMEOUT` in the Python harness).
const STEP_TIMEOUT: u64 = 120;
/// The pty step's timeout (`PTY_TIMEOUT` there).
const PTY_TIMEOUT: u64 = 30;
/// `/usr/bin/git` under a fresh HOME runs a license check on every call otherwise.
const CLT: &str = "/Library/Developer/CommandLineTools";
/// The typed request `project-plan` reads on stdin (`PROJECT_REQUEST` in the Python harness).
const PROJECT_REQUEST: &str = r#"{"schema_version":2,"project_id":"smoke-demo","purpose":"smoke harness","tools":["Rust"],"development_methods":["TDD"],"hosts":["claude","codex"],"interview_revision":"smoke-1"}"#;
/// The fake launcher host the harness writes into fakebin (the Python harness's own text).
const FAKE_HOST: &str = "#!/bin/sh\necho \"FAKE-HOST argv: $*\"\necho \"FAKE-HOST home=$HOME\"\nif [ -t 0 ]; then echo \"FAKE-HOST tty=yes\"; else echo \"FAKE-HOST tty=no\"; fi\nexit 0\n";

/// Set by the SIGTERM handler; the run's loops read it between syscalls.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

fn interrupted_flag() -> bool {
    INTERRUPTED.load(Ordering::Relaxed)
}

/// The caller's real home folder (from HOME and the account entry), in the spellings it was
/// named by: every comparison of a home happens through file identity (`inside`), which
/// resolves the spelling by stat, so the harness keeps what it was given (the Python set
/// resolved first, which only reordered the refusal message's spelling).
///
/// `account` is injectable (D-4): the command passes the passwd entry, the tests pass a
/// stand-in. The `os.sep` root is never a home.
fn real_homes(env_home: Option<&str>, account: &dyn Fn() -> Option<String>) -> Vec<String> {
    let mut homes: Vec<String> = Vec::new();
    if let Some(home) = env_home.filter(|h| !h.is_empty()) {
        homes.push(home.to_string());
    }
    if let Some(entry) = account().filter(|e| !e.is_empty()) {
        homes.push(entry);
    }
    homes.dedup();
    homes.retain(|h| h != "/");
    homes
}

/// The home folder the account entry names, or None (`account_home` in the Python harness;
/// the Windows account lookup answers None).
#[cfg(unix)]
fn account_home() -> Option<String> {
    // SAFETY: `getpwuid` returns either null or a pointer into the process's passwd table;
    // the fields are read immediately and copied, with no intervening `getpwuid` call, in
    // this single-threaded section.
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if entry.is_null() {
            return None;
        }
        let dir = (*entry).pw_dir;
        if dir.is_null() {
            return None;
        }
        Some(CStr::from_ptr(dir).to_string_lossy().into_owned())
    }
}

/// The Windows account entry is the profile folder `USERPROFILE` names: it is what the
/// system's own home lookups answer, and it exists where HOME (a shell's variable) does not.
/// The temporary base is refused inside it, as it is inside HOME.
#[cfg(not(unix))]
fn account_home() -> Option<String> {
    std::env::var("USERPROFILE").ok()
}

/// True when `path` is `folder` or lies under it, by file identity: another letter case on a
/// case-insensitive volume or a firmlink spelling (`/System/Volumes/Data/Users/...`) names the
/// same folder and compares equal here, which a string comparison misses.
fn inside(path: &Path, folder: &Path) -> bool {
    let mut current = PathBuf::from(realpath(path));
    loop {
        if same_folder(&current, folder) {
            return true;
        }
        let parent = match current.parent() {
            Some(p) => p.to_path_buf(),
            None => return false,
        };
        if parent == current {
            return false;
        }
        current = parent;
    }
}

/// `os.path.samefile`: the same existing folder or file under two spellings — stat identity,
/// device and inode, links followed (the project's own helpers in src/card/follow.rs and
/// src/install.rs use the same shape; theirs pre-check ASCII case for rename detection, which
/// a firmlink spelling must not have here).
fn same_folder(one: &Path, other: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        match (std::fs::metadata(one), std::fs::metadata(other)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        match (std::fs::canonicalize(one), std::fs::canonicalize(other)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    }
}

/// The folder the temporary root goes in; refused when it is inside the real home (compared
/// by file identity, see `inside`).
fn temp_base(tmpdir: Option<&str>, homes: &[String]) -> Result<String, String> {
    let base = tmpdir
        .map(str::to_string)
        .or_else(|| std::env::var("TMPDIR").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(default_temp_base);
    if !Path::new(&base).is_dir() {
        return Err(format!("the temporary folder base {base} is not a folder"));
    }
    let resolved = realpath(&base);
    for home in homes {
        if inside(Path::new(&resolved), Path::new(home)) {
            return Err(format!(
                "the temporary folder base {base} lies inside the real home folder {home}; \
                 set TMPDIR to a folder outside it"
            ));
        }
    }
    Ok(base)
}

/// The base when TMPDIR names none: `/tmp` on Unix, the system's temporary folder elsewhere
/// (`/tmp` there names a folder of the current drive that does not exist, and the refusal
/// would blame the wrong thing; the system folder is inside the profile, so the refusal that
/// follows names the real reason and the way out, TMPDIR).
fn default_temp_base() -> String {
    if cfg!(unix) {
        "/tmp".to_string()
    } else {
        std::env::temp_dir().display().to_string()
    }
}

/// `os.path.realpath`: resolve what exists, keep a missing tail spelled as given.
pub(crate) fn realpath(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    match std::fs::canonicalize(path) {
        Ok(resolved) => resolved.display().to_string(),
        Err(_) => path.display().to_string(),
    }
}

/// Every entry under `folder` (files, folders and links; links are not followed), as
/// relative names; a top-level entry called `skip` is left out (`entries` in the Python
/// harness, whose list the untouched-HOME checks read).
fn entries(folder: &Path, skip: &str) -> io::Result<Vec<String>> {
    let mut found = Vec::new();
    visit_entries(folder, "", skip, &mut found)?;
    Ok(found)
}

fn visit_entries(
    current: &Path,
    relative: &str,
    skip: &str,
    found: &mut Vec<String>,
) -> io::Result<()> {
    let mut listing: Vec<(String, std::fs::DirEntry)> = std::fs::read_dir(current)?
        .map(|entry| entry.map(|e| (e.file_name().to_string_lossy().into_owned(), e)))
        .collect::<io::Result<_>>()?;
    listing.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, entry) in listing {
        if relative.is_empty() && name == skip {
            continue;
        }
        let child = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        found.push(child.clone());
        let path = entry.path();
        if std::fs::symlink_metadata(&path)?.is_dir() {
            visit_entries(&path, &child, skip, found)?;
        }
    }
    Ok(())
}

/// Give every folder under `path` back its owner permissions (a step may have left a
/// mode-000 folder), so the removal can list it. Links are not followed. Every error stops
/// that node's walk, the way the Python function returns inside its `except OSError`.
#[cfg(unix)]
fn make_removable(path: &Path) {
    if let Ok(children) = make_removable_node(path) {
        for child in children {
            make_removable(&child);
        }
    }
}

#[cfg(unix)]
fn make_removable_node(path: &Path) -> io::Result<Vec<PathBuf>> {
    use std::os::unix::fs::PermissionsExt;
    if std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Ok(Vec::new());
    }
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))?;
    let mut children = Vec::new();
    for entry in std::fs::read_dir(path)? {
        let path = entry?.path();
        if std::fs::symlink_metadata(&path)?.is_dir() {
            children.push(path);
        }
    }
    Ok(children)
}

/// Windows has no mode-000 folders to recover; the removal runs as it is (REQ-13's unreadable
/// folder is a Unix shape).
#[cfg(not(unix))]
fn make_removable(_path: &Path) {}

/// What a removal function reports: the path it failed on, with the error (`shutil.rmtree`'s
/// OSError carries the same pair). Injectable (D-4): the command passes the real tree
/// removal, the tests pass a failing stand-in.
type RemovalError = (PathBuf, io::Error);

/// `shutil.rmtree`: remove the tree, links and files unlinked, folders deepest first.
fn remove_tree(root: &Path) -> Result<(), RemovalError> {
    let meta = match std::fs::symlink_metadata(root) {
        Ok(meta) => meta,
        Err(e) => return Err((root.to_path_buf(), e)),
    };
    if !meta.is_dir() {
        return std::fs::remove_file(root).map_err(|e| (root.to_path_buf(), e));
    }
    match std::fs::read_dir(root) {
        Ok(listing) => {
            for entry in listing {
                let child = entry.map_err(|e| (root.to_path_buf(), e))?.path();
                remove_tree(&child)?;
            }
        }
        Err(e) => return Err((root.to_path_buf(), e)),
    }
    std::fs::remove_dir(root).map_err(|e| (root.to_path_buf(), e))
}

/// Remove the temporary root; returns "" when it is gone, else why it is still there
/// (`remove_root` in the Python harness). `remover` is injectable (D-4).
fn remove_root(root: &Path, remover: &dyn Fn(&Path) -> Result<(), RemovalError>) -> String {
    make_removable(root);
    let reason = match remover(root) {
        Ok(()) => String::new(),
        Err((path, e)) => format!("{}: {}", path.display(), strerror(&e)),
    };
    if root.symlink_metadata().is_ok() {
        if reason.is_empty() {
            "it is still there after the removal".to_string()
        } else {
            reason
        }
    } else {
        String::new()
    }
}

/// The strerror of an OS error, without the ` (os error N)` Rust appends, so a removal
/// failure reads like the Python harness's `{e.strerror}`.
fn strerror(e: &io::Error) -> String {
    let text = e.to_string();
    if let Some(idx) = text.rfind(" (os error ") {
        if text.ends_with(')') {
            return text[..idx].to_string();
        }
    }
    text
}

/// `clip`: keep at most the last `TAIL` characters, marking the cut (`clip` there).
fn clip(text: &str) -> String {
    let count = text.chars().count();
    if count <= TAIL {
        return text.to_string();
    }
    let tail: String = text.chars().skip(count - TAIL).collect();
    format!("[...]{tail}")
}

/// The Python list repr of the first five entries, which the untouched-HOME reasons print.
fn pylist(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().take(5).map(|s| format!("'{s}'")).collect();
    format!("[{}]", quoted.join(", "))
}

/// One line of the trace on stdout, flushed: the caller's parser reads it line by line.
fn out_line(text: &str) {
    use std::io::Write;
    let mut stdout = io::stdout();
    let _ = writeln!(stdout, "{text}");
    let _ = stdout.flush();
}

/// A step's failure: the reason shown on its FAIL line, or the run was stopped by a signal
/// (`StepFailed` there; a KeyboardInterrupt is the second kind).
enum StepError {
    Failed(String),
    Interrupted,
}

/// A step function: the checks of one step, against the run's world.
type StepFn = fn(&mut Run) -> Result<(), StepError>;

/// What one command's capture holds, after `exec`.
struct ExecOut {
    code: i32,
    stdout: String,
    stderr: String,
}

/// The last command a step ran, for its FAIL block (`self.last` in the Python harness).
struct LastRun {
    command: Vec<String>,
    exit: Option<i32>,
    stdout: String,
    stderr: String,
}

/// The PATH of every step. On Unix: the fakebin folder plus `/usr/bin` and `/bin`, with `git`
/// linked into fakebin. Windows has neither those folders nor a link to make without a
/// privilege, so the folder of the caller's `git.exe` (when `git` is an absolute path) stands in
/// for the system folders there.
fn step_path(fakebin: &Path, git: &str, windows: bool) -> String {
    let mut folders: Vec<PathBuf> = vec![fakebin.to_path_buf()];
    if windows {
        let git = Path::new(git);
        if git.is_absolute() {
            if let Some(folder) = git.parent() {
                folders.push(folder.to_path_buf());
            }
        }
    } else {
        folders.push(PathBuf::from("/usr/bin"));
        folders.push(PathBuf::from("/bin"));
    }
    std::env::join_paths(folders)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// The environment of every step (REQ-5), built from nothing but the temporary folders and the
/// fixed locale, terminal and git settings. On Windows the system's own home and temp lookups
/// read `USERPROFILE`, `TEMP` and `TMP`, not HOME and TMPDIR, so those three name the temporary
/// folders too (otherwise a step's home and temp files land in the real profile), and
/// `SystemRoot` is passed on because a Windows program cannot start without it; nothing else of
/// the caller's environment reaches a step. `windows` and `system_root` are arguments so the
/// Windows shape is testable on any host.
fn isolated_env(
    home: &Path,
    tmp: &Path,
    fakebin: &Path,
    git: &str,
    windows: bool,
    system_root: Option<String>,
) -> Vec<(String, String)> {
    let mut env = vec![
        ("HOME".to_string(), home.display().to_string()),
        ("PATH".to_string(), step_path(fakebin, git, windows)),
        ("TMPDIR".to_string(), tmp.display().to_string()),
        ("LANG".to_string(), "C".to_string()),
        ("LC_ALL".to_string(), "C".to_string()),
        ("TERM".to_string(), "xterm".to_string()),
        ("GIT_CONFIG_GLOBAL".to_string(), "/dev/null".to_string()),
        ("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string()),
    ];
    if Path::new(CLT).is_dir() {
        env.push(("DEVELOPER_DIR".to_string(), CLT.to_string()));
    }
    if windows {
        env.push(("USERPROFILE".to_string(), home.display().to_string()));
        env.push(("TEMP".to_string(), tmp.display().to_string()));
        env.push(("TMP".to_string(), tmp.display().to_string()));
        if let Some(root) = system_root.filter(|root| !root.is_empty()) {
            env.push(("SystemRoot".to_string(), root));
        }
    }
    env
}

/// One area's run inside `base`: a temporary HOME, a git project and a prefix (`Smoke`
/// there).
struct Run {
    bin: PathBuf,
    repo: PathBuf,
    home: PathBuf,
    proj: PathBuf,
    prefix: PathBuf,
    fakebin: PathBuf,
    tmp: PathBuf,
    git: String,
    last: Option<LastRun>,
    staged: Option<PathBuf>,
    digest: Option<String>,
    plan_text: Option<String>,
}

impl Run {
    fn new(binary: &Path, repo: &Path, base: &Path) -> Self {
        Self {
            bin: binary.to_path_buf(),
            repo: repo.to_path_buf(),
            home: base.join("home"),
            proj: base.join("proj"),
            prefix: base.join("prefix"),
            fakebin: base.join("fakebin"),
            tmp: base.join("tmp"),
            git: which_git(),
            last: None,
            staged: None,
            digest: None,
            plan_text: None,
        }
    }

    /// The environment of every step (REQ-5): built from nothing but the temporary folders
    /// and the fixed locale, terminal and git settings. The caller's environment is replaced
    /// wholesale (`env_clear` before `envs`, as the Python `env()` dict replaces the caller's).
    fn env(&self) -> Vec<(String, String)> {
        isolated_env(
            &self.home,
            &self.tmp,
            &self.fakebin,
            &self.git,
            cfg!(windows),
            std::env::var("SystemRoot").ok(),
        )
    }

    /// The empty temporary world: home, proj, fakebin and tmp, with `git` linked into fakebin
    /// when the caller's git is an absolute path, and the project git-inited (`prepare`).
    fn prepare(&mut self) -> Result<(), StepError> {
        for folder in [&self.home, &self.proj, &self.fakebin, &self.tmp] {
            std::fs::create_dir(folder).map_err(|e| StepError::Failed(e.to_string()))?;
        }
        if Path::new(&self.git).is_absolute() {
            let link = self.fakebin.join("git");
            if !link.exists() {
                let target = realpath(&self.git);
                // This std's symlink lives in the platform module and Windows has none; there
                // the isolated PATH holds no git either, so the init below fails as `could
                // not run it` — the same prepare failure the Python OSError path gives.
                #[cfg(unix)]
                std::os::unix::fs::symlink(target, &link)
                    .map_err(|e| StepError::Failed(e.to_string()))?;
                #[cfg(not(unix))]
                let _ = target;
            }
        }
        let done = self.exec(
            vec![
                self.git.clone(),
                "-c".to_string(),
                "gc.auto=0".to_string(),
                "init".to_string(),
                "-q".to_string(),
            ],
            b"",
        )?;
        if done.code != 0 {
            return Err(StepError::Failed(format!(
                "git init failed: {}",
                done.stderr.trim()
            )));
        }
        Ok(())
    }

    /// Run one command with the isolated environment; remember it for the FAIL block (`exec`).
    fn exec(&mut self, argv: Vec<String>, stdin: &[u8]) -> Result<ExecOut, StepError> {
        self.last = Some(LastRun {
            command: argv.clone(),
            exit: None,
            stdout: String::new(),
            stderr: String::new(),
        });
        let mut cmd = Command::new(&argv[0]);
        cmd.args(&argv[1..])
            .current_dir(&self.proj)
            .env_clear()
            .envs(self.env())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => return Err(StepError::Failed(format!("could not run it: {e}"))),
        };
        // The three pipes are drained on their own threads, so a child that fills one while
        // the others are still open cannot deadlock the capture (`communicate` there).
        let mut child_stdin = child.stdin.take();
        let stdin_data = stdin.to_vec();
        let writer = std::thread::spawn(move || {
            use std::io::Write;
            if let Some(mut pipe) = child_stdin.take() {
                let _ = pipe.write_all(&stdin_data);
            }
        });
        let mut stdout_pipe = child.stdout.take();
        let mut stderr_pipe = child.stderr.take();
        let out_reader = std::thread::spawn(move || read_to_end(&mut stdout_pipe));
        let err_reader = std::thread::spawn(move || read_to_end(&mut stderr_pipe));
        let deadline = Instant::now() + Duration::from_secs(STEP_TIMEOUT);
        let mut code = None;
        let mut timed_out = false;
        let mut stopped_by_signal = false;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    code = Some(exit_code_of(&status));
                    break;
                }
                Ok(None) => {}
                Err(e) => {
                    let _ = child.kill();
                    return Err(StepError::Failed(format!("could not run it: {e}")));
                }
            }
            if Instant::now() >= deadline {
                timed_out = true;
                let _ = child.kill();
                break;
            }
            if interrupted_flag() {
                stopped_by_signal = true;
                let _ = child.kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let out_bytes = out_reader.join().unwrap_or_default();
        let err_bytes = err_reader.join().unwrap_or_default();
        let _ = writer.join();
        if let Ok(status) = child.wait() {
            if code.is_none() {
                code = Some(exit_code_of(&status));
            }
        }
        if timed_out {
            if let Some(last) = self.last.as_mut() {
                last.stdout = String::from_utf8_lossy(&out_bytes).into_owned();
                last.stderr = String::from_utf8_lossy(&err_bytes).into_owned();
            }
            return Err(StepError::Failed(format!(
                "timed out after {STEP_TIMEOUT}s"
            )));
        }
        if stopped_by_signal {
            return Err(StepError::Interrupted);
        }
        let out = ExecOut {
            code: code.unwrap_or(127),
            stdout: String::from_utf8_lossy(&out_bytes).into_owned(),
            stderr: String::from_utf8_lossy(&err_bytes).into_owned(),
        };
        if let Some(last) = self.last.as_mut() {
            last.exit = Some(out.code);
            last.stdout = out.stdout.clone();
            last.stderr = out.stderr.clone();
        }
        Ok(out)
    }

    /// The `result` of a successful JSON envelope (`{"ok": true, "result": {...}}`), with the
    /// Python checks in order (`envelope`).
    fn envelope(&self, done: &ExecOut) -> Result<serde_json::Map<String, Value>, StepError> {
        if done.code != 0 {
            return Err(StepError::Failed(format!("exit code {}", done.code)));
        }
        let doc: Value = serde_json::from_str(&done.stdout)
            .map_err(|_| StepError::Failed("the output is not JSON".to_string()))?;
        let object = doc
            .as_object()
            .filter(|object| object.get("ok") == Some(&Value::Bool(true)));
        let object = object
            .ok_or_else(|| StepError::Failed("the envelope does not say ok: true".to_string()))?;
        let result = object.get("result").and_then(|v| v.as_object());
        result
            .cloned()
            .ok_or_else(|| StepError::Failed("the envelope has no result object".to_string()))
    }

    /// Run a command with a terminal as its stdin/stdout; returns (exit code, output)
    /// (`pty_run`). Unix only: `openpty` + fork/exec, with a read loop and the 30s timeout.
    #[cfg(unix)]
    fn pty_run(&mut self, argv: &[String], timeout_secs: u64) -> Result<(i32, String), StepError> {
        self.last = Some(LastRun {
            command: argv.to_vec(),
            exit: None,
            stdout: String::new(),
            stderr: String::new(),
        });
        let mut master: libc::c_int = 0;
        let mut slave: libc::c_int = 0;
        // SAFETY: `openpty` writes only the two descriptor slots named here; both config
        // pointers are null, so it uses the defaults.
        if unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0
        {
            return Err(StepError::Failed(format!(
                "unexpected io::Error: {}",
                io::Error::last_os_error()
            )));
        }
        // SAFETY: fork runs with no other Rust thread alive (the exec reader threads are
        // joined before any pty_run call); the child below reaches execve or `_exit` only.
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            // SAFETY: both ends belong to this call.
            unsafe {
                libc::close(master);
                libc::close(slave);
            }
            return Err(StepError::Failed(format!(
                "unexpected io::Error: {}",
                io::Error::last_os_error()
            )));
        }
        if pid == 0 {
            child_exec(&self.proj, argv, &self.env(), master, slave);
        }
        // SAFETY: the parent drops its copy of the slave end, so the read loop sees the
        // child's EOF.
        unsafe { libc::close(slave) };
        let mut out: Vec<u8> = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        let mut timed_out = false;
        loop {
            if interrupted_flag() {
                // The interrupted-run cleanup: kill, reap, close, unwind (the Python
                // handler's `BaseException` path).
                // SAFETY: the child and both descriptors belong to this call.
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                    let mut status: libc::c_int = 0;
                    let _ = libc::waitpid(pid, &mut status, 0);
                    libc::close(master);
                }
                return Err(StepError::Interrupted);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                timed_out = true;
                break;
            }
            let mut poll = libc::pollfd {
                fd: master,
                events: libc::POLLIN,
                revents: 0,
            };
            let wait_ms = left.as_millis().min(500) as libc::c_int;
            // SAFETY: poll writes only into the single pollfd on this stack.
            let ready = unsafe { libc::poll(&mut poll, 1, wait_ms) };
            if ready < 0 {
                if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                break;
            }
            if ready == 0 {
                continue;
            }
            let mut buf = [0u8; 4096];
            // SAFETY: read writes into the stack buffer; the master end is owned here and the
            // slave was closed, so the read returns at EOF or with the child's EIO.
            let n = unsafe { libc::read(master, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
        }
        if timed_out {
            // SAFETY: SIGKILL to the child this call forked.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        let mut status: libc::c_int = 0;
        loop {
            // SAFETY: waitpid blocks on the child this call forked and writes one status int.
            let reaped = unsafe { libc::waitpid(pid, &mut status, 0) };
            if reaped == pid {
                break;
            }
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                if interrupted_flag() {
                    // SAFETY: SIGKILL to the child this call forked, so the next wait reaps.
                    unsafe { libc::kill(pid, libc::SIGKILL) };
                }
                continue;
            }
            break;
        }
        // SAFETY: the master end belongs to this call.
        unsafe { libc::close(master) };
        let text = String::from_utf8_lossy(&out).replace("\r\n", "\n");
        let code = waitstatus_exit_code(status);
        if let Some(last) = self.last.as_mut() {
            last.exit = Some(code);
            last.stdout = text.clone();
        }
        if timed_out {
            return Err(StepError::Failed(format!(
                "timed out after {timeout_secs}s"
            )));
        }
        Ok((code, text))
    }

    /// The pty step never runs on a platform without a pty: the launcher area is refused
    /// before its steps (REQ-16); this arm only keeps the step table compiling there.
    #[cfg(not(unix))]
    fn pty_run(
        &mut self,
        _argv: &[String],
        _timeout_secs: u64,
    ) -> Result<(i32, String), StepError> {
        Err(StepError::Failed("this platform has no pty".to_string()))
    }

    /// Everything under the temporary HOME: files, folders and links (`home_entries`).
    fn home_entries(&self) -> io::Result<Vec<String>> {
        entries(&self.home, "")
    }

    /// Everything the steps wrote into the temporary project, its own `.git` aside
    /// (`project_entries`).
    fn project_entries(&self) -> io::Result<Vec<String>> {
        entries(&self.proj, ".git")
    }

    /// One step, traced (`step`): `[ok]` and on, or the FAIL line and block. Returns whether
    /// the run continues; a signal stops it without a FAIL line.
    fn step(&mut self, name: &str, function: StepFn) -> Flow {
        self.last = None;
        let started = Instant::now();
        match function(self) {
            Ok(()) => {
                out_line(&format!(
                    "[ok]   {name} ({:.2}s)",
                    started.elapsed().as_secs_f64()
                ));
                Flow::Continue
            }
            Err(StepError::Interrupted) => Flow::Interrupted,
            Err(StepError::Failed(reason)) => {
                let took = started.elapsed().as_secs_f64();
                out_line(&format!("[FAIL] {name} ({took:.2}s): {reason}"));
                if let Some(last) = &self.last {
                    out_line(&format!("  command: {}", last.command.join(" ")));
                    out_line(&format!(
                        "  exit: {}",
                        last.exit
                            .map(|code| code.to_string())
                            .unwrap_or_else(|| "None".to_string())
                    ));
                    out_line(&format!("  stdout: {}", clip(&last.stdout).trim_end()));
                    out_line(&format!("  stderr: {}", clip(&last.stderr).trim_end()));
                }
                Flow::Failed
            }
        }
    }
}

/// The step's verdict for the area loop.
enum Flow {
    Continue,
    Failed,
    Interrupted,
}

/// The child side of `pty_run`: make the pty the controlling terminal, put it on the three
/// standard streams, move to the project folder and replace the image with the command. Never
/// returns: on any failure the child exits 127, the way `pty.fork`'s child does.
#[cfg(unix)]
fn child_exec(
    proj: &Path,
    argv: &[String],
    env: &[(String, String)],
    master: libc::c_int,
    slave: libc::c_int,
) -> ! {
    // SAFETY: every call runs in the forked child, which holds no other Rust thread and never
    // unwinds: the libc calls are the ones CPython's `pty.fork` child makes (setsid, the
    // controlling-terminal ioctl, three dup2 calls, the parent-end closes), `execve` replaces
    // the image, and every failure path ends in `_exit`, which cannot return.
    unsafe {
        libc::setsid();
        // Claim the slave as the controlling terminal. libc 0.2.189 exports TIOCSCTTY for
        // Apple too, so both platforms take the request from the bindings. The result is
        // checked: a failed claim leaves the child without a controlling terminal, which is
        // a broken pty — exit 127, the way `pty.fork`'s child ends on any failure.
        let claimed = libc::ioctl(
            slave,
            libc::TIOCSCTTY as libc::c_ulong,
            std::ptr::null_mut::<libc::c_void>(),
        );
        if claimed < 0 {
            libc::_exit(127);
        }
        libc::dup2(slave, libc::STDIN_FILENO);
        libc::dup2(slave, libc::STDOUT_FILENO);
        libc::dup2(slave, libc::STDERR_FILENO);
        if slave > 2 {
            libc::close(slave);
        }
        if master > 2 {
            libc::close(master);
        }
        let proj_c = CString::new(proj.as_os_str().as_encoded_bytes())
            .unwrap_or_else(|_| CString::default());
        if libc::chdir(proj_c.as_ptr()) != 0 {
            libc::_exit(127);
        }
        let argv_c: Vec<CString> = argv
            .iter()
            .filter_map(|a| CString::new(a.as_bytes()).ok())
            .collect();
        let env_c: Vec<CString> = env
            .iter()
            .filter_map(|(k, v)| CString::new(format!("{k}={v}")).ok())
            .collect();
        if argv_c.len() == argv.len() && env_c.len() == env.len() {
            let mut argv_p: Vec<*const libc::c_char> = argv_c.iter().map(|c| c.as_ptr()).collect();
            let mut env_p: Vec<*const libc::c_char> = env_c.iter().map(|c| c.as_ptr()).collect();
            argv_p.push(std::ptr::null());
            env_p.push(std::ptr::null());
            libc::execve(argv_c[0].as_ptr(), argv_p.as_ptr(), env_p.as_ptr());
        }
        libc::_exit(127);
    }
}

#[cfg(unix)]
fn waitstatus_exit_code(status: libc::c_int) -> i32 {
    if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else if libc::WIFSIGNALED(status) {
        -libc::WTERMSIG(status)
    } else {
        127
    }
}

/// The child's exit code the way the Python harness prints it: the code, or the negative
/// signal number that ended it.
#[cfg(unix)]
fn exit_code_of(status: &std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    if let Some(code) = status.code() {
        code
    } else if let Some(signal) = status.signal() {
        -signal
    } else {
        127
    }
}

#[cfg(not(unix))]
fn exit_code_of(status: &std::process::ExitStatus) -> i32 {
    status.code().unwrap_or(1)
}

/// Drain one pipe to EOF.
fn read_to_end<R: io::Read>(pipe: &mut Option<R>) -> Vec<u8> {
    let mut bytes = Vec::new();
    if let Some(pipe) = pipe.as_mut() {
        let _ = pipe.read_to_end(&mut bytes);
    }
    bytes
}

/// `shutil.which("git")`: the caller's PATH, an executable `git` (`git.exe` on Windows) in the
/// first folder that holds one, else the bare name.
fn which_git() -> String {
    if let Some(path) = std::env::var_os("PATH") {
        let name = format!("git{}", std::env::consts::EXE_SUFFIX);
        for folder in std::env::split_paths(&path) {
            let candidate = folder.join(&name);
            if is_executable(&candidate) {
                return candidate.display().to_string();
            }
        }
    }
    "git".to_string()
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| !meta.permissions().readonly())
        .unwrap_or(false)
}

/// The checkout the harness was built from, when the binary sits at
/// `<checkout>/target/debug/moai`: the file-anchored default the Python harness gets from its
/// own location. A caller that moved the binary names the checkout with `--repo`.
fn default_repo() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        let mut ancestor = exe.parent();
        for _ in 0..2 {
            ancestor = ancestor.and_then(Path::parent);
        }
        if let Some(checkout) = ancestor {
            if !checkout.as_os_str().is_empty() {
                return checkout.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// The binary as it exists on this platform: a file spelled as given wins, else the name with
/// the platform's executable suffix added (`moai` → `moai.exe` on Windows, where run.sh and the
/// default path name no extension). With no suffix, or when neither spelling is a file, the
/// name stays as given, so the refusal names what the caller asked for.
fn with_exe_suffix(path: PathBuf, suffix: &str) -> PathBuf {
    if suffix.is_empty() || path.is_file() {
        return path;
    }
    let mut spelled = path.clone().into_os_string();
    spelled.push(suffix);
    let suffixed = PathBuf::from(spelled);
    if suffixed.is_file() {
        suffixed
    } else {
        path
    }
}

/// The binary under test (`resolve_binary`): `--bin`, else `MOAI_SMOKE_BIN` (what run.sh
/// sets), else the build folder of `repo`, each with the platform's executable suffix when
/// the name has none (`with_exe_suffix`). Usage errors are refused before anything is
/// created.
fn resolve_binary(arg: Option<&Path>, repo: &Path) -> Result<PathBuf, String> {
    let arg = arg.filter(|p| !p.as_os_str().is_empty());
    let binary = match arg {
        Some(path) => path.to_path_buf(),
        None => match std::env::var_os("MOAI_SMOKE_BIN").filter(|v| !v.is_empty()) {
            Some(value) => PathBuf::from(value),
            None => {
                // smoke.py's own default still named the earlier binary `moai-cli`; run.sh
                // overrides it with `moai` (its comment), and the one binary of this crate is
                // `moai` (SPEC-20261129-retire-moai-cli-name REQ-4).
                let target = std::env::var_os("CARGO_TARGET_DIR")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| repo.join("target"));
                target.join("debug").join("moai")
            }
        },
    };
    let binary = with_exe_suffix(binary, std::env::consts::EXE_SUFFIX);
    if !binary.is_file() {
        return Err(format!(
            "binary not found: {} (build it, or pass --bin)",
            binary.display()
        ));
    }
    if !is_executable(&binary) {
        return Err(format!("binary is not executable: {}", binary.display()));
    }
    Ok(PathBuf::from(realpath(&binary)))
}

/// The step list of one area, in the Python harness's own order (D-6, REQ-9..REQ-12).
fn plan(area: &str) -> Vec<(&'static str, StepFn)> {
    match area {
        "install" => vec![
            ("stage-package", stage_package),
            ("version", version),
            ("install-inspect", install_inspect),
            ("home-untouched", home_untouched),
        ],
        "update" => vec![
            ("stage-package", stage_package),
            ("preview", update_preview),
            ("confirm", update_confirm),
            ("rerun", update_rerun),
        ],
        "project" => vec![
            ("detect", project_detect),
            ("plan", project_plan),
            ("apply", project_apply),
        ],
        "launcher" => vec![
            ("dry-run", launcher_dry_run),
            ("host-in-pty", launcher_host_in_pty),
        ],
        _ => vec![],
    }
}

/// Runs one area in `base`; the steps, the failed step and whether a signal stopped the run
/// (`run_area`).
struct AreaResult {
    steps: usize,
    failed: Option<String>,
    interrupted: bool,
}

fn run_area(area: &str, binary: &Path, repo: &Path, base: &Path, name_in_all: bool) -> AreaResult {
    if name_in_all {
        out_line(&format!("== area {area} =="));
    }
    let mut run = Run::new(binary, repo, base);
    if let Err(step_error) = run.prepare() {
        return match step_error {
            StepError::Interrupted => AreaResult {
                steps: 0,
                failed: None,
                interrupted: true,
            },
            StepError::Failed(reason) => {
                out_line(&format!("[FAIL] prepare (0.00s): {reason}"));
                AreaResult {
                    steps: 1,
                    failed: Some("prepare".to_string()),
                    interrupted: false,
                }
            }
        };
    }
    let mut steps = 0;
    let mut failed = None;
    for (name, function) in plan(area) {
        if interrupted_flag() {
            return AreaResult {
                steps,
                failed: None,
                interrupted: true,
            };
        }
        steps += 1;
        match run.step(name, function) {
            Flow::Continue => {}
            Flow::Failed => {
                failed = Some(name.to_string());
                break;
            }
            Flow::Interrupted => {
                return AreaResult {
                    steps,
                    failed: None,
                    interrupted: true,
                };
            }
        }
    }
    AreaResult {
        steps,
        failed,
        interrupted: false,
    }
}

/// The installed shape `update` looks for: `<prefix>/bin/moai-cli` (`moai-cli.exe` on Windows,
/// where a program with no extension cannot be started) beside `<prefix>/skills/moai` and
/// `<prefix>/agents` (src/update.rs `installed_root`).
fn stage_package(run: &mut Run) -> Result<(), StepError> {
    for source in [
        run.repo.join("skills").join("moai"),
        run.repo.join("agents"),
    ] {
        if !source.is_dir() {
            return Err(StepError::Failed(format!(
                "{} is not a folder; use --repo to name the checkout",
                source.display()
            )));
        }
    }
    let bin_dir = run.prefix.join("bin");
    std::fs::create_dir_all(&bin_dir).map_err(|e| unexpected(&e))?;
    let staged = bin_dir.join(format!("moai-cli{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(&run.bin, &staged).map_err(|e| unexpected(&e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| unexpected(&e))?;
    }
    copy_tree(
        &run.repo.join("skills").join("moai"),
        &run.prefix.join("skills").join("moai"),
    )
    .map_err(|e| unexpected(&e))?;
    copy_tree(&run.repo.join("agents"), &run.prefix.join("agents")).map_err(|e| unexpected(&e))?;
    run.staged = Some(staged);
    Ok(())
}

/// `shutil.copytree` with its default `symlinks=False`: folders walked, file contents copied
/// with their permission bits.
fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if std::fs::symlink_metadata(&from)?.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn unexpected(e: &io::Error) -> StepError {
    StepError::Failed(format!("unexpected io::Error: {e}"))
}

/// The first output line is the Rust build signature (REQ-9; the earlier `moai-cli` name is
/// accepted too).
fn version(run: &mut Run) -> Result<(), StepError> {
    let staged = run
        .staged
        .clone()
        .ok_or_else(|| StepError::Failed("the package was not staged".to_string()))?;
    let done = run.exec(
        vec![staged.display().to_string(), "--version".to_string()],
        b"",
    )?;
    if done.code != 0 {
        return Err(StepError::Failed(format!("exit code {}", done.code)));
    }
    let first = done.stdout.lines().next().unwrap_or("");
    if !is_rust_signature(first) {
        return Err(StepError::Failed(
            "the first line is not the Rust signature `moai <version> (rust)` (or the earlier `moai-cli <version> (rust)`)"
                .to_string(),
        ));
    }
    Ok(())
}

/// `^(moai|moai-cli) \S+ \(rust\)$` on one line, without the regex crate.
fn is_rust_signature(line: &str) -> bool {
    let body = match line.strip_prefix("moai-cli ") {
        Some(body) => body,
        None => match line.strip_prefix("moai ") {
            Some(body) => body,
            None => return false,
        },
    };
    let mut parts = body.split(' ');
    matches!(
        (parts.next(), parts.next(), parts.next()),
        (Some(version), Some("(rust)"), None) if !version.is_empty()
    )
}

/// The envelope's `home_state_root` resolves inside the temporary HOME (REQ-9).
fn install_inspect(run: &mut Run) -> Result<(), StepError> {
    let staged = run
        .staged
        .clone()
        .ok_or_else(|| StepError::Failed("the package was not staged".to_string()))?;
    let done = run.exec(
        vec![staged.display().to_string(), "install-inspect".to_string()],
        b"",
    )?;
    let result = run.envelope(&done)?;
    let state = result
        .get("home_state_root")
        .and_then(Value::as_str)
        .ok_or_else(|| StepError::Failed("the result has no home_state_root".to_string()))?;
    if !inside(
        &PathBuf::from(realpath(state)),
        &PathBuf::from(realpath(&run.home)),
    ) {
        return Err(StepError::Failed(format!(
            "home_state_root {state} is not inside the temporary HOME"
        )));
    }
    Ok(())
}

/// The temporary HOME holds no entry (REQ-9).
fn home_untouched(run: &mut Run) -> Result<(), StepError> {
    let found = run.home_entries().map_err(|e| unexpected(&e))?;
    if !found.is_empty() {
        return Err(StepError::Failed(format!(
            "the temporary HOME holds {} entries: {}",
            found.len(),
            pylist(&found)
        )));
    }
    Ok(())
}

/// `applied=false`, `nothing_to_apply=false`, a `sha256:` plan digest, the HOME still empty
/// (REQ-10).
fn update_preview(run: &mut Run) -> Result<(), StepError> {
    let staged = run
        .staged
        .clone()
        .ok_or_else(|| StepError::Failed("the package was not staged".to_string()))?;
    let done = run.exec(
        vec![staged.display().to_string(), "update".to_string()],
        b"",
    )?;
    let result = run.envelope(&done)?;
    let applied_false = result.get("applied") == Some(&Value::Bool(false));
    let nothing_false = result.get("nothing_to_apply") == Some(&Value::Bool(false));
    if !applied_false || !nothing_false {
        return Err(StepError::Failed(
            "the preview does not say applied=false, nothing_to_apply=false".to_string(),
        ));
    }
    let digest = plan_digest(&result)?;
    let found = run.home_entries().map_err(|e| unexpected(&e))?;
    if !found.is_empty() {
        return Err(StepError::Failed(format!(
            "the preview wrote {} entries: {}",
            found.len(),
            pylist(&found)
        )));
    }
    run.digest = Some(digest);
    Ok(())
}

/// The plan digest a preview or plan result carries: a string that starts `sha256:`.
fn plan_digest(result: &serde_json::Map<String, Value>) -> Result<String, StepError> {
    match result.get("plan_digest").and_then(Value::as_str) {
        Some(digest) if digest.starts_with("sha256:") => Ok(digest.to_string()),
        _ => Err(StepError::Failed(
            "the preview has no plan_digest".to_string(),
        )),
    }
}

/// `applied=true`, the skill copy under the HOME exists and is not empty (REQ-10).
fn update_confirm(run: &mut Run) -> Result<(), StepError> {
    let staged = run
        .staged
        .clone()
        .ok_or_else(|| StepError::Failed("the package was not staged".to_string()))?;
    let digest = run
        .digest
        .clone()
        .ok_or_else(|| StepError::Failed("the preview has no plan_digest".to_string()))?;
    let done = run.exec(
        vec![
            staged.display().to_string(),
            "update".to_string(),
            "--confirm".to_string(),
            digest,
        ],
        b"",
    )?;
    let result = run.envelope(&done)?;
    if result.get("applied") != Some(&Value::Bool(true)) {
        return Err(StepError::Failed(
            "the confirm does not say applied=true".to_string(),
        ));
    }
    let skill = run.home.join(".claude").join("skills").join("moai");
    let holds = std::fs::read_dir(&skill)
        .map(|mut listing| listing.next().is_some())
        .unwrap_or(false);
    if !skill.is_dir() || !holds {
        return Err(StepError::Failed(
            "the skill copy under the temporary HOME is missing or empty".to_string(),
        ));
    }
    Ok(())
}

/// The second preview still has nothing to apply (REQ-10).
fn update_rerun(run: &mut Run) -> Result<(), StepError> {
    let staged = run
        .staged
        .clone()
        .ok_or_else(|| StepError::Failed("the package was not staged".to_string()))?;
    let done = run.exec(
        vec![staged.display().to_string(), "update".to_string()],
        b"",
    )?;
    let result = run.envelope(&done)?;
    if result.get("nothing_to_apply") != Some(&Value::Bool(true)) {
        return Err(StepError::Failed(
            "the second preview still has something to apply".to_string(),
        ));
    }
    Ok(())
}

fn project_detect(run: &mut Run) -> Result<(), StepError> {
    let done = run.exec(
        vec![
            run.bin.display().to_string(),
            "project-detect".to_string(),
            run.proj.display().to_string(),
        ],
        b"",
    )?;
    run.envelope(&done)?;
    Ok(())
}

/// A `sha256:` plan digest, the project holds no entry (REQ-11); the plan travels on to
/// `apply` on stdin.
fn project_plan(run: &mut Run) -> Result<(), StepError> {
    let done = run.exec(
        vec![
            run.bin.display().to_string(),
            "project-plan".to_string(),
            run.proj.display().to_string(),
        ],
        PROJECT_REQUEST.as_bytes(),
    )?;
    let result = run.envelope(&done)?;
    let digest = match result.get("plan_digest").and_then(Value::as_str) {
        Some(digest) if digest.starts_with("sha256:") => digest.to_string(),
        _ => {
            return Err(StepError::Failed("the plan has no plan_digest".to_string()));
        }
    };
    let found = run.project_entries().map_err(|e| unexpected(&e))?;
    if !found.is_empty() {
        return Err(StepError::Failed(format!(
            "the plan wrote {} entries: {}",
            found.len(),
            pylist(&found)
        )));
    }
    run.digest = Some(digest);
    run.plan_text = Some(serde_json::to_string(&Value::Object(result.clone())).unwrap_or_default());
    Ok(())
}

/// A `project.yaml` under `.moai-cli/` or `.moai/` after the apply (REQ-11).
fn project_apply(run: &mut Run) -> Result<(), StepError> {
    let digest = run
        .digest
        .clone()
        .ok_or_else(|| StepError::Failed("the plan has no plan_digest".to_string()))?;
    let plan_text = run
        .plan_text
        .clone()
        .ok_or_else(|| StepError::Failed("the plan has no plan_digest".to_string()))?;
    let done = run.exec(
        vec![
            run.bin.display().to_string(),
            "project-apply".to_string(),
            run.proj.display().to_string(),
            "--plan-digest".to_string(),
            digest,
            "--permission-reference".to_string(),
            "smoke-harness".to_string(),
        ],
        plan_text.as_bytes(),
    )?;
    run.envelope(&done)?;
    let profiles = [
        crate::state_root::path(&run.proj, "project.yaml"),
        run.proj.join(crate::fixed_state!("project.yaml")),
    ];
    if !profiles.iter().any(|profile| profile.is_file()) {
        return Err(StepError::Failed(
            "no project.yaml under .moai-cli/ or .moai/ after the apply".to_string(),
        ));
    }
    Ok(())
}

/// `claude` is argv[0], `executed=false` (REQ-12).
fn launcher_dry_run(run: &mut Run) -> Result<(), StepError> {
    let done = run.exec(
        vec![
            run.bin.display().to_string(),
            "cc".to_string(),
            "-a".to_string(),
            "--dry-run".to_string(),
        ],
        b"",
    )?;
    if done.code != 0 {
        return Err(StepError::Failed(format!("exit code {}", done.code)));
    }
    let doc: Value = serde_json::from_str(&done.stdout)
        .map_err(|_| StepError::Failed("the output is not JSON".to_string()))?;
    let argv = doc.as_object().and_then(|object| object.get("argv"));
    let first = argv
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(Value::as_str);
    if first != Some("claude") {
        return Err(StepError::Failed(
            "the dry run does not name `claude` as the host command".to_string(),
        ));
    }
    if doc.as_object().and_then(|object| object.get("executed")) != Some(&Value::Bool(false)) {
        return Err(StepError::Failed(
            "the dry run says it started the host".to_string(),
        ));
    }
    Ok(())
}

/// The fake host gets `--name agent-<n>`, a terminal and the temporary HOME (REQ-12, D-3).
fn launcher_host_in_pty(run: &mut Run) -> Result<(), StepError> {
    let host = run.fakebin.join("claude");
    std::fs::write(&host, FAKE_HOST).map_err(|e| unexpected(&e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&host, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| unexpected(&e))?;
    }
    let (code, text) = run.pty_run(
        &[
            run.bin.display().to_string(),
            "cc".to_string(),
            "-a".to_string(),
        ],
        PTY_TIMEOUT,
    )?;
    if code != 0 {
        return Err(StepError::Failed(format!("exit code {code}")));
    }
    if !fake_host_got_name(&text) {
        return Err(StepError::Failed(
            "the fake host did not get `--name agent-<n>`".to_string(),
        ));
    }
    if !text.contains("FAKE-HOST tty=yes") {
        return Err(StepError::Failed(
            "the fake host did not get a terminal".to_string(),
        ));
    }
    let seen = text.lines().find_map(|line| {
        line.split_once("FAKE-HOST home=")
            .and_then(|(_, rest)| rest.split_whitespace().next().map(str::to_string))
    });
    match seen {
        Some(spelled) if realpath(&spelled) == realpath(&run.home) => {}
        _ => {
            return Err(StepError::Failed(
                "the fake host did not see the temporary HOME".to_string(),
            ));
        }
    }
    Ok(())
}

/// `FAKE-HOST argv: .*--name agent-\d+` on one line (the Python regex's match).
fn fake_host_got_name(text: &str) -> bool {
    const MARK: &str = "FAKE-HOST argv: ";
    const NAME: &str = "--name agent-";
    text.lines().any(|line| {
        if let Some(start) = line.find(MARK) {
            let rest = &line[start + MARK.len()..];
            if let Some(at) = rest.find(NAME) {
                let after = &rest[at + NAME.len()..];
                return after.chars().next().is_some_and(|c| c.is_ascii_digit());
            }
        }
        false
    })
}

/// The SIGTERM disposition during a run: the handler only sets the flag, so it is
/// async-signal-safe; the previous disposition is restored when the run ends.
#[cfg(unix)]
extern "C" fn on_sigterm(_signal: libc::c_int) {
    INTERRUPTED.store(true, Ordering::Relaxed);
}

/// Run one area request to completion: the trace and the exit code (REQ-2..REQ-4, REQ-13,
/// REQ-15). The command answers with this code, no envelope (the heavy-slot-acquire shape).
pub fn run(area: &str, bin: Option<&Path>, repo: Option<&Path>, keep: bool) -> i32 {
    let started = Instant::now();
    // -- validation: usage errors and the refused base exit 2 before anything is created --
    if area != "all" && !AREAS.contains(&area) {
        eprintln!("smoke: unknown area '{area}' (install, update, project, launcher, all)");
        return 2;
    }
    let repo = PathBuf::from(realpath(
        repo.map(Path::to_path_buf).unwrap_or_else(default_repo),
    ));
    let binary = match resolve_binary(bin, &repo) {
        Ok(binary) => binary,
        Err(reason) => {
            eprintln!("smoke: {reason}");
            return 2;
        }
    };
    let home = std::env::var("HOME").ok();
    let homes = real_homes(home.as_deref(), &account_home);
    let base = match temp_base(None, &homes) {
        Ok(base) => base,
        Err(reason) => {
            eprintln!("smoke: {reason}");
            return 2;
        }
    };
    #[cfg(not(unix))]
    if area == "launcher" {
        eprintln!("smoke: launcher refused: this platform has no pty");
        return 2;
    }
    let root = match make_temp_root(Path::new(&base)) {
        Ok(root) => root,
        Err(e) => {
            eprintln!("smoke: could not create the temporary root in {base}: {e}");
            return 2;
        }
    };
    let root = PathBuf::from(realpath(&root));
    out_line(&format!(
        "smoke: start area={area} bin={} root={}",
        binary.display(),
        root.display()
    ));
    #[cfg(unix)]
    // SAFETY: signal() replaces the SIGTERM disposition process-wide; the handler only stores
    // an atomic bool (async-signal-safe), and the previous disposition is restored below.
    let previous =
        unsafe { libc::signal(libc::SIGTERM, on_sigterm as *const () as libc::sighandler_t) };
    let mut steps = 0;
    let mut failed: Option<String> = None;
    let mut was_interrupted = false;
    let all = area == "all";
    let areas: Vec<&str> = if all { AREAS.to_vec() } else { vec![area] };
    for one in areas {
        #[cfg(not(unix))]
        if one == "launcher" {
            out_line("smoke: launcher refused: this platform has no pty");
            continue;
        }
        if interrupted_flag() {
            was_interrupted = true;
            break;
        }
        let where_base = if all { root.join(one) } else { root.clone() };
        let result = run_area(one, &binary, &repo, &where_base, all);
        if result.interrupted {
            was_interrupted = true;
            break;
        }
        steps += result.steps;
        if let Some(bad) = result.failed {
            failed = Some(if all { format!("{one}/{bad}") } else { bad });
            break;
        }
    }
    #[cfg(unix)]
    // SAFETY: restoring the disposition recorded when the handler was installed.
    unsafe {
        libc::signal(libc::SIGTERM, previous)
    };
    if was_interrupted {
        failed = Some("interrupted".to_string());
        out_line("[FAIL] interrupted: the run was stopped by a signal");
    }
    if keep {
        out_line(&format!("smoke: kept root={}", root.display()));
    } else {
        let left = remove_root(Path::new(&root), &remove_tree);
        if !left.is_empty() {
            out_line(&format!(
                "smoke: could not remove root={}: {left}",
                root.display()
            ));
            if failed.is_none() {
                failed = Some("cleanup".to_string());
            }
        }
    }
    let took = started.elapsed().as_secs_f64();
    match failed {
        Some(failed) => {
            out_line(&format!(
                "smoke: {area} fail steps={steps} failed={failed} time={took:.1}s"
            ));
            1
        }
        None => {
            out_line(&format!("smoke: {area} pass steps={steps} time={took:.1}s"));
            0
        }
    }
}

/// `tempfile.mkdtemp(prefix="moai-smoke-", dir=base)`: a fresh folder with a random suffix,
/// owned by the run from here on (`into_path` keeps it; the run removes it itself).
fn make_temp_root(base: &Path) -> io::Result<PathBuf> {
    tempfile::Builder::new()
        .prefix("moai-smoke-")
        .tempdir_in(base)
        .map(tempfile::TempDir::keep)
}

#[cfg(test)]
mod tests {
    use super::{inside, isolated_env, real_homes, step_path, temp_base, with_exe_suffix};
    use std::path::Path;

    /// C-1012 AC-1: run.sh and the default path name the binary with no extension; on Windows
    /// the file is `moai.exe`, and the suffix is added only when the name is no file as spelled
    /// (the suffix is an argument so any host can pin the Windows shape).
    #[test]
    fn smoke_the_binary_name_gets_the_platform_suffix_when_it_has_none() {
        let folder = tempfile::tempdir().unwrap();
        let bare = folder.path().join("moai");
        let suffixed = folder.path().join("moai.exe");
        std::fs::write(&suffixed, "exe").unwrap();
        // only the suffixed file exists: the bare name finds it
        assert_eq!(with_exe_suffix(bare.clone(), ".exe"), suffixed);
        // the name as given, with its suffix, stays
        assert_eq!(with_exe_suffix(suffixed.clone(), ".exe"), suffixed);
        // a platform with no suffix (Unix) never rewrites the name
        assert_eq!(with_exe_suffix(bare.clone(), ""), bare);
        // neither spelling is a file: the name stays as the caller gave it
        let missing = folder.path().join("nothing");
        assert_eq!(with_exe_suffix(missing.clone(), ".exe"), missing);
        // a file spelled as given wins over a suffixed sibling (a bare file really named so)
        std::fs::write(&bare, "bare").unwrap();
        assert_eq!(with_exe_suffix(bare.clone(), ".exe"), bare);
    }

    /// C-1012 AC-2: on Windows the system's home and temp lookups read USERPROFILE, TEMP and
    /// TMP, so those name the temporary folders; SystemRoot is the one caller value passed on,
    /// and the Unix set has none of them.
    #[test]
    fn smoke_the_windows_step_env_names_the_temp_folders_and_passes_only_system_root() {
        let home = Path::new("/world/home");
        let tmp = Path::new("/world/tmp");
        let fakebin = Path::new("/world/fakebin");
        let get = |env: &[(String, String)], key: &str| {
            env.iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        };
        let git_folder = tempfile::tempdir().unwrap();
        let git = git_folder.path().join("git.exe").display().to_string();
        let win = isolated_env(
            home,
            tmp,
            fakebin,
            &git,
            true,
            Some("C:\\Windows".to_string()),
        );
        assert_eq!(get(&win, "USERPROFILE").as_deref(), Some("/world/home"));
        assert_eq!(get(&win, "TEMP").as_deref(), Some("/world/tmp"));
        assert_eq!(get(&win, "TMP").as_deref(), Some("/world/tmp"));
        assert_eq!(get(&win, "SystemRoot").as_deref(), Some("C:\\Windows"));
        assert_eq!(get(&win, "HOME").as_deref(), Some("/world/home"));
        let names: Vec<&str> = win.iter().map(|(name, _)| name.as_str()).collect();
        for name in &names {
            assert!(
                [
                    "HOME",
                    "PATH",
                    "TMPDIR",
                    "LANG",
                    "LC_ALL",
                    "TERM",
                    "GIT_CONFIG_GLOBAL",
                    "GIT_CONFIG_NOSYSTEM",
                    "DEVELOPER_DIR",
                    "USERPROFILE",
                    "TEMP",
                    "TMP",
                    "SystemRoot",
                ]
                .contains(name),
                "an unexpected variable reaches a step: {name}"
            );
        }
        // an empty SystemRoot is no value to pass on
        let empty = isolated_env(home, tmp, fakebin, "git", true, Some(String::new()));
        assert_eq!(get(&empty, "SystemRoot"), None);
        // the Unix set holds none of the Windows names, and its PATH is the fixed one
        let unix = isolated_env(
            home,
            tmp,
            fakebin,
            "/usr/bin/git",
            false,
            Some("C:\\Windows".to_string()),
        );
        for key in ["USERPROFILE", "TEMP", "TMP", "SystemRoot"] {
            assert_eq!(get(&unix, key), None, "{key}");
        }
        let unix_path = get(&unix, "PATH").expect("the Unix env has a PATH");
        assert_eq!(
            std::env::split_paths(&unix_path).collect::<Vec<_>>(),
            vec![
                fakebin.to_path_buf(),
                Path::new("/usr/bin").to_path_buf(),
                Path::new("/bin").to_path_buf()
            ]
        );
    }

    /// C-1012 AC-2: the Windows step PATH is the fakebin folder plus the folder of an absolute
    /// `git`; a bare `git` adds nothing, and the Unix folders are not on it.
    #[test]
    fn smoke_the_windows_step_path_holds_the_fakebin_and_the_git_folder() {
        let fakebin = Path::new("/world/fakebin");
        let folders =
            |text: String| -> Vec<std::path::PathBuf> { std::env::split_paths(&text).collect() };
        let git_folder = tempfile::tempdir().unwrap();
        let git = git_folder.path().join("git.exe").display().to_string();
        assert_eq!(
            folders(step_path(fakebin, &git, true)),
            vec![fakebin.to_path_buf(), git_folder.path().to_path_buf()]
        );
        assert_eq!(
            folders(step_path(fakebin, "git", true)),
            vec![fakebin.to_path_buf()]
        );
        assert_eq!(
            folders(step_path(fakebin, "/usr/bin/git", false)),
            vec![
                fakebin.to_path_buf(),
                Path::new("/usr/bin").to_path_buf(),
                Path::new("/bin").to_path_buf()
            ]
        );
    }

    /// Other spellings of `base` that exist on this machine and name the same folder
    /// (the Python IdentityTest's `spellings`).
    fn spellings(base: &Path) -> Vec<(&'static str, String)> {
        let plain = base.display().to_string();
        let mut found = vec![("plain", plain)];
        let swapped = base.display().to_string();
        let swapped: String = swapped
            .chars()
            .map(|c| {
                if c.is_ascii_uppercase() {
                    c.to_ascii_lowercase()
                } else {
                    c.to_ascii_uppercase()
                }
            })
            .collect();
        if swapped != base.display().to_string() && Path::new(&swapped).is_dir() {
            found.push(("other letter case", swapped));
        }
        let firmlink = format!("/System/Volumes/Data{}", base.display());
        if Path::new(&firmlink).is_dir() {
            found.push(("firmlink", firmlink));
        }
        found
    }

    /// AC-3: `inside` compares file identity, not spelling — the case and firmlink spellings
    /// of a folder inside the home compare equal, a folder outside does not.
    #[test]
    fn smoke_inside_compares_file_identity_not_spelling() {
        let home = tempfile::tempdir().unwrap();
        let base = home.path().join("tmp");
        std::fs::create_dir(&base).unwrap();
        let other = tempfile::tempdir().unwrap();
        for (name, spelled) in spellings(&base) {
            assert!(
                inside(Path::new(&spelled), home.path()),
                "{name}: {spelled}"
            );
        }
        assert!(inside(home.path(), home.path()));
        assert!(!inside(other.path(), home.path()));
        assert!(!inside(home.path().parent().unwrap(), home.path()));
    }

    /// AC-3: a temporary base inside the real home is refused in every spelling of it, and a
    /// base outside is returned as spelled.
    #[test]
    fn smoke_a_temp_base_is_refused_in_every_spelling_of_the_home() {
        let home = tempfile::tempdir().unwrap();
        let base = home.path().join("tmp");
        std::fs::create_dir(&base).unwrap();
        let homes = vec![home.path().display().to_string()];
        for (name, spelled) in spellings(&base) {
            assert!(
                temp_base(Some(&spelled), &homes).is_err(),
                "{name}: {spelled}"
            );
        }
        let outside = tempfile::tempdir().unwrap();
        let outside_str = outside.path().display().to_string();
        assert_eq!(temp_base(Some(&outside_str), &homes).unwrap(), outside_str);
    }

    /// AC-3: the real home is both HOME and the account entry; either alone counts, the root
    /// never does, and a base inside the account's home is refused while HOME names another
    /// folder.
    #[test]
    fn smoke_the_real_home_is_both_home_and_the_account_entry() {
        let one = tempfile::tempdir().unwrap();
        let two = tempfile::tempdir().unwrap();
        let one_str = one.path().display().to_string();
        let two_str = two.path().display().to_string();
        let account_two = || Some(two_str.clone());
        let none = || None;
        let both = real_homes(Some(&one_str), &account_two);
        assert_eq!(both, vec![one_str.clone(), two_str.clone()]);
        assert_eq!(real_homes(None, &account_two), vec![two_str.clone()]);
        assert_eq!(real_homes(Some(&one_str), &none), vec![one_str.clone()]);
        assert_eq!(real_homes(Some("/"), &none), Vec::<String>::new());
        // a temp base inside the account's home is refused when HOME names another folder
        let base = two.path().join("tmp");
        std::fs::create_dir(&base).unwrap();
        assert!(temp_base(Some(&base.display().to_string()), &both).is_err());
    }
}
