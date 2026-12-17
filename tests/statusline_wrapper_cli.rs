//! The Claude Code statusline wrapper (`tools/claude-statusline.sh`), ported from the Python
//! `tests/claude_statusline_wrapper_test.py` that this change deleted
//! (SPEC-20261202-internal-docs-private REQ-11, AC-10, D-8).
//!
//! Every case runs the wrapper the way Claude Code does (the file itself, through its
//! shebang) in a temporary HOME whose name holds spaces and shell metacharacters, with an
//! environment built from scratch. The real HOME, the installed moai and the Go build are
//! never run: the Rust and Go executables are fakes that record their argv, cwd and stdin.
//! PATH starts with a decoy `moai` executable that records a call too, so any PATH lookup of
//! the Go name shows up as a decoy record. The Rust name `moai-cli` is looked up on PATH
//! last, and only a test that calls `path_cli` puts one there.
//!
//! The one check the Python original had that byte-compared the wrapper against the private
//! design document (`docs/2383-statusline-switch-design.md`, section 4.1) is dropped here
//! with its reason (REQ-6): the document left the public tree with this change, and REQ-5
//! forbids opening it. The wrapper's static form (one `command -v`, no sourcing, no
//! temporary file) stays pinned by `only_moai_cli_is_looked_up_on_path…`.

#![cfg(unix)]

use std::fs;
use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use tempfile::TempDir;

mod common;
use common::CleanEnv;

/// The repository root.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

// The suite runs a POSIX shell wrapper and needs the exec bit and links; these helpers keep the
// file compiling on a Windows host, where the tests themselves are not run.
#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("fake chmod");
}
#[cfg(windows)]
fn set_mode(_path: &Path, _mode: u32) {}

#[cfg(unix)]
fn make_symlink(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).expect("link");
}
#[cfg(windows)]
fn make_symlink(_target: &Path, _link: &Path) {
    panic!("link tests run on unix only");
}

fn wrapper() -> PathBuf {
    Path::new(ROOT).join("tools/claude-statusline.sh")
}

/// Not valid UTF-8, no trailing newline, a NUL byte and a line break: the wrapper must pass
/// the bytes through untouched (it never reads or re-serializes stdin).
const STDIN: &[u8] = b"{\"model\":{\"display_name\":\"Opus\"},\"cwd\":\"/x y\"}\n\xff\xfe\x00tail";

/// The fake executable: appends `name|argv|pwd` to the log and copies stdin byte for byte
/// to `<log>.<name>.stdin` (the shell's own redirection — no command from PATH is run).
fn fake_script(name: &str, code: i32) -> String {
    format!(
        "#!/bin/sh\nprintf '%s|%s|%s\\n' \"{name}\" \"$*\" \"$(pwd)\" >> \"$FAKE_LOG\"\n\
         /bin/cat > \"$FAKE_LOG.{name}.stdin\"\nprintf 'out-{name}'\nexit {code}\n"
    )
}

struct Fixture {
    _tmp: TempDir,
    home: PathBuf,
    cwd: PathBuf,
    log: PathBuf,
    pathbin: PathBuf,
    path_value: String,
}

/// The one fixture every case builds: a HOME named `home dir $(x);'q"&` (spaces and shell
/// metacharacters survive the whole chain), a project folder as the cwd, a calls log, a
/// decoy `moai` first on PATH, and a path-bin folder for the `moai-cli` lookups.
fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().expect("tempdir");
    // resolve(): the fakes report the physical cwd (macOS mounts the temp dir under a link).
    let base = fs::canonicalize(tmp.path()).expect("canonicalize");
    let home = base.join("home dir $(x);'q\"&");
    fs::create_dir(&home).expect("home dir");
    let cwd = base.join("project dir");
    fs::create_dir(&cwd).expect("project dir");
    let log = base.join("calls.log");
    let decoys = base.join("decoy-bin");
    fs::create_dir(&decoys).expect("decoy dir");
    fake(&decoys.join("moai"), "decoy-moai", 0, 0o755);
    let pathbin = base.join("path-bin");
    fs::create_dir(&pathbin).expect("path-bin");
    let path_value = common::git::path_env_with(&[&pathbin, &decoys]);
    Fixture {
        _tmp: tmp,
        home,
        cwd,
        log,
        pathbin,
        path_value,
    }
}

