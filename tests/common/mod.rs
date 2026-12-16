//! Helpers shared by integration tests.
pub mod atlas_baseline;
pub mod atlas_three_arm;
pub mod cargo;
pub mod cli;
pub mod fake_exe;
pub mod git;
pub mod home;
#[cfg(unix)]
pub mod pty;
pub mod screens;
use moai_cli::forge::transport::{Exchange, HttpRequest, HttpResponse};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The `moai` executable this build produced: the public name every test runs (#2792 R4).
/// One place names it, so a later rename touches this line and not every test.
#[allow(dead_code)] // every test crate includes this module; not every one runs the binary
pub const MOAI_BIN: &str = env!("CARGO_BIN_EXE_moai");

/// The `Cargo.toml` of a `check affected` fixture project. The check reads the crate's names from
/// the checked tree (SPEC-20261129-retire-moai-cli-name REQ-5) and runs every target of a tree
/// without readable names.
#[allow(dead_code)] // only the check fixtures write it
pub const FIXTURE_MANIFEST: &str =
    "[package]\nname = \"moai-cli\"\n\n[[bin]]\nname = \"moai-cli\"\npath = \"src/main.rs\"\n";

/// Registers a live lane session (`agent-1`) in the clone of the repository at `root`, the way
/// MODE-AGENT does at start (`session-register`). The `issue/<n>` commit guard applies only in a
/// clone with a live lane session (SPEC-20261117-commit-guard-users), so a lane fixture calls this.
/// It runs with a temporary HOME of its own (C-80 audit N4), never the real one.
#[allow(dead_code)] // only the commit-guard test crates register a lane
pub fn register_lane(root: &Path) {
    let home = tempfile::TempDir::new().unwrap();
    let out = std::process::Command::new(MOAI_BIN)
        .args([
            "session-register",
            &root.to_string_lossy(),
            "--name",
            "agent-1",
        ])
        .current_dir(root)
        .env("HOME", home.path())
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env_remove("GIT_DIR")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "session-register: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Installs both names of this build into `dir` the way an earlier install laid them out (#2725
/// R1 B2): a copy named `moai-cli` and a hard link `moai` to it, so the two are one file and
/// `moai` identifies as its `moai-cli` sibling. Returns `(moai_cli, moai)`.
#[allow(dead_code)] // only the two-name tests install both
pub fn install_both_names(dir: &Path) -> (PathBuf, PathBuf) {
    std::fs::create_dir_all(dir).unwrap();
    let suffix = std::env::consts::EXE_SUFFIX;
    let cli = dir.join(format!("moai-cli{suffix}"));
    let moai = dir.join(format!("moai{suffix}"));
    copy_executable(Path::new(MOAI_BIN), &cli);
    std::fs::hard_link(&cli, &moai).unwrap();
    (cli, moai)
}

/// Writes to `path` a second file of this build with other bytes: its `moai` with one byte
/// appended. A shell appends it, so no open handle of this process keeps the file busy when it
/// runs.
#[allow(dead_code)] // only the tests of a differing copy write one
pub fn other_bytes_of_this_build(path: &Path) {
    copy_executable(Path::new(MOAI_BIN), path);
    let done = std::process::Command::new("sh")
        .args(["-c", "printf x >> \"$1\"", "sh"])
        .arg(path)
        .status()
        .unwrap();
    assert!(done.success(), "append to {path:?}");
}

/// This build's executable under the earlier file name `moai-cli`, which an earlier install may
/// still call, in a temporary folder of its own. Keep the folder alive while the path is run.
#[allow(dead_code)] // only the earlier-name tests run it
pub fn earlier_named_bin() -> (tempfile::TempDir, String) {
    let dir = tempfile::TempDir::new().unwrap();
    let (cli, _) = install_both_names(dir.path());
    let path = cli.to_str().unwrap().to_string();
    (dir, path)
}

/// #2699: `Command::env_clear` for a test's child that keeps the developer folder the test
/// process got from `.cargo/config.toml` (`DEVELOPER_DIR`). Without it the macOS `/usr/bin/git`
/// shim of every git call under the child's fresh temporary HOME starts
/// `xcodebuild -license check`. The value is passed on only when it names a folder that exists,
/// so a Mac without that folder keeps its shim's own choice. Tests call `.clean_env()` and never
/// clear a child's environment themselves (`tests/cargo_env_developer_dir.rs` scans for it).
#[allow(dead_code)] // test crates that never clear a child's environment include this module too
pub trait CleanEnv {
    fn clean_env(&mut self) -> &mut Self;
}

/// The debug-build test switch of SPEC-20261121-cheap-process-scan: with `empty`, the two
/// process scans of `src/worktree_gc.rs` answer "no process uses anything" without running
/// `lsof` over the whole machine (SPEC-20261122-test-process-table-default). A child built by
/// `clean_env`, or by the command helper of a named slow test file (`process_table()`), carries
/// the switch; a test that judges whether a program uses a folder calls
/// `use_real_process_table()` first, and its later commands read the real table.
#[allow(dead_code)] // not every test crate spawns a command that reads the process table
pub const PROCESS_TABLE_SWITCH: &str = "MOAI_TEST_PROCESS_TABLE";
#[allow(dead_code)]
pub const NO_PROCESS_TABLE: (&str, &str) = (PROCESS_TABLE_SWITCH, "empty");
#[allow(dead_code)]
pub const REAL_PROCESS_TABLE: (&str, &str) = (PROCESS_TABLE_SWITCH, "real");

/// The debug-build test switch of SPEC-20261213-land-single-gate: a single `card land` that moves
/// the branch runs the wide check first, and with `skip` and no check program named it runs none,
/// so a test that only needs a landing keeps running the code it tests. A test that names a check
/// program (`MOAI_TEST_LAND_CHECK`) always gets that program run. A release build never reads it.
#[allow(dead_code)] // not every test crate spawns a command that lands a card
pub const NO_LAND_GATE: (&str, &str) = (LAND_GATE_SWITCH, "skip");

/// The name of that switch, for the tests that list the variables a child may see.
#[allow(dead_code)] // only the tests that list a child's variables name it
pub const LAND_GATE_SWITCH: &str = "MOAI_TEST_LAND_GATE";

/// The debug-build test switch of SPEC-20261215-capacity-wip-limit: with `off` and no
/// `MOAI_TEST_MACHINE`, the work-in-progress limit leaves the machine's load out, so a test that
/// takes cards does not depend on the load of the machine it runs on. A release build never reads
/// it.
#[allow(dead_code)]
pub const WIP_CAPACITY_SWITCH: &str = "MOAI_TEST_WIP_CAPACITY";
#[allow(dead_code)]
pub const NO_WIP_CAPACITY: (&str, &str) = (WIP_CAPACITY_SWITCH, "off");

thread_local! {
    // libtest runs each test on a thread of its own, so the choice stays with one test.
    static REAL_TABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The calling test judges whether a program uses a folder: from now on its commands read the
/// machine's real process table. A helper that starts a program in a folder calls it. The choice
/// belongs to the calling thread: a command built on a thread the test starts gets the default
/// (`empty`) unless that thread calls this too.
#[allow(dead_code)]
pub fn use_real_process_table() {
    REAL_TABLE.with(|c| c.set(true));
}

/// The switch value for the calling test's next command: `NO_PROCESS_TABLE` unless the test
/// called `use_real_process_table`.
#[allow(dead_code)]
pub fn process_table() -> (&'static str, &'static str) {
    if REAL_TABLE.with(|c| c.get()) {
        REAL_PROCESS_TABLE
    } else {
        NO_PROCESS_TABLE
    }
}

/// Start `cmd` as the leader of a process group of its own, so `kill_group` also stops the
/// programs it starts: a shell holder's `sleep` outlives a kill of the shell alone.
#[cfg(unix)]
#[allow(dead_code)]
pub fn spawn_group(cmd: &mut std::process::Command) -> std::process::Child {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0).spawn().unwrap()
}

/// Stop the group `spawn_group` started (`kill -KILL -- -<group>`) and reap its leader.
#[cfg(unix)]
#[allow(dead_code)]
pub fn kill_group(child: &mut std::process::Child) {
    let _ = std::process::Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

impl CleanEnv for std::process::Command {
    fn clean_env(&mut self) -> &mut Self {
        self.env_clear();
        if let Some(dir) = std::env::var_os("DEVELOPER_DIR").filter(|d| Path::new(d).is_dir()) {
            self.env("DEVELOPER_DIR", dir);
        }
        self.envs([process_table(), NO_LAND_GATE, NO_WIP_CAPACITY]);
        // A Windows child with a cleared environment has no PATH, so its first git spawn
        // fails with "program not found" (card C-918); git's own children then need
        // SystemRoot for their Winsock/crypto start-up (the card C-910 lesson; the launcher
        // fix C-913 is the pattern). Unix children keep the cleared environment, and the
        // child environment a test pins (`tests/cargo_env_developer_dir.rs`) stays exact.
        #[cfg(windows)]
        {
            if let Some(root) = std::env::var_os("SystemRoot") {
                self.env("SystemRoot", root);
            }
            self.env("PATH", git::path_env());
        }
        self
    }
}

/// A recorded response with a JSON body and no headers (#2256). Built through the
/// constructor, so a new optional `HttpResponse` field never touches the fixtures.
#[allow(dead_code)] // only the forge/claim test crates replay exchanges
pub fn json_response(status: u16, body: serde_json::Value) -> HttpResponse {
    HttpResponse::new(status).with_body(body)
}

/// One recorded exchange: a body-less request answered by `response` (#2256).
#[allow(dead_code)] // only the forge/claim test crates replay exchanges
pub fn exchange(method: &str, url: &str, response: HttpResponse) -> Exchange {
    Exchange {
        request: HttpRequest::new(method, url),
        response,
    }
}

/// Writes an executable test script (mode 0755) through a short-lived `sh` child, so this
/// multi-threaded test process never holds a write fd on the script (#2283).
///
/// With an in-process `fs::write`, a parallel test thread that forks while the write fd is
/// open hands a copy of that fd to its child, which keeps it until its own exec. On Linux,
/// exec of a file that any process holds open for writing fails with ETXTBSY ("executable
/// file busy"), so the script's first spawn can fail at random (rc-ci run 42573077303).
/// macOS does not refuse such an exec, so the race only shows on Linux.
#[allow(dead_code)] // test crates that only replay exchanges include this module too (#2256)
pub fn write_executable(path: &Path, content: &str) {
    #[cfg(unix)]
    {
        use std::process::{Command, Stdio};
        let mut child = Command::new("sh")
            .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn sh to write a test script");
        // If the redirection fails, sh exits without reading; the status check below then
        // reports the real failure instead of an EPIPE panic.
        feed_stdin(&mut child, content.as_bytes());
        let status = child.wait().expect("wait for sh");
        assert!(status.success(), "writing {} failed", path.display());
    }
    #[cfg(not(unix))]
    std::fs::write(path, content).unwrap();
}

/// Copies an executable (mode 0755) through a short-lived `sh` child, for the same reason as
/// [`write_executable`]: an in-process `fs::copy` holds a write fd on `dest` that a concurrent
/// fork can inherit. A temp-name write plus rename does not help — the inherited fd still
/// refers to the renamed inode.
#[allow(dead_code)] // only some test crates copy a binary
pub fn copy_executable(src: &Path, dest: &Path) {
    #[cfg(unix)]
    {
        let status = std::process::Command::new("sh")
            .args(["-c", "cp \"$1\" \"$2\" && chmod 755 \"$2\"", "sh"])
            .arg(src)
            .arg(dest)
            .status()
            .expect("spawn sh to copy a test executable");
        assert!(
            status.success(),
            "copying {} to {} failed",
            src.display(),
            dest.display()
        );
    }
    #[cfg(not(unix))]
    {
        std::fs::copy(src, dest).unwrap();
    }
}

/// Waits until the wall-clock second is strictly later than the second of `t`, polling
/// every 25 ms. Receipts and ledger events carry second-resolution timestamps, so a test
/// that records an event and then starts a child that must read it as older waits for the
/// clock to pass it instead of sleeping a fixed 1.1 s: the property (the next read sits in
/// a later second) is identical and the cost is only the real gap. A clock that cannot be
/// read falls back to the old fixed sleep; 10 s without the second advancing is a panic.
#[allow(dead_code)] // only the participation tests wait out the recorded second
pub fn wait_second_after(t: SystemTime) {
    let started = SystemTime::now();
    loop {
        let now = SystemTime::now();
        match now.duration_since(t) {
            // The clock sits before `t` (it went backwards past it): the fixed sleep waits
            // long enough whatever the clock did, so keep it as the fallback.
            Err(_) => {
                std::thread::sleep(Duration::from_millis(1100));
                return;
            }
            Ok(elapsed) => {
                if elapsed >= Duration::from_secs(1) {
                    return;
                }
            }
        }
        if let Ok(waited) = now.duration_since(started) {
            assert!(
                waited < Duration::from_secs(10),
                "wait_second_after: 10 s without the clock passing the recorded second"
            );
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Writes `bytes` to a spawned child's stdin and closes it (#2348, PR #2382 CI).
///
/// A child may exit before reading its stdin (a usage error, a refused request), and the
/// write then races that exit: once the read end is gone the write fails with EPIPE. The
/// tests assert the child's exit status and output, never that the write completed, so a
/// broken pipe is tolerated and any other write error still fails the test.
#[allow(dead_code)] // not every test crate feeds a child's stdin
pub fn feed_stdin(child: &mut std::process::Child, bytes: &[u8]) {
    let pipe = child.stdin.take().expect("child stdin is piped");
    write_stdin(pipe, bytes);
}

/// The write half of [`feed_stdin`] for a pipe already taken from the child; the pipe is
/// closed on return.
#[allow(dead_code)] // not every test crate feeds a child's stdin
pub fn write_stdin(mut pipe: std::process::ChildStdin, bytes: &[u8]) {
    use std::io::Write;
    stdin_write_outcome(pipe.write_all(bytes));
}

/// Accepts a completed write or a broken pipe; panics on any other write error.
#[allow(dead_code)] // not every test crate feeds a child's stdin
pub fn stdin_write_outcome(result: std::io::Result<()>) {
    match result {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("stdin write failed: {e}"),
    }
}