fn fake(path: &Path, name: &str, code: i32, mode: u32) {
    fs::create_dir_all(path.parent().expect("a parent")).expect("fake parent");
    fs::write(path, fake_script(name, code)).expect("fake write");
    set_mode(path, mode);
}

impl Fixture {
    fn rust(&self) -> PathBuf {
        self.rust_with(0, 0o755)
    }

    fn rust_with(&self, code: i32, mode: u32) -> PathBuf {
        let path = self.home.join(".moai-cli").join("path").join("moai-cli");
        fake(&path, "rust", code, mode);
        path
    }

    fn moved(&self) -> PathBuf {
        self.moved_with("rust", 0, 0o755)
    }

    fn moved_with(&self, name: &str, code: i32, mode: u32) -> PathBuf {
        let path = self.home.join(".moai").join("path").join("moai-cli");
        fake(&path, name, code, mode);
        path
    }

    fn path_cli(&self) -> PathBuf {
        self.path_cli_with(0, 0o755)
    }

    fn path_cli_with(&self, code: i32, mode: u32) -> PathBuf {
        let path = self.pathbin.join("moai-cli");
        fake(&path, "pathcli", code, mode);
        path
    }

    /// The installed shape of `path/moai`: a link to a build under `versions/`.
    fn moai_link(&self, rel: &[&str], name: &str, code: i32, mode: u32) -> PathBuf {
        let mut link = self.home.clone();
        for part in rel {
            link = link.join(part);
        }
        let mut target = link.parent().expect("link parent").to_path_buf();
        target.pop();
        let dir = format!("v-{name}");
        target.extend(["versions", dir.as_str(), "bin", "moai"]);
        fake(&target, name, code, mode);
        fs::create_dir_all(link.parent().expect("link parent")).expect("link parent");
        make_symlink(&target, &link);
        link
    }

    fn moai_moved_link(&self, name: &str) -> PathBuf {
        self.moai_link(&[".moai", "path", "moai"], name, 0, 0o755)
    }

    fn moai_old_link(&self, name: &str) -> PathBuf {
        self.moai_link(&[".moai-cli", "path", "moai"], name, 0, 0o755)
    }

    fn go(&self) -> PathBuf {
        let path = self.home.join("go").join("bin").join("moai.old");
        fake(&path, "go", 0, 0o755);
        path
    }

    fn run_wrapper(&self) -> (i32, Vec<u8>, Vec<u8>) {
        self.run_wrapper_with_stdin(STDIN)
    }

    fn run_wrapper_with_stdin(&self, stdin: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
        let mut child = Command::new(wrapper())
            .clean_env()
            .env("HOME", &self.home)
            .env("PATH", &self.path_value)
            .env("FAKE_LOG", &self.log)
            .current_dir(&self.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the wrapper runs");
        if let Err(err) = child
            .stdin
            .as_mut()
            .expect("stdin is piped")
            .write_all(stdin)
        {
            // Only a broken pipe asks whether the wrapper ended: any other write error
            // fails at once, without a wait.
            let ended =
                err.kind() == io::ErrorKind::BrokenPipe && wrapper_ends_within_grace(&mut child);
            if !stdin_write_error_tolerated(&err, ended) {
                panic!("stdin written: {err:?}");
            }
        }
        let out = child.wait_with_output().expect("the wrapper exits");
        (out.status.code().unwrap_or(-1), out.stdout, out.stderr)
    }

    /// The runs the fakes recorded: `name|argv|pwd` lines, split on `|`.
    fn calls(&self) -> Vec<Vec<String>> {
        let Ok(text) = fs::read_to_string(&self.log) else {
            return Vec::new();
        };
        text.lines()
            .map(|line| line.split('|').map(str::to_string).collect())
            .collect()
    }

    /// One call: `name statusline <cwd>` on the log, and the stdin bytes copied untouched.
    fn assert_called_once(&self, name: &str) {
        assert_eq!(
            self.calls(),
            [vec![
                name.to_string(),
                "statusline".to_string(),
                self.cwd.to_string_lossy().to_string()
            ]],
            "the calls log"
        );
        let stdin_copy = fs::read(self.log.with_file_name(format!(
            "{}.{name}.stdin",
            self.log.file_name().unwrap().to_string_lossy()
        )))
        .expect("the stdin copy");
        assert_eq!(stdin_copy, STDIN, "the stdin bytes the fake saw");
    }

    /// A PATH with `extra` in front of the fixture's own entries.
    fn path_prepended(&mut self, extra: &str) {
        self.path_value = format!("{extra}{}", self.path_value);
    }

    fn path_append(&mut self, extra: &str) {
        self.path_value.push_str(extra);
    }
}

// ---- the stdin write ------------------------------------------------------------------------

/// Whether a stdin write error is the benign race with a wrapper that ends without
/// reading its stdin: a broken pipe is benign only once the wrapper has ended (every
/// silent-exit path of the wrapper skips stdin). A broken pipe while it still runs, and
/// every other write error, is a real failure - the same case `src/forge/transport.rs`
/// tolerates when `gh` exits before reading the body it rejects.
fn stdin_write_error_tolerated(err: &io::Error, wrapper_ended: bool) -> bool {
    err.kind() == io::ErrorKind::BrokenPipe && wrapper_ended
}

/// Whether the wrapper ends within a short grace. The kernel closes a wrapper's stdin
/// before `try_wait` answers (the fd close happens inside the exit, before the child
/// turns waitable), so a broken pipe can arrive while the wrapper is still counted as
/// running. A wrapper that still runs after the grace closed its stdin while alive,
/// which this suite treats as a real failure; the exiting thread always finishes its
/// exit within a scheduler quantum, so 100 ms is far beyond the race.
fn wrapper_ends_within_grace(child: &mut Child) -> bool {
    for _ in 0..100 {
        if child.try_wait().expect("the wrapper state").is_some() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    false
}

// The tolerated branch is exactly the race this suite can hit: a broken pipe after the
// wrapper has ended without reading stdin. A broken pipe while it still runs, and any
// other write error, stays a failure.
#[test]
fn only_a_broken_pipe_after_the_wrapper_ended_is_tolerated() {
    let broken_pipe = io::Error::from(io::ErrorKind::BrokenPipe);
    let denied = io::Error::from(io::ErrorKind::PermissionDenied);
    assert!(
        stdin_write_error_tolerated(&broken_pipe, true),
        "the race this suite hits: the wrapper ended without reading stdin"
    );
    assert!(
        !stdin_write_error_tolerated(&broken_pipe, false),
        "a broken pipe while the wrapper still runs is a real failure"
    );
    assert!(
        !stdin_write_error_tolerated(&denied, true),
        "any other write error is a real failure"
    );
    assert!(
        !stdin_write_error_tolerated(&denied, false),
        "any other write error is a real failure"
    );
}

// ---- the lookup chain -----------------------------------------------------------------------

#[test]
fn rust_is_preferred_with_stdin_argv_and_cwd_passed_through() {
    let f = fixture();
    f.rust();
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"out-rust".as_slice(), b"".as_slice())
    );
    f.assert_called_once("rust");
}

#[test]
fn a_failing_rust_keeps_its_exit_code_and_go_is_not_run_as_well() {
    let f = fixture();
    f.rust_with(3, 0o755);
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (3, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn rust_through_a_symlink_like_the_installed_link() {
    let f = fixture();
    let target = f
        .home
        .join(".moai-cli")
        .join("versions")
        .join("v1")
        .join("bin")
        .join("moai-cli");
    fake(&target, "rust", 0, 0o755);
    let link = f.home.join(".moai-cli").join("path").join("moai-cli");
    fs::create_dir_all(link.parent().expect("link parent")).expect("link parent");
    make_symlink(&target, &link);
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

// SPEC-20261121-go-path-removal: the wrapper has no Go fallback any more. Where nothing of
// the Rust build is found it exits 0 silently, and `go/bin/moai.old` is never started.
#[test]
fn a_non_executable_rust_exits_0_silently_and_go_is_not_run() {
    let f = fixture();
    f.rust_with(0, 0o644);
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn without_rust_go_is_not_run() {
    let f = fixture();
    let go = f.home.join("go").join("bin").join("moai.old");
    fake(&go, "go", 5, 0o755);
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

// #2503 (audit N1 on PR #2482): `-x` is true for a searchable directory, so a directory at
// either path used to reach `exec` and end with 126 instead of falling through.
#[test]
fn a_directory_at_the_rust_path_exits_0_silently() {
    let f = fixture();
    fs::create_dir_all(f.home.join(".moai-cli").join("path").join("moai-cli")).expect("dir");
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn a_link_to_a_directory_at_the_rust_path_exits_0_silently() {
    let f = fixture();
    let target = f.home.join(".moai-cli").join("versions").join("v1");
    fs::create_dir_all(&target).expect("target dir");
    let link = f.home.join(".moai-cli").join("path").join("moai-cli");
    fs::create_dir_all(link.parent().expect("link parent")).expect("link parent");
    make_symlink(&target, &link);
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn directories_at_both_paths_exit_0_silently() {
    let f = fixture();
    fs::create_dir_all(f.home.join(".moai-cli").join("path").join("moai-cli")).expect("dir");
    fs::create_dir_all(f.home.join("go").join("bin").join("moai.old")).expect("go dir");
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn nothing_installed_exits_0_silently_and_never_uses_path() {
    let f = fixture();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

// The silent exits never read stdin (the script only hands stdin through to an exec'd
// process), so the write can race the wrapper's end and meet a broken pipe - the flake
// the Linux release CI hit. A payload larger than every pipe buffer (16 KiB on macOS,
// 64 KiB on Linux) pins the race: the write must wait on a reader, and the wrapper
// never becomes one.
#[test]
fn a_big_stdin_write_survives_a_wrapper_that_ends_without_reading_it() {
    let f = fixture();
    let big = vec![b'x'; 128 * 1024];
    let (code, out, err) = f.run_wrapper_with_stdin(&big);
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

// #2871 U3c: the layout after `home-install-apply` moved the install to ~/.moai.
#[test]
fn after_the_move_the_moved_cli_renders() {
    let f = fixture();
    f.moved();
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn after_the_move_the_installed_link_renders() {
    let f = fixture();
    let target = f
        .home
        .join(".moai")
        .join("versions")
        .join("v1")
        .join("bin")
        .join("moai-cli");
    fake(&target, "rust", 0, 0o755);
    let link = f.home.join(".moai").join("path").join("moai-cli");
    fs::create_dir_all(link.parent().expect("link parent")).expect("link parent");
    make_symlink(&target, &link);
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn the_moved_cli_wins_when_both_layouts_exist() {
    let f = fixture();
    f.rust();
    f.moved_with("moved", 0, 0o755);
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-moved".as_slice()));
    f.assert_called_once("moved");
}

#[test]
fn a_directory_at_the_moved_path_falls_back_to_the_old_layout() {
    let f = fixture();
    fs::create_dir_all(f.home.join(".moai").join("path").join("moai-cli")).expect("dir");
    f.rust();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn a_non_executable_moved_cli_falls_back_to_the_old_layout() {
    let f = fixture();
    f.moved_with("moved", 0, 0o644);
    f.rust();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn a_failing_moved_cli_keeps_its_exit_code_and_nothing_else_runs() {
    let f = fixture();
    // The failing moved fake keeps the recorded name `rust` (the Python original's default),
    // so the log and the stdout both say `rust` while the exit code is 4.
    f.moved_with("rust", 4, 0o755);
    f.rust();
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (4, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

// #3004 P6a: the link `path/moai` is tried before every `moai-cli` place.
#[test]
fn the_moved_moai_link_renders_and_wins_over_the_moai_cli_places() {
    let f = fixture();
    f.moai_moved_link("moai-moved");
    f.moved();
    f.rust();
    f.path_cli();
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-moai-moved".as_slice()));
    f.assert_called_once("moai-moved");
}

#[test]
fn the_old_layout_moai_link_renders_and_wins_over_its_moai_cli() {
    let f = fixture();
    f.moai_old_link("moai-old");
    f.rust();
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-moai-old".as_slice()));
    f.assert_called_once("moai-old");
}

#[test]
fn the_moved_moai_link_wins_over_the_old_layout_moai_link() {
    let f = fixture();
    f.moai_old_link("moai-old");
    f.moai_moved_link("moai-moved");
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-moai-moved".as_slice()));
    f.assert_called_once("moai-moved");
}

#[test]
fn a_plain_file_named_moai_is_never_run_it_may_be_an_old_go_shim() {
    let f = fixture();
    fake(
        &f.home.join(".moai").join("path").join("moai"),
        "shim",
        0,
        0o755,
    );
    fake(
        &f.home.join(".moai-cli").join("path").join("moai"),
        "shim",
        0,
        0o755,
    );
    f.rust();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn a_plain_moai_file_alone_exits_0_silently() {
    let f = fixture();
    fake(
        &f.home.join(".moai").join("path").join("moai"),
        "shim",
        0,
        0o755,
    );
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn a_non_executable_moai_link_falls_through() {
    let f = fixture();
    f.moai_link(&[".moai", "path", "moai"], "moai-moved", 0, 0o644);
    f.moved();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn a_moai_link_to_a_directory_falls_through() {
    let f = fixture();
    let target = f.home.join(".moai").join("versions").join("v1");
    fs::create_dir_all(&target).expect("target dir");
    let link = f.home.join(".moai").join("path").join("moai");
    fs::create_dir_all(link.parent().expect("link parent")).expect("link parent");
    make_symlink(&target, &link);
    f.moved();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn a_failing_moai_link_keeps_its_exit_code_and_nothing_else_runs() {
    let f = fixture();
    f.moai_link(&[".moai", "path", "moai"], "moai-moved", 6, 0o755);
    f.moved();
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (6, b"out-moai-moved".as_slice()));
    f.assert_called_once("moai-moved");
}

#[test]
fn the_decoy_moai_on_path_is_still_never_run() {
    let f = fixture();
    f.moai_moved_link("moai-moved");
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-moai-moved".as_slice()));
    assert!(
        !f.calls().iter().any(|c| c[0] == "decoy-moai"),
        "the Go name was looked up on PATH: {:?}",
        f.calls()
    );
}

// The name `moai-cli` on PATH is the last place; the Go name `moai` is never looked up.
#[test]
fn moai_cli_on_path_renders_when_no_home_layout_has_it() {
    let f = fixture();
    f.path_cli();
    f.go();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-pathcli".as_slice()));
    f.assert_called_once("pathcli");
}

#[test]
fn a_home_layout_wins_over_moai_cli_on_path() {
    let f = fixture();
    f.path_cli();
    f.moved();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn the_old_layout_wins_over_moai_cli_on_path() {
    let f = fixture();
    f.path_cli();
    f.rust();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn a_non_executable_moai_cli_on_path_exits_0_silently() {
    let f = fixture();
    f.path_cli_with(0, 0o644);
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

// #3008 audit B1: with `.` or an empty entry in PATH, `command -v moai-cli` answers the bare
// name, and the status line runs with the project folder as its cwd. A file named moai-cli
// that sits there must never be executed.
#[test]
fn a_dot_in_path_never_runs_a_file_from_the_current_folder() {
    let mut f = fixture();
    fake(&f.cwd.join("moai-cli"), "planted", 0, 0o755);
    f.path_prepended(".:");
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn an_empty_path_entry_never_runs_a_file_from_the_current_folder() {
    let mut f = fixture();
    fake(&f.cwd.join("moai-cli"), "planted", 0, 0o755);
    f.path_prepended(":");
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn a_trailing_empty_path_entry_never_runs_a_file_from_the_current_folder() {
    let mut f = fixture();
    fake(&f.cwd.join("moai-cli"), "planted", 0, 0o755);
    f.path_append(":");
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn a_real_moai_cli_before_a_dot_entry_in_path_still_wins() {
    let mut f = fixture();
    fake(&f.cwd.join("moai-cli"), "planted", 0, 0o755);
    f.path_append(":.");
    f.path_cli();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-pathcli".as_slice()));
    f.assert_called_once("pathcli");
}

#[test]
fn a_directory_named_moai_cli_on_path_exits_0_silently() {
    let f = fixture();
    fs::create_dir(f.pathbin.join("moai-cli")).expect("dir");
    f.go();
    let (code, out, err) = f.run_wrapper();
    assert_eq!(
        (code, out.as_slice(), err.as_slice()),
        (0, b"".as_slice(), b"".as_slice())
    );
    assert!(f.calls().is_empty());
}

#[test]
fn the_go_env_file_is_never_sourced() {
    // The Go wrapper sourced ~/.moai/.env.glm; the design drops it (no credentials in a render).
    let f = fixture();
    let env_file = f.home.join(".moai").join(".env.glm");
    fs::create_dir(env_file.parent().expect("env parent")).expect("env parent");
    fs::write(&env_file, "printf \"sourced|x|x\\n\" >> \"$FAKE_LOG\"\n").expect("env file");
    f.rust();
    let (code, out, _) = f.run_wrapper();
    assert_eq!((code, out.as_slice()), (0, b"out-rust".as_slice()));
    f.assert_called_once("rust");
}

#[test]
fn the_wrapper_is_an_executable_bash_script_that_parses() {
    let path = wrapper();
    #[cfg(unix)]
    let runs_itself = {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path)
            .expect("wrapper metadata")
            .permissions()
            .mode();
        mode & 0o100 != 0
    };
    #[cfg(windows)]
    let runs_itself = path.is_file();
    assert!(runs_itself, "the settings command runs the file itself");
    let head = fs::read(&path).expect("wrapper bytes");
    assert!(head.starts_with(b"#!/bin/bash\n"), "the shebang");
    let parsed = Command::new("/bin/bash")
        .arg("-n")
        .arg(&path)
        .clean_env()
        .output()
        .expect("bash -n runs");
    assert_eq!(
        parsed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&parsed.stderr)
    );
    assert!(parsed.stderr.is_empty());
}

#[test]
fn only_moai_cli_is_looked_up_on_path_no_sourced_env_and_no_temporary_file() {
    let text = fs::read_to_string(wrapper()).expect("wrapper text");
    let body: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    let body = body.join("\n");
    assert_eq!(command_v_names(&body), ["moai-cli"]);
    assert!(!body.contains("which "));
    assert!(
        !has_source_or_dot_command(&body),
        "the Go .env.glm source is dropped (design section 4.1)"
    );
    assert!(!body.contains("mktemp"));
    assert_eq!(
        exec_statusline_forms(&body),
        ["exec \"$MOAI_CLI\" statusline"]
    );
}

/// Every `command -v <name>` the body names.
fn command_v_names(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = body[from..].find("command -v ") {
        let rest = &body[from + at + "command -v ".len()..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if !name.is_empty() {
            out.push(name);
        }
        from += at + "command -v ".len();
    }
    out
}

/// Whether the body runs `source x` or `. x` (start-of-line or after whitespace only).
fn has_source_or_dot_command(body: &str) -> bool {
    let chars: Vec<char> = body.chars().collect();
    for i in 0..chars.len() {
        if i != 0 && !chars[i - 1].is_whitespace() {
            continue;
        }
        let starts_source = chars[i..].starts_with(&['s', 'o', 'u', 'r', 'c', 'e'])
            && chars.get(i + 6).is_some_and(|c| c.is_whitespace());
        let starts_dot = chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_whitespace());
        if starts_source || starts_dot {
            return true;
        }
    }
    false
}

/// Every `exec "$NAME" statusline` form the body holds.
fn exec_statusline_forms(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = body[from..].find("exec \"$") {
        let rest = &body[from + at..];
        let name: String = rest["exec \"$".len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        let form = format!("exec \"${name}\" statusline");
        if rest.starts_with(&form) {
            out.push(form);
        }
        from += at + "exec \"$".len();
    }
    out
}
