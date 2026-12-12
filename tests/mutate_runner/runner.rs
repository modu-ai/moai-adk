//! Rust port of `tools/mutate.py` (the Python mutation runner; SPEC-20261210-rust-mutate
//! REQ-1) as an in-process test-support library.
//!
//! The Python injected seams become parameters of [`run_target`] (`clock`,
//! `started`, `spawn`, `stop`), so the ported test modules hand fakes to the
//! runner exactly where the Python tests patched them. Refusal messages are
//! kept verbatim from the Python source: the ported tests assert on that text.
//! The Windows process handling ([`WindowsJob`], the reparse-checked open
//! paths) is stdlib-only kernel32 FFI because the crate carries no direct
//! windows-sys dependency; Windows behaviour is measured by the release run
//! (SPEC AC-4), here it only has to build. Python names keep their meaning
//! without the leading underscore (`_index_entries` → [`index_entries`]).

// Every test module that calls this library drives a POSIX `sh` fake cargo and is
// `#![cfg(unix)]`, so a Windows build compiles this file with no caller: the Windows half only
// has to build (the release run measures it, SPEC AC-4), and its public surface is not dead code.
#![cfg_attr(windows, allow(dead_code))]

use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// The child environment map (Python passed `dict(os.environ)`-style dicts).
pub type Env = HashMap<String, String>;

/// Python `Blocked` and `UnsafeProcess` (its subclass), plus the plain
/// exceptions Python let escape into an error report (OSError and friends).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A refusal; the string is the exact Python message text.
    Blocked(String),
    /// Python `UnsafeProcess`: cleanup could not prove the child tree stopped.
    UnsafeProcess(String),
    /// A Python OSError/other exception surfacing as an `error` report entry.
    Io(String),
}

impl Error {
    /// The message text Python raised with.
    pub fn message(&self) -> &str {
        match self {
            Error::Blocked(m) | Error::UnsafeProcess(m) | Error::Io(m) => m,
        }
    }

    /// True where Python's `except Blocked` caught it (`UnsafeProcess` is a `Blocked`).
    pub fn is_blocked(&self) -> bool {
        !matches!(self, Error::Io(_))
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e.to_string())
    }
}

impl From<std::ffi::NulError> for Error {
    fn from(e: std::ffi::NulError) -> Self {
        Error::Io(e.to_string())
    }
}

/// The snapshot root: a resolved path, or — for a gitlink child — a directory
/// fd duplicated from the parent traversal (Python passed the raw `int` fd).
#[derive(Clone, Debug)]
pub enum Root {
    Path(PathBuf),
    #[cfg(unix)]
    Fd(std::os::unix::io::RawFd),
}

/// One git child's captured output (the CompletedProcess fields the runner reads).
#[derive(Clone, Debug)]
pub struct GitOutput {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub returncode: i32,
}

/// The return code Python's subprocess would have reported (negated on a signal).
fn exit_code(status: &std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status
            .code()
            .or_else(|| status.signal().map(|s| -s))
            .unwrap_or(-1)
    }
    #[cfg(windows)]
    {
        status.code().unwrap_or(-1)
    }
}

/// Runs one git child with the runner's fixed argv prefix and the given
/// environment (Python `git(root, env, *args, check=True)`). A non-zero exit
/// is `Blocked("git <first-arg>: <stripped stderr>")` with the Python wording.
pub fn git(root: &Root, env: &Env, args: &[&str]) -> Result<GitOutput, Error> {
    let out = git_unchecked(root, env, args)?;
    if out.returncode != 0 {
        return Err(Error::Blocked(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(out)
}

/// Python `git(..., check=False)`; a spawn failure still surfaces as [`Error::Io`].
pub fn git_unchecked(root: &Root, env: &Env, args: &[&str]) -> Result<GitOutput, Error> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(moai_cli::program::resolve("git"));
    cmd.arg("--no-optional-locks")
        .args(["-c", "core.fsmonitor=false"])
        .args(["-c", "maintenance.auto=false"])
        .args(["-c", "gc.auto=0"])
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd.env_clear();
    for (k, v) in env {
        cmd.env(k, v);
    }
    match root {
        Root::Path(p) => {
            cmd.current_dir(p);
        }
        #[cfg(unix)]
        Root::Fd(fd) => {
            // Change cwd only in the forked git child: macOS cannot traverse
            // /dev/fd/N as a directory, unlike Linux (mutate.py `git()`).
            use std::os::unix::process::CommandExt;
            let fd = *fd;
            unsafe {
                cmd.pre_exec(move || {
                    if libc::fchdir(fd) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
    }
    let out = cmd.output()?;
    Ok(GitOutput {
        returncode: exit_code(&out.status),
        stdout: out.stdout,
        stderr: out.stderr,
    })
}

/// Python `digest`: hex sha256 of `data`.
pub fn digest(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(data);
    format!("{:x}", hash.finalize())
}

/// Hex sha1 of `data`. The runner computes git blob oids in the default
/// `sha1` object format (Python `hashlib.new(algorithm)`), and the crate
/// carries no sha1 crate, so the digest is implemented here; the smoke tests
/// pin it against `git hash-object`.
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => (d ^ (b & (c ^ d)), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (d & (b | c)), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *slot = slot.wrapping_add(v);
        }
    }
    let mut out = String::with_capacity(40);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

/// Python `os.fsdecode` for the runner's paths. Python round-trips arbitrary
/// bytes through surrogateescape; the runner and its fixtures use UTF-8 names,
/// so non-UTF-8 bytes decode lossily here.
/// @cc:careful a non-UTF-8 tracked name would not round-trip byte-exactly.
pub fn fsdecode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Python `bytes.rstrip(b"\n")`.
fn trim_trailing_newlines(bytes: &[u8]) -> &[u8] {
    let mut end = bytes.len();
    while end > 0 && bytes[end - 1] == b'\n' {
        end -= 1;
    }
    &bytes[..end]
}

/// Python `bytes.islower()` on a git ls-files tag: at least one lowercase
/// ASCII letter and no uppercase one.
fn bytes_islower(tag: &[u8]) -> bool {
    tag.iter().any(u8::is_ascii_lowercase) && tag.iter().all(|b| !b.is_ascii_uppercase())
}

/// Python `bytes.splitlines(keepends=True)`.
fn splitlines_keepends(data: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < data.len() {
        let keep = match data[i] {
            b'\n' => 1,
            b'\r' if data.get(i + 1) == Some(&b'\n') => 2,
            b'\r' | 0x0b | 0x0c | 0x1c | 0x1d | 0x1e => 1,
            _ => {
                i += 1;
                continue;
            }
        };
        out.push(&data[start..i + keep]);
        i += keep;
        start = i;
    }
    if start < data.len() {
        out.push(&data[start..]);
    }
    out
}

/// Python `data.count(old)`: overlapping-free substring count.
fn count_sub(data: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return data.len() + 1;
    }
    data.windows(needle.len()).filter(|w| *w == needle).count()
}

/// Python `Path.anchor` + `relative_to(anchor)` for the absolute git metadata
/// paths: the root prefix, and the rest joined with `/`.
fn split_anchor(path: &Path) -> (PathBuf, String) {
    let mut components = path.components();
    let mut anchor = PathBuf::new();
    if let Some(c) = components.next() {
        anchor.push(c.as_os_str());
    }
    let rest: Vec<String> = components
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (anchor, rest.join("/"))
}

/// 32 hex characters naming a fresh retained artifact (Python
/// `uuid.uuid4().hex`): OS randomness where the standard library gives it,
/// otherwise a folded clock/pid/counter value. Only uniqueness is contracted.
fn unique_hex() -> String {
    #[cfg(unix)]
    if let Some(hex) = random_hex_from_os() {
        return hex;
    }
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let mut mixed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        ^ ((std::process::id() as u64) << 32)
        ^ (COUNTER.fetch_add(1, Ordering::Relaxed) as u64).rotate_left(17);
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        mixed = mixed.rotate_left(29).wrapping_add(0x9E37_79B9_7F4A_7C15);
        for (i, slot) in chunk.iter_mut().enumerate() {
            *slot = (mixed >> (i * 8)) as u8;
        }
    }
    let mut out = String::with_capacity(32);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[cfg(unix)]
fn random_hex_from_os() -> Option<String> {
    use std::io::Read;
    let mut file = std::fs::File::open("/dev/urandom").ok()?;
    let mut bytes = [0u8; 16];
    file.read_exact(&mut bytes).ok()?;
    let mut out = String::with_capacity(32);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    Some(out)
}

/// One `git ls-files --stage -v` entry (Python `_index_entries` values).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    pub tag: String,
    pub mode: String,
    pub oid: String,
}

/// Tracked index entries by path, in path order (Python dict compared by content).
pub type IndexEntries = BTreeMap<String, IndexEntry>;

/// Parses `git ls-files --stage -v -z` output (Python `_index_entries`).
pub fn index_entries(raw: &[u8]) -> Result<IndexEntries, Error> {
    let mut entries = IndexEntries::new();
    for row in raw.split(|b| *b == 0) {
        if row.is_empty() {
            continue;
        }
        let tab = row
            .iter()
            .position(|b| *b == b'\t')
            .ok_or_else(|| Error::Io("malformed ls-files row".into()))?;
        let (meta, name) = row.split_at(tab);
        let name = fsdecode(&name[1..]);
        let fields: Vec<&[u8]> = meta.split(|b| *b == b' ').collect();
        if fields.len() != 4 {
            return Err(Error::Io("malformed ls-files row".into()));
        }
        if entries.contains_key(&name) || fields[3] != b"0" {
            return Err(Error::Blocked(
                "source index must contain only stage-zero entries".into(),
            ));
        }
        entries.insert(
            name,
            IndexEntry {
                tag: fsdecode(fields[0]),
                mode: fsdecode(fields[1]),
                oid: fsdecode(fields[2]),
            },
        );
    }
    Ok(entries)
}

/// Python `_relative_parts`: the `/`-separated parts of a safe relative path.
pub fn relative_parts(relative: &str) -> Result<Vec<String>, Error> {
    if relative.is_empty()
        || relative.contains('\\')
        || relative.contains('\0')
        || relative.starts_with('/')
        || relative
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
    {
        return Err(Error::Blocked(
            "tracked path must be relative without traversal".into(),
        ));
    }
    Ok(relative.split('/').map(str::to_string).collect())
}

/// A directory fd opened through [`posix_parent`], closed on drop.
#[cfg(unix)]
pub(crate) struct PosixDir {
    fd: std::os::unix::io::RawFd,
}

#[cfg(unix)]
impl Drop for PosixDir {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

#[cfg(unix)]
fn open_dir_fd(path: &Path) -> std::io::Result<PosixDir> {
    let c = std::ffi::CString::new(path.as_os_str().to_string_lossy().as_bytes())?;
    let fd = unsafe {
        libc::open(
            c.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
        )
    };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(PosixDir { fd })
}

/// Python `_posix_parent`: pins the checked ancestors of `relative` against
/// replacement while a leaf under them is accessed. The guard owns the deepest
/// pinned directory fd; `.leaf` is the final path part.
#[cfg(unix)]
struct PosixParent {
    _root: Option<PosixDir>,
    directory: PosixDir,
    leaf: String,
}

#[cfg(unix)]
fn posix_parent(root: &Root, relative: &str) -> Result<PosixParent, Error> {
    let parts = relative_parts(relative)?;
    let mut directory = match root {
        Root::Path(p) => open_dir_fd(p)?,
        Root::Fd(fd) => PosixDir {
            fd: unsafe { libc::dup(*fd) },
        },
    };
    if directory.fd < 0 {
        return Err(Error::Io(std::io::Error::last_os_error().to_string()));
    }
    let mut pinned: Option<PosixDir> = None;
    for part in &parts[..parts.len() - 1] {
        let c = std::ffi::CString::new(part.as_bytes())?;
        let child = unsafe {
            libc::openat(
                directory.fd,
                c.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
            )
        };
        if child < 0 {
            return Err(Error::Io(std::io::Error::last_os_error().to_string()));
        }
        pinned = Some(directory);
        directory = PosixDir { fd: child };
    }
    Ok(PosixParent {
        _root: pinned,
        directory,
        leaf: parts.last().unwrap().clone(),
    })
}

/// An opened mutation leaf: a POSIX fd or a Windows file handle wrapper with
/// the Python helpers read/write paths need (`fstat` mode, truncate/write).
pub struct RegularFile {
    #[cfg(unix)]
    fd: std::os::unix::io::RawFd,
    #[cfg(windows)]
    file: std::fs::File,
}

/// A `st_mode` or `S_IF*` value as `u32`. macOS and the BSDs declare `mode_t` as `u16`, so the
/// widening is needed there; Linux already declares it as `u32`, where `u32::from` would be a
/// conversion to the same type that clippy refuses and an `as` cast a useless cast. Each target
/// takes the form that is exact for its own `mode_t`, so no lint has to be turned off.
#[cfg(all(
    unix,
    any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "dragonfly"
    )
))]
fn mode_bits(mode: libc::mode_t) -> u32 {
    u32::from(mode)
}

#[cfg(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "dragonfly"
    ))
))]
fn mode_bits(mode: libc::mode_t) -> u32 {
    mode
}

#[cfg(unix)]
impl RegularFile {
    fn from_fd(fd: std::os::unix::io::RawFd) -> Self {
        RegularFile { fd }
    }

    fn fstat_mode(&self) -> Result<u32, Error> {
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        if unsafe { libc::fstat(self.fd, stat.as_mut_ptr()) } != 0 {
            return Err(Error::Io(std::io::Error::last_os_error().to_string()));
        }
        let stat = unsafe { stat.assume_init() };
        Ok(mode_bits(stat.st_mode) & 0o7777)
    }

    fn is_regular(&self) -> Result<bool, Error> {
        Ok(self.fstat_mode_raw()? & mode_bits(libc::S_IFMT) == mode_bits(libc::S_IFREG))
    }

    fn fstat_mode_raw(&self) -> Result<u32, Error> {
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        if unsafe { libc::fstat(self.fd, stat.as_mut_ptr()) } != 0 {
            return Err(Error::Io(std::io::Error::last_os_error().to_string()));
        }
        Ok(mode_bits(unsafe { stat.assume_init() }.st_mode))
    }

    fn read_all(&self) -> Result<Vec<u8>, Error> {
        use std::io::Read;
        let file: std::fs::File = unsafe { std::os::unix::io::FromRawFd::from_raw_fd(self.fd) };
        let mut owned = std::mem::ManuallyDrop::new(file);
        let mut data = Vec::new();
        owned.read_to_end(&mut data)?;
        Ok(data)
    }
}

#[cfg(unix)]
impl Drop for RegularFile {
    fn drop(&mut self) {
        unsafe {
            libc::close(self.fd);
        }
    }
}

#[cfg(windows)]
impl RegularFile {
    fn fstat_mode(&self) -> Result<u32, Error> {
        Ok(windows_imode(&self.file.metadata()?))
    }

    fn is_regular(&self) -> Result<bool, Error> {
        Ok(self.file.metadata()?.file_type().is_file())
    }

    fn read_all(&self) -> Result<Vec<u8>, Error> {
        use std::io::Read;
        let mut data = Vec::new();
        (&self.file).read_to_end(&mut data)?;
        Ok(data)
    }
}

/// Python `regular_fd`: traverse only directories and a regular leaf, without
/// following symlinks. `flags` carries the open flags (read or write).
pub fn regular_fd(root: &Root, relative: &str, flags: i32) -> Result<RegularFile, Error> {
    #[cfg(unix)]
    {
        let parent = posix_parent(root, relative)?;
        let c = std::ffi::CString::new(parent.leaf.as_bytes())?;
        let fd = unsafe {
            libc::openat(
                parent.directory.fd,
                c.as_ptr(),
                flags | libc::O_NOFOLLOW | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            return Err(Error::Io(std::io::Error::last_os_error().to_string()));
        }
        let file = RegularFile::from_fd(fd);
        if !file.is_regular()? {
            return Err(Error::Blocked(format!(
                "mutation path is not a regular file: {relative}"
            )));
        }
        Ok(file)
    }
    #[cfg(windows)]
    {
        let _ = flags;
        windows_regular_fd(root, relative, flags)
    }
}

/// Python `read_regular`: `(bytes, S_IMODE)` of a leaf reached without
/// following any symlink.
pub fn read_regular(root: &Root, relative: &str) -> Result<(Vec<u8>, u32), Error> {
    let file = regular_fd(root, relative, o_rdonly())?;
    let mode = file.fstat_mode()?;
    Ok((file.read_all()?, mode))
}

/// Python `write_regular`: truncate-and-write through a no-follow leaf open,
/// then pin the mode (POSIX `fchmod`; on Windows the mode may only be checked).
pub fn write_regular(root: &Root, relative: &str, data: &[u8], mode: u32) -> Result<(), Error> {
    use std::io::Write;
    let file = regular_fd(root, relative, o_wronly())?;
    #[cfg(unix)]
    {
        let handle: std::fs::File = unsafe { std::os::unix::io::FromRawFd::from_raw_fd(file.fd) };
        let mut owned = std::mem::ManuallyDrop::new(handle);
        owned.set_len(0)?;
        owned.write_all(data)?;
        owned.flush()?;
        if unsafe { libc::fchmod(file.fd, mode as libc::mode_t) } != 0 {
            return Err(Error::Io(std::io::Error::last_os_error().to_string()));
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let mut file = file;
        file.file.set_len(0)?;
        file.file.write_all(data)?;
        file.file.flush()?;
        let actual = windows_imode(&file.file.metadata()?);
        if actual != mode {
            return Err(Error::Blocked(
                "Windows file mode changed unexpectedly".into(),
            ));
        }
        Ok(())
    }
}

/// One rooted tracked entry read without following any parent or leaf symlink
/// (Python `_read_tracked_entry` triples as a Rust enum).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackedLeaf {
    File { mode: u32, content: Vec<u8> },
    Symlink { target: Vec<u8> },
    Directory { mode: u32 },
}

#[cfg(unix)]
fn read_tracked_entry_unix(root: &Root, relative: &str) -> Result<TrackedLeaf, Error> {
    let read_file = |fd: std::os::unix::io::RawFd| -> Result<TrackedLeaf, Error> {
        let file = RegularFile::from_fd(fd);
        let raw = file.fstat_mode_raw()?;
        if raw & mode_bits(libc::S_IFMT) != mode_bits(libc::S_IFREG) {
            return Err(Error::Blocked(format!(
                "tracked leaf is not regular: {relative}"
            )));
        }
        Ok(TrackedLeaf::File {
            mode: raw & 0o7777,
            content: file.read_all()?,
        })
    };
    let parent = posix_parent(root, relative).map_err(|e| {
        Error::Blocked(format!(
            "cannot safely read tracked entry {}: {}",
            relative,
            e.message()
        ))
    })?;
    let c = std::ffi::CString::new(parent.leaf.as_bytes())?;
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    if unsafe {
        libc::fstatat(
            parent.directory.fd,
            c.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(Error::Blocked(format!(
            "cannot safely read tracked entry {}: {}",
            relative,
            std::io::Error::last_os_error()
        )));
    }
    let info = unsafe { stat.assume_init() };
    let mode = mode_bits(info.st_mode) & 0o7777;
    let kind = mode_bits(info.st_mode) & mode_bits(libc::S_IFMT);
    if kind == mode_bits(libc::S_IFLNK) {
        let mut buf = vec![0u8; libc::PATH_MAX as usize];
        let len = unsafe {
            libc::readlinkat(
                parent.directory.fd,
                c.as_ptr(),
                buf.as_mut_ptr().cast(),
                buf.len(),
            )
        };
        if len < 0 {
            return Err(Error::Blocked(format!(
                "cannot safely read tracked entry {}: {}",
                relative,
                std::io::Error::last_os_error()
            )));
        }
        buf.truncate(len as usize);
        return Ok(TrackedLeaf::Symlink { target: buf });
    }
    if kind == mode_bits(libc::S_IFREG) {
        let fd = unsafe {
            libc::openat(
                parent.directory.fd,
                c.as_ptr(),
                libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK,
            )
        };
        if fd < 0 {
            return Err(Error::Blocked(format!(
                "cannot safely read tracked entry {}: {}",
                relative,
                std::io::Error::last_os_error()
            )));
        }
        return read_file(fd);
    }
    if kind == mode_bits(libc::S_IFDIR) {
        return Ok(TrackedLeaf::Directory { mode });
    }
    Err(Error::Blocked(format!(
        "tracked path is not a supported entry: {relative}"
    )))
}

/// Python `_read_tracked_entry`: one rooted entry, never following a parent or
/// a leaf symlink.
pub fn read_tracked_entry(root: &Root, relative: &str) -> Result<TrackedLeaf, Error> {
    #[cfg(unix)]
    {
        read_tracked_entry_unix(root, relative)
    }
    #[cfg(windows)]
    {
        read_tracked_entry_windows(root, relative)
    }
}

/// A gitlink child pinned for inspection (Python `_tracked_directory` yield).
pub enum GitlinkDir {
    #[cfg(unix)]
    Fd(PosixDir),
    #[cfg(windows)]
    Path(PathBuf),
}

impl GitlinkDir {
    /// The pinned child as a snapshot [`Root`] (a duplicated fd on POSIX).
    pub fn as_root(&self) -> Root {
        match self {
            #[cfg(unix)]
            GitlinkDir::Fd(dir) => Root::Fd(dir.fd),
            #[cfg(windows)]
            GitlinkDir::Path(p) => Root::Path(p.clone()),
        }
    }

    /// Python `os.listdir(child)`, sorted.
    pub fn listdir(&self) -> Result<Vec<String>, Error> {
        #[cfg(unix)]
        {
            // fdopendir takes ownership of its copy of the descriptor; dup so
            // the pin keeps its own fd.
            let dir = unsafe { libc::fdopendir(libc::dup(self_fd(self))) };
            if dir.is_null() {
                return Err(Error::Io(std::io::Error::last_os_error().to_string()));
            }
            let mut names = Vec::new();
            loop {
                let entry = unsafe { libc::readdir(dir) };
                if entry.is_null() {
                    break;
                }
                let entry = unsafe { &*entry };
                let name = unsafe { std::ffi::CStr::from_ptr(entry.d_name.as_ptr()) };
                // Python `os.listdir` never answers the `.` and `..` entries
                // that readdir does; an empty uninitialized gitlink must list
                // as empty.
                if matches!(name.to_bytes(), b"." | b"..") {
                    continue;
                }
                names.push(fsdecode(name.to_bytes()));
            }
            unsafe {
                libc::closedir(dir);
            }
            names.sort();
            Ok(names)
        }
        #[cfg(windows)]
        {
            let mut names: Vec<String> = std::fs::read_dir(match self {
                GitlinkDir::Path(p) => p,
            })?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
            names.sort();
            Ok(names)
        }
    }
}

#[cfg(unix)]
fn self_fd(dir: &GitlinkDir) -> std::os::unix::io::RawFd {
    match dir {
        GitlinkDir::Fd(d) => d.fd,
    }
}

/// Python `_tracked_directory`: keep the gitlink and all its parents pinned
/// while inspecting its state. On Windows the gitlink itself is treated as an
/// ancestor (`relative + "/.git"`), so the existing Windows reader pins and
/// checks it for reparse points as well.
pub fn tracked_directory(root: &Root, relative: &str) -> Result<GitlinkDir, Error> {
    #[cfg(unix)]
    {
        let inner = || -> Result<GitlinkDir, Error> {
            let parent = posix_parent(root, relative)?;
            let c = std::ffi::CString::new(parent.leaf.as_bytes())?;
            let fd = unsafe {
                libc::openat(
                    parent.directory.fd,
                    c.as_ptr(),
                    libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW,
                )
            };
            if fd < 0 {
                return Err(Error::Io(std::io::Error::last_os_error().to_string()));
            }
            Ok(GitlinkDir::Fd(PosixDir { fd }))
        };
        inner().map_err(|e| {
            Error::Blocked(format!(
                "cannot safely inspect gitlink {}: {}",
                relative,
                e.message()
            ))
        })
    }
    #[cfg(windows)]
    {
        windows_parent(root, &format!("{relative}/.git")).map(|guard| {
            GitlinkDir::Path(guard.leaf.parent().unwrap_or(Path::new("")).to_path_buf())
        })
    }
}

/// Python `_gitlink_snapshot`: an uninitialized child answers with its sorted
/// entry names; an initialized one answers with its own full snapshot. The
/// gitlink and its parents stay pinned for the whole inspection.
pub fn gitlink_snapshot(
    root: &Root,
    relative: &str,
    env: &Env,
    ancestors: &[RepoIdentity],
) -> Result<TrackedState, Error> {
    let child = tracked_directory(root, relative)?;
    let names = child.listdir()?;
    if !names.iter().any(|n| n == ".git") {
        // Never let git discover the parent repository from an uninitialized
        // directory, or overlook bytes planted in it.
        return Ok(TrackedState::Uninitialized(names));
    }
    let child_root = child.as_root();
    let kind = read_tracked_entry(&child_root, ".git")?;
    if !matches!(
        kind,
        TrackedLeaf::File { .. } | TrackedLeaf::Directory { .. }
    ) {
        return Err(Error::Blocked(format!(
            "gitlink metadata must not be a symlink: {relative}"
        )));
    }
    Ok(TrackedState::Initialized(source_snapshot(
        &child_root,
        env,
        ancestors,
    )?))
}

/// The comparable identity of one repository (Python's `(st_dev, st_ino)` pair).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RepoIdentity {
    #[cfg(unix)]
    DevIno(u64, u64),
    #[cfg(windows)]
    CanonicalPath(PathBuf),
}

#[cfg(unix)]
fn path_dev_ino(path: &Path) -> Result<RepoIdentity, Error> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path)?;
    Ok(RepoIdentity::DevIno(meta.dev(), meta.ino()))
}

#[cfg(unix)]
fn root_identity(root: &Root) -> Result<RepoIdentity, Error> {
    match root {
        Root::Path(p) => path_dev_ino(p),
        Root::Fd(fd) => {
            let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
            if unsafe { libc::fstat(*fd, stat.as_mut_ptr()) } != 0 {
                return Err(Error::Io(std::io::Error::last_os_error().to_string()));
            }
            let stat = unsafe { stat.assume_init() };
            // dev_t is i32 on darwin and u64 on Linux, so the st_dev cast is
            // load-bearing only on darwin; clippy's platform-dependent
            // unnecessary-cast complaint is silenced for this one statement.
            #[allow(clippy::unnecessary_cast)]
            Ok(RepoIdentity::DevIno(stat.st_dev as u64, stat.st_ino))
        }
    }
}

/// Python `_repository_identity`: git's own worktree root must be the checked
/// root itself (refused otherwise), and the git dir is identified by the same
/// kind of pair. The returned identity guards against recursive gitlink
/// repositories.
pub fn repository_identity(root: &Root, env: &Env) -> Result<RepoIdentity, Error> {
    let toplevel = fsdecode(trim_trailing_newlines(
        &git(root, env, &["rev-parse", "--show-toplevel"])?.stdout,
    ));
    let expected = root_identity(root)?;
    let found = path_dev_ino(Path::new(&toplevel))?;
    if expected != found {
        return Err(Error::Blocked(
            "gitlink must have its own actual Git worktree root".into(),
        ));
    }
    let git_dir = fsdecode(trim_trailing_newlines(
        &git(root, env, &["rev-parse", "--absolute-git-dir"])?.stdout,
    ));
    path_dev_ino(Path::new(&git_dir))
}

/// A tracked working-tree entry as the runner sees it (Python `_tracked_files`
/// tuples as a Rust enum; equality compares content, like Python dict equality).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackedEntry {
    /// `(kind, permissions, digest(data), oid)`
    File {
        mode: u32,
        digest: String,
        oid: String,
    },
    /// `(kind, os.fsdecode(target), oid)`
    Symlink { target: String, oid: String },
    /// `("gitlink", permissions, state)`
    Gitlink { mode: u32, state: TrackedState },
    /// `(kind, permissions)` for an unsupported entry kind.
    Unsupported { kind: String, mode: u32 },
}

/// The state of a gitlink child (Python's nested tuples).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrackedState {
    Initialized(SourceSnapshot),
    Uninitialized(Vec<String>),
}

/// The eight-part snapshot of Python `source_snapshot`, in field order;
/// equality is the `source_unchanged` verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    /// `rev-parse --verify HEAD^{commit}`
    pub head: String,
    /// raw `<git-dir>/index` bytes
    pub index: Vec<u8>,
    /// actual tracked entries, read without index shortcuts
    pub tracked: BTreeMap<String, TrackedEntry>,
    /// `status --porcelain=v1 --untracked-files=all --ignore-submodules=none`
    pub status: Vec<u8>,
    /// `show-ref` output (unchecked)
    pub show_ref: Vec<u8>,
    /// raw `<git-dir>/HEAD` bytes
    pub head_file: Vec<u8>,
    /// raw `ls-files --stage -v -z` output
    pub ls_files: Vec<u8>,
    /// `ls-tree -r -z --full-tree HEAD` output
    pub tree: Vec<u8>,
}

/// Python `source_snapshot`: the isolated HEAD-clone baseline of one
/// repository, its working tree and its gitlink children. Tracked entries are
/// read before git is asked about working-tree status, so an unsafe ancestor
/// aborts this snapshot without opening its descendants.
pub fn source_snapshot(
    root: &Root,
    env: &Env,
    ancestors: &[RepoIdentity],
) -> Result<SourceSnapshot, Error> {
    let identity = repository_identity(root, env)?;
    if ancestors.contains(&identity) {
        return Err(Error::Blocked(
            "recursive gitlink repository identity".into(),
        ));
    }
    let ancestors = {
        let mut v = ancestors.to_vec();
        v.push(identity);
        v
    };
    let head = fsdecode(
        git(root, env, &["rev-parse", "--verify", "HEAD^{commit}"])?
            .stdout
            .trim_ascii(),
    );
    let ls_files = git(root, env, &["ls-files", "--stage", "-v", "-z"])?.stdout;
    let entries = index_entries(&ls_files)?;
    let tracked = tracked_files_in(root, env, &entries, &ancestors)?;
    let mut raw_metadata = Vec::new();
    for name in ["index", "HEAD"] {
        let out = git(root, env, &["rev-parse", "--git-path", name])?.stdout;
        let path = PathBuf::from(fsdecode(trim_trailing_newlines(&out)));
        let (data, _) = if path.is_absolute() {
            let (anchor, rest) = split_anchor(&path);
            read_regular(&Root::Path(anchor), &rest)?
        } else {
            read_regular(root, &path.to_string_lossy())?
        };
        raw_metadata.push(data);
    }
    Ok(SourceSnapshot {
        head,
        index: raw_metadata.remove(0),
        tracked,
        status: git(
            root,
            env,
            &[
                "status",
                "--porcelain=v1",
                "--untracked-files=all",
                "--ignore-submodules=none",
            ],
        )?
        .stdout,
        show_ref: git_unchecked(root, env, &["show-ref"])?.stdout,
        head_file: raw_metadata.remove(0),
        ls_files,
        tree: git(root, env, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"])?.stdout,
    })
}

/// Python `require_clean_source`: index vs HEAD vs actual bytes, with hidden
/// index flags and dirty gitlink children refused by name.
pub fn require_clean_source(snapshot: &SourceSnapshot) -> Result<(), Error> {
    if !snapshot.status.is_empty() {
        return Err(Error::Blocked(
            "source index/worktree must be clean, including untracked files".into(),
        ));
    }
    let entries = index_entries(&snapshot.ls_files)?;
    let mut committed: BTreeMap<String, (String, String)> = BTreeMap::new();
    for row in snapshot.tree.split(|b| *b == 0) {
        if row.is_empty() {
            continue;
        }
        let tab = row
            .iter()
            .position(|b| *b == b'\t')
            .ok_or_else(|| Error::Io("malformed ls-tree row".into()))?;
        let (meta, name) = row.split_at(tab);
        let fields: Vec<&[u8]> = meta.split(|b| *b == b' ').collect();
        if fields.len() != 3 {
            return Err(Error::Io("malformed ls-tree row".into()));
        }
        committed.insert(
            fsdecode(&name[1..]),
            (fsdecode(fields[0]), fsdecode(fields[2])),
        );
    }
    if entries.keys().collect::<Vec<_>>() != committed.keys().collect::<Vec<_>>() {
        return Err(Error::Blocked("source index paths differ from HEAD".into()));
    }
    for (name, entry) in &entries {
        let tag = entry.tag.as_bytes();
        if bytes_islower(tag) || tag.eq_ignore_ascii_case(b"S") {
            return Err(Error::Blocked(format!(
                "source index has assume-unchanged/skip-worktree flags: {name}"
            )));
        }
        let committed_entry = committed
            .get(name)
            .ok_or_else(|| Error::Blocked(format!("source index differs from HEAD: {name}")))?;
        if (entry.mode.as_str(), entry.oid.as_str())
            != (committed_entry.0.as_str(), committed_entry.1.as_str())
        {
            return Err(Error::Blocked(format!(
                "source index differs from HEAD: {name}"
            )));
        }
        let actual = snapshot.tracked.get(name).ok_or_else(|| {
            Error::Blocked(format!("working tracked entry differs from HEAD: {name}"))
        })?;
        let matches = match actual {
            TrackedEntry::File { mode, oid, .. } => {
                let actual_mode = if mode_executable(*mode) {
                    "100755"
                } else {
                    "100644"
                };
                actual_mode == entry.mode && oid == &entry.oid
            }
            TrackedEntry::Symlink { target, oid: _ } => {
                entry.mode == "120000" && target == &entry.oid
            }
            TrackedEntry::Gitlink { state, .. } if entry.mode == "160000" => match state {
                TrackedState::Initialized(child) => {
                    require_clean_source(child)?;
                    child.head == entry.oid
                }
                TrackedState::Uninitialized(names) => names.is_empty(),
            },
            _ => false,
        };
        if !matches {
            return Err(Error::Blocked(format!(
                "working tracked entry differs from HEAD: {name}"
            )));
        }
    }
    Ok(())
}

/// True for a mode with the owner execute bit (Python `actual[1] & stat.S_IXUSR`).
fn mode_executable(mode: u32) -> bool {
    #[cfg(unix)]
    {
        mode & mode_bits(libc::S_IXUSR) != 0
    }
    #[cfg(windows)]
    {
        mode & 0o100 != 0
    }
}

/// The leaf-open flags the runner passes (Python `os.O_RDONLY`/`os.O_WRONLY`);
/// defined per platform because `libc` is a unix-only dependency of this crate.
#[cfg(unix)]
fn o_rdonly() -> i32 {
    libc::O_RDONLY
}
#[cfg(windows)]
fn o_rdonly() -> i32 {
    0
}

#[cfg(windows)]
fn windows_imode(meta: &std::fs::Metadata) -> u32 {
    // Approximation of stat.S_IMODE on Windows (Python saw 0o666/0o444):
    // std exposes only the read-only bit.
    if meta.permissions().readonly() {
        0o444
    } else {
        0o666
    }
}

// ---------------------------------------------------------------------------
// Windows: kernel32/ntdll surface via stdlib FFI. The crate carries no direct
// windows-sys dependency (only transitive ones, which a test crate cannot
// import), so the Job Object contract of mutate.py is declared here.
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub type Handle = *mut core::ffi::c_void;

#[cfg(windows)]
const INVALID_HANDLE: Handle = -1isize as Handle;

#[cfg(windows)]
fn last_error() -> std::io::Error {
    std::io::Error::from_raw_os_error(unsafe { GetLastError() } as i32)
}

#[cfg(windows)]
#[repr(C)]
struct JobBasicLimits {
    per_process_user_time_limit: i64,
    per_job_user_time_limit: i64,
    limit_flags: u32,
    minimum_working_set_size: usize,
    maximum_working_set_size: usize,
    active_process_limit: u32,
    affinity: usize,
    priority_class: u32,
    scheduling_class: u32,
}

#[cfg(windows)]
#[repr(C)]
struct JobIoCounters {
    read_operation_count: u64,
    write_operation_count: u64,
    other_operation_count: u64,
    read_transfer_count: u64,
    write_transfer_count: u64,
    other_transfer_count: u64,
}

#[cfg(windows)]
#[repr(C)]
struct JobExtendedLimits {
    basic: JobBasicLimits,
    io: JobIoCounters,
    process_memory_limit: usize,
    job_memory_limit: usize,
    peak_process_memory_used: usize,
    peak_job_memory_used: usize,
}

#[cfg(windows)]
#[repr(C)]
struct JobAccounting {
    total_user_time: i64,
    total_kernel_time: i64,
    this_period_total_user_time: i64,
    this_period_total_kernel_time: i64,
    total_page_fault_count: u32,
    total_processes: u32,
    active_processes: u32,
    total_terminated_processes: u32,
}

#[cfg(windows)]
#[repr(C)]
struct ThreadEntry {
    dw_size: u32,
    cnt_usage: u32,
    th32_thread_id: u32,
    th32_owner_process_id: u32,
    tp_base_pri: i32,
    tp_delta_pri: i32,
    dw_flags: u32,
}

#[cfg(windows)]
#[repr(C)]
struct AttributeTag {
    attributes: u32,
    tag: u32,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
    fn CreateJobObjectW(attrs: *mut core::ffi::c_void, name: *const u16) -> Handle;
    fn SetInformationJobObject(
        job: Handle,
        class: i32,
        info: *mut core::ffi::c_void,
        size: u32,
    ) -> i32;
    fn QueryInformationJobObject(
        job: Handle,
        class: i32,
        info: *mut core::ffi::c_void,
        size: u32,
        returned: *mut u32,
    ) -> i32;
    fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
    fn TerminateJobObject(job: Handle, code: u32) -> i32;
    fn TerminateProcess(process: Handle, code: u32) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> Handle;
    fn Thread32First(snapshot: Handle, entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(snapshot: Handle, entry: *mut ThreadEntry) -> i32;
    fn OpenThread(access: u32, inherit: i32, tid: u32) -> Handle;
    fn ResumeThread(thread: Handle) -> u32;
    fn GetProcessIdOfThread(thread: Handle) -> u32;
    fn CloseHandle(handle: Handle) -> i32;
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(process: Handle, code: *mut u32) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *mut core::ffi::c_void,
        disposition: u32,
        flags: u32,
        template: Handle,
    ) -> Handle;
    fn GetFileInformationByHandleEx(
        handle: Handle,
        class: i32,
        info: *mut core::ffi::c_void,
        size: u32,
    ) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn QueryPerformanceCounter(counter: *mut i64) -> i32;
}

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(core::iter::once(0))
        .collect()
}

#[cfg(windows)]
fn win_error(op: &str) -> Error {
    Error::UnsafeProcess(format!(
        "{op} failed; child tree not proven stopped: {}",
        last_error()
    ))
}

#[cfg(windows)]
fn win_io() -> Error {
    Error::Io(last_error().to_string())
}

/// Owns one kernel32 handle, closing it on drop (checked closes use
/// [`WindowsJob::close`] instead).
#[cfg(windows)]
struct OwnedHandle(Handle);

#[cfg(windows)]
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Python `_WindowsJob`: own the child tree even after cargo exits, without a
/// PID-based fallback. `Drop` intentionally does not close the handle — with
/// KILL_ON_JOB_CLOSE a dropped-but-live job would silently kill its tree;
/// Python leaked the handle the same way until the process exited.
/// @cc:careful Windows behaviour is release-run verified (SPEC AC-4), this
/// only has to build; the accounting poll and thread-ownership checks are the
/// ported contract.
#[cfg(windows)]
pub struct WindowsJob {
    handle: Handle,
    pub assigned: bool,
    failure: Option<String>,
    stopped: bool,
}

#[cfg(windows)]
impl WindowsJob {
    /// Creates the job with KILL_ON_JOB_CLOSE and no breakaway flags: all
    /// descendants must remain in this job.
    pub fn new() -> Result<WindowsJob, Error> {
        let handle = unsafe { CreateJobObjectW(core::ptr::null_mut(), core::ptr::null()) };
        if handle.is_null() {
            return Err(win_error("CreateJobObjectW"));
        }
        let mut job = WindowsJob {
            handle,
            assigned: false,
            failure: None,
            stopped: false,
        };
        let mut limits: JobExtendedLimits = unsafe { std::mem::zeroed() };
        limits.basic.limit_flags = 0x2000; // KILL_ON_JOB_CLOSE
        if unsafe {
            SetInformationJobObject(
                handle,
                9,
                &mut limits as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of::<JobExtendedLimits>() as u32,
            )
        } == 0
        {
            let err = win_error("SetInformationJobObject");
            job.close()?;
            return Err(err);
        }
        Ok(job)
    }

    fn close(&mut self) -> Result<(), Error> {
        if !self.handle.is_null() {
            if unsafe { CloseHandle(self.handle) } == 0 {
                return Err(win_error("CloseHandle(job)"));
            }
            self.handle = core::ptr::null_mut();
        }
        Ok(())
    }

    /// Python `assign_and_resume`: assign the CREATE_SUSPENDED child, then
    /// prove and resume exactly its primary thread. A refused assignment never
    /// resumes the process.
    pub fn assign_and_resume(&mut self, pid: u32, process: Handle) -> Result<(), Error> {
        // Nested jobs are supported when the host permits assignment.
        if unsafe { AssignProcessToJobObject(self.handle, process) } == 0 {
            return Err(win_error("AssignProcessToJobObject"));
        }
        self.assigned = true;
        let snapshot = unsafe { CreateToolhelp32Snapshot(0x00000004, 0) }; // SNAPTHREAD
        if snapshot == INVALID_HANDLE {
            return Err(win_error("CreateToolhelp32Snapshot"));
        }
        let outcome = (|| -> Result<(), Error> {
            let mut entry: ThreadEntry = unsafe { std::mem::zeroed() };
            entry.dw_size = std::mem::size_of::<ThreadEntry>() as u32;
            let mut found = unsafe { Thread32First(snapshot, &mut entry) } != 0;
            let mut owned = Vec::new();
            while found {
                if entry.th32_owner_process_id == pid {
                    owned.push(entry.th32_thread_id);
                }
                entry.dw_size = std::mem::size_of::<ThreadEntry>() as u32;
                found = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
            }
            if unsafe { GetLastError() } != 18 {
                // ERROR_NO_MORE_FILES
                return Err(win_error("Thread32 enumeration"));
            }
            // CREATE_SUSPENDED has not run any user code: exactly the primary
            // thread must exist. Refuse ambiguous ownership rather than guessing.
            if owned.len() != 1 {
                return Err(Error::UnsafeProcess(
                    "cannot identify the suspended owned primary thread".into(),
                ));
            }
            // QUERY_LIMITED_INFORMATION also allows ownership verification.
            let thread = unsafe { OpenThread(0x0002 | 0x0800, 0, owned[0]) };
            if thread.is_null() {
                return Err(win_error("OpenThread"));
            }
            let thread = OwnedHandle(thread);
            let outcome = (|| -> Result<(), Error> {
                if unsafe { GetProcessIdOfThread(thread.0) } != pid {
                    return Err(Error::UnsafeProcess(
                        "suspended thread ownership changed".into(),
                    ));
                }
                if unsafe { ResumeThread(thread.0) } != 1 {
                    return Err(Error::UnsafeProcess(
                        "owned primary thread did not have suspension count one".into(),
                    ));
                }
                Ok(())
            })();
            // Python's finally lets a close failure replace the body's result.
            if unsafe { CloseHandle(thread.0) } == 0 {
                return Err(win_error("CloseHandle(thread)"));
            }
            outcome
        })();
        if unsafe { CloseHandle(snapshot) } == 0 {
            return Err(win_error("CloseHandle(snapshot)"));
        }
        outcome
    }

    /// Python `_WindowsJob.quiesce` with an owned child (assigned, or a
    /// suspended process whose assignment failed).
    fn quiesce(&mut self, child: Option<&mut std::process::Child>) -> Result<(), Error> {
        use std::os::windows::io::AsRawHandle;
        if self.stopped {
            return Ok(());
        }
        if let Some(failure) = &self.failure {
            return Err(Error::UnsafeProcess(failure.clone()));
        }
        let mut failure: Option<String> = None;
        let terminated = (|| -> Result<(), Error> {
            if self.assigned {
                if unsafe { TerminateJobObject(self.handle, 1) } == 0 {
                    return Err(win_error("TerminateJobObject"));
                }
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                loop {
                    let mut accounting: JobAccounting = unsafe { std::mem::zeroed() };
                    if unsafe {
                        QueryInformationJobObject(
                            self.handle,
                            1,
                            &mut accounting as *mut _ as *mut core::ffi::c_void,
                            std::mem::size_of::<JobAccounting>() as u32,
                            core::ptr::null_mut(),
                        )
                    } == 0
                    {
                        return Err(win_error("QueryInformationJobObject"));
                    }
                    if accounting.active_processes == 0 {
                        break;
                    }
                    if std::time::Instant::now() >= deadline {
                        return Err(Error::UnsafeProcess(
                            "Windows job still has active children after termination".into(),
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Ok(())
            } else if let Some(child) = child.as_ref() {
                // Assignment failed while the sole owned process was suspended.
                let handle = child.as_raw_handle();
                if unsafe { TerminateProcess(handle, 1) } == 0 {
                    return Err(win_error("TerminateProcess(suspended child)"));
                }
                Ok(())
            } else {
                Ok(())
            }
        })();
        if let Err(e) = terminated {
            failure = Some(format!("child-tree termination failed: {}", e.message()));
        }
        if let Some(child) = child {
            let handle = child.as_raw_handle();
            if unsafe { WaitForSingleObject(handle, 10_000) } != 0 {
                failure = Some("child-tree termination failed: wait timed out".into());
            }
        }
        if let Err(e) = self.close() {
            failure = Some(e.message().to_string());
        }
        if let Some(failure) = failure {
            return Err(Error::UnsafeProcess(failure));
        }
        self.stopped = true;
        Ok(())
    }

    /// Python's outer-finally `windows_job.quiesce()` for a job created
    /// before a failed spawn: no process is owned, only the handle is closed.
    pub fn quiesce_unowned(mut self) -> Result<(), Error> {
        self.quiesce(None)?;
        Ok(())
    }
}

#[cfg(windows)]
fn path_dev_ino(path: &Path) -> Result<RepoIdentity, Error> {
    // Python compared (st_dev, st_ino) from os.stat; std exposes no stable
    // Windows file index, so the canonical path is the identity here.
    Ok(RepoIdentity::CanonicalPath(std::fs::canonicalize(path)?))
}

#[cfg(windows)]
fn root_identity(root: &Root) -> Result<RepoIdentity, Error> {
    match root {
        Root::Path(p) => path_dev_ino(p),
    }
}

/// Python `_windows_parent`: pin checked Windows ancestors against replacement
/// while accessing a leaf. `leaf` is the full path of the leaf to open.
#[cfg(windows)]
pub struct WindowsParent {
    handles: Vec<Handle>,
    pub leaf: PathBuf,
}

#[cfg(windows)]
impl Drop for WindowsParent {
    fn drop(&mut self) {
        for handle in self.handles.iter().rev() {
            unsafe {
                CloseHandle(*handle);
            }
        }
    }
}

// Omit FILE_SHARE_DELETE so a checked component cannot be renamed or replaced
// before the leaf has been read or opened.
#[cfg(windows)]
const WINDOWS_PARENT_OPEN_FLAGS: u32 = 0x02200000; // BACKUP_SEMANTICS | OPEN_REPARSE_POINT

#[cfg(windows)]
fn windows_parent(root: &Root, relative: &str) -> Result<WindowsParent, Error> {
    let parts = relative_parts(relative)?;
    let root_path = match root {
        Root::Path(p) => p.to_path_buf(),
    };
    let mut guard = WindowsParent {
        handles: Vec::new(),
        leaf: root_path.clone(),
    };
    let outcome = (|| -> Result<(), Error> {
        let mut path = root_path;
        for part in &parts[..parts.len() - 1] {
            path = path.join(part);
            let name = wide(&path);
            let handle = unsafe {
                CreateFileW(
                    name.as_ptr(),
                    0x80,
                    3,
                    core::ptr::null_mut(),
                    3,
                    WINDOWS_PARENT_OPEN_FLAGS,
                    core::ptr::null_mut(),
                )
            };
            if handle == INVALID_HANDLE {
                return Err(win_io());
            }
            guard.handles.push(handle);
            let mut tag: AttributeTag = unsafe { std::mem::zeroed() };
            if unsafe {
                GetFileInformationByHandleEx(
                    handle,
                    9,
                    &mut tag as *mut _ as *mut core::ffi::c_void,
                    std::mem::size_of::<AttributeTag>() as u32,
                )
            } == 0
            {
                return Err(win_io());
            }
            if tag.attributes & 0x400 != 0 || tag.attributes & 0x10 == 0 {
                return Err(Error::Blocked(format!(
                    "reparse point or non-directory tracked ancestor: {}",
                    path.display()
                )));
            }
        }
        guard.leaf = path.join(parts.last().unwrap());
        Ok(())
    })();
    // The guard drops on the error path, closing the pinned handles reversed.
    outcome?;
    Ok(guard)
}

/// Python `_windows_leaf_fd`: open a Windows leaf without following reparse
/// points or junctions, refusing anything that is not a regular file.
#[cfg(windows)]
fn windows_leaf_fd(path: &Path, flags: i32) -> Result<RegularFile, Error> {
    use std::os::windows::io::FromRawHandle;
    let access = if flags & o_wronly() != 0 {
        0x40000000
    } else {
        0x80000000
    };
    let name = wide(path);
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            access,
            7,
            core::ptr::null_mut(),
            3,
            0x00200000, // FILE_FLAG_OPEN_REPARSE_POINT
            core::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE {
        return Err(win_io());
    }
    // SAFETY: `handle` is the valid handle `CreateFileW` just returned and nothing else owns it.
    let file = unsafe { std::fs::File::from_raw_handle(handle) };
    let mut tag: AttributeTag = unsafe { std::mem::zeroed() };
    if unsafe {
        GetFileInformationByHandleEx(
            handle,
            9,
            &mut tag as *mut _ as *mut core::ffi::c_void,
            std::mem::size_of::<AttributeTag>() as u32,
        )
    } == 0
    {
        return Err(win_io());
    }
    if tag.attributes & (0x400 | 0x10) != 0 {
        return Err(Error::Blocked(
            "mutation leaf is a reparse point or directory".into(),
        ));
    }
    let file = RegularFile { file };
    if !file.is_regular()? {
        return Err(Error::Blocked("mutation leaf is not a regular file".into()));
    }
    Ok(file)
}

/// The leaf-open flags the runner passes (Python `os.O_WRONLY`), per platform.
#[cfg(unix)]
fn o_wronly() -> i32 {
    libc::O_WRONLY
}
#[cfg(windows)]
fn o_wronly() -> i32 {
    1
}

/// Python `windows_regular_fd`.
#[cfg(windows)]
pub fn windows_regular_fd(root: &Root, relative: &str, flags: i32) -> Result<RegularFile, Error> {
    let parent = windows_parent(root, relative)?;
    windows_leaf_fd(&parent.leaf, flags)
}

#[cfg(windows)]
fn read_tracked_entry_windows(root: &Root, relative: &str) -> Result<TrackedLeaf, Error> {
    let inner = || -> Result<TrackedLeaf, Error> {
        let parent = windows_parent(root, relative)?;
        let path = parent.leaf.clone();
        // lstat through the pinned parent: open the entry itself with
        // OPEN_REPARSE_POINT so a junction or symlink is seen, not followed.
        let name = wide(&path);
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                0x80,
                7,
                core::ptr::null_mut(),
                3,
                WINDOWS_PARENT_OPEN_FLAGS,
                core::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE {
            return Err(win_io());
        }
        let handle = OwnedHandle(handle);
        let mut tag: AttributeTag = unsafe { std::mem::zeroed() };
        if unsafe {
            GetFileInformationByHandleEx(
                handle.0,
                9,
                &mut tag as *mut _ as *mut core::ffi::c_void,
                std::mem::size_of::<AttributeTag>() as u32,
            )
        } == 0
        {
            return Err(win_io());
        }
        if tag.attributes & 0x400 != 0 {
            if tag.tag == 0xA000000C {
                // IO_REPARSE_TAG_SYMLINK
                let target = std::fs::read_link(&path)?;
                return Ok(TrackedLeaf::Symlink {
                    target: target.to_string_lossy().into_owned().into_bytes(),
                });
            }
            return Err(Error::Blocked(format!(
                "unsupported tracked reparse point: {relative}"
            )));
        }
        if tag.attributes & 0x10 != 0 {
            let meta = std::fs::metadata(&path)?;
            return Ok(TrackedLeaf::Directory {
                mode: windows_imode(&meta),
            });
        }
        let file = windows_leaf_fd(&path, 0)?;
        let mode = file.fstat_mode()?;
        Ok(TrackedLeaf::File {
            mode,
            content: file.read_all()?,
        })
    };
    inner().map_err(|e| {
        Error::Blocked(format!(
            "cannot safely read tracked entry {}: {}",
            relative,
            e.message()
        ))
    })
}

// ---------------------------------------------------------------------------
// Spawned children: the seam surface of run_target.
// ---------------------------------------------------------------------------

/// Python `subprocess.TimeoutExpired` (with its partial output) and OSError,
/// the two communicate failures `run_target` distinguishes.
#[derive(Clone, Debug)]
pub enum CommunicateFailure {
    Timeout { stdout: Vec<u8>, stderr: Vec<u8> },
    Io(String),
}

/// The spawn options `run_target` passes (Python `Popen` kwargs): piped
/// stdout/stderr always; the session/creation and stdin choices are the seams
/// the ported tests used (`start_new_session`, `creationflags`, `stdin=PIPE`).
pub struct SpawnOptions {
    pub argv: Vec<String>,
    pub cwd: PathBuf,
    pub env: Env,
    /// POSIX `start_new_session=True` (the child leads its own process group).
    pub new_session: bool,
    /// Windows `creationflags` (`CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP`).
    /// @cc:careful only the Windows default spawn reads it; a POSIX fake may
    /// ignore it, so the field is dead there until the Windows paths run.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub creation_flags: u32,
    /// Pipe the child's stdin instead of inheriting the runner's.
    pub stdin_piped: bool,
}

/// The process object `run_target` owns (Python's Popen/ProcessProxy duck
/// type as a trait). @cc:careful the cfg(windows) methods have permissive
/// defaults because the ported tests never inject a Windows fake: a fake's
/// `owned_job` default answers the exact "Windows child has no owned job"
/// refusal Python's `getattr(process, "_mutation_job", None)` produced.
pub trait SpawnedChild: std::any::Any {
    /// The duck-typing escape hatch of the Python process objects: a test's
    /// stop/started seam downcasts to its own fake to assert on its state.
    /// @cc:careful only the unix-only deadline module reads it, so the method
    /// is dead code on Windows builds.
    #[allow(dead_code)]
    fn as_any(&mut self) -> &mut dyn std::any::Any;

    /// The child pid (Python `process.pid`); the POSIX cleanup kills its group.
    fn pid(&self) -> u32;

    /// Python `communicate(timeout=...)`: `None` blocks; a timeout carries the
    /// partial output, an [`CommunicateFailure::Io`] the OSError text.
    fn communicate(
        &mut self,
        timeout: Option<f64>,
    ) -> Result<(Vec<u8>, Vec<u8>), CommunicateFailure>;

    /// Python `process.returncode` (`None` until a wait completed).
    fn exit_code(&self) -> Option<i32>;

    /// Reaps the child if it exited, answering whether it did. The POSIX
    /// cleanup reaps the runner's own leader before the group-wide KILL,
    /// because an unreaped zombie inside the group makes macOS answer EPERM.
    #[cfg(unix)]
    fn reap_if_exited(&mut self) -> bool {
        false
    }

    /// One newline-stripped stdout line, before any communicate (the READY
    /// handshake the ported deadline tests read in `started`).
    /// @cc:careful only the unix-only deadline module calls it, so the method
    /// is dead code on Windows builds.
    #[allow(dead_code)]
    fn read_stdout_line(&mut self) -> Option<String> {
        None
    }

    /// The process handle (Windows job assignment).
    #[cfg(windows)]
    fn raw_handle(&self) -> Handle {
        core::ptr::null_mut()
    }

    /// Python `process._mutation_job = job` (Windows only).
    #[cfg(windows)]
    fn attach_job(&mut self, _job: WindowsJob) {}

    /// Python `getattr(process, "_mutation_job", None)` (Windows only).
    #[cfg(windows)]
    fn owned_job(&mut self) -> Option<&mut WindowsJob> {
        None
    }

    /// Python `quiesce`'s Windows branch through the owned job.
    #[cfg(windows)]
    fn quiesce_owned(&mut self) -> Result<(), Error> {
        Err(Error::UnsafeProcess(
            "Windows child has no owned job; restoration refused".into(),
        ))
    }
}

/// Drained output buffers shared with the reader threads of a real child.
/// The join handles are `Option` because `JoinHandle::join` takes ownership.
struct Readers {
    stdout: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    stderr: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    handles: Option<[std::thread::JoinHandle<()>; 2]>,
}

/// The real child of [`default_spawn`]: piped stdout/stderr, raw wait handling
/// per platform, and the owned Windows job.
struct OsChild {
    /// The std handle of the child; only the Windows job paths read it, the
    /// POSIX cleanup signals the process group and polls `waitpid` directly.
    #[cfg_attr(not(windows), allow(dead_code))]
    child: std::process::Child,
    pid: u32,
    exit: Option<i32>,
    /// The stdout pipe as a BufReader: the READY handshake reads one line
    /// before any communicate, and its buffer must survive that read.
    stdout_pipe: Option<std::io::BufReader<std::process::ChildStdout>>,
    stderr_pipe: Option<std::io::BufReader<std::process::ChildStderr>>,
    readers: Option<Readers>,
    #[cfg(windows)]
    job: Option<WindowsJob>,
}

impl OsChild {
    /// One non-blocking poll of the child's exit; `Ok(true)` when reaped.
    fn poll_exit(&mut self) -> Result<bool, CommunicateFailure> {
        #[cfg(unix)]
        {
            if self.exit.is_some() {
                return Ok(true);
            }
            let mut status = 0;
            let rc = unsafe { libc::waitpid(self.pid as libc::pid_t, &mut status, libc::WNOHANG) };
            if rc == self.pid as libc::pid_t {
                self.exit = Some(status_code(status));
                Ok(true)
            } else if rc == 0 {
                Ok(false)
            } else {
                Err(CommunicateFailure::Io(
                    std::io::Error::last_os_error().to_string(),
                ))
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            if self.exit.is_some() {
                return Ok(true);
            }
            let handle = self.child.as_raw_handle();
            if unsafe { WaitForSingleObject(handle, 0) } == 0 {
                let mut code = 0u32;
                if unsafe { GetExitCodeProcess(handle, &mut code) } == 0 {
                    return Err(CommunicateFailure::Io(last_error().to_string()));
                }
                self.exit = Some(code as i32);
                Ok(true)
            } else {
                Ok(false)
            }
        }
    }

    /// Moves the pipes into reader threads (chatty children cannot deadlock a
    /// poll loop) and drains until exit or deadline.
    fn communicate(
        &mut self,
        timeout: Option<f64>,
    ) -> Result<(Vec<u8>, Vec<u8>), CommunicateFailure> {
        if self.readers.is_none() {
            let stdout_pipe = self.stdout_pipe.take();
            let stderr_pipe = self.stderr_pipe.take();
            let (stdout, stderr) = (
                std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
                std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            );
            let handles = Some([
                drain_pipe(stdout_pipe, stdout.clone()),
                drain_pipe(stderr_pipe, stderr.clone()),
            ]);
            self.readers = Some(Readers {
                stdout,
                stderr,
                handles,
            });
        }
        let (stdout_buf, stderr_buf) = {
            let readers = self.readers.as_ref().unwrap();
            (readers.stdout.clone(), readers.stderr.clone())
        };
        let deadline =
            timeout.map(|t| std::time::Instant::now() + std::time::Duration::from_secs_f64(t));
        loop {
            if self.poll_exit()? {
                break;
            }
            if deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                let stdout = stdout_buf.lock().map(|b| b.clone()).unwrap_or_default();
                let stderr = stderr_buf.lock().map(|b| b.clone()).unwrap_or_default();
                return Err(CommunicateFailure::Timeout { stdout, stderr });
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if let Some(readers) = self.readers.as_mut() {
            if let Some([out, err]) = readers.handles.take() {
                let _ = out.join();
                let _ = err.join();
            }
        }
        let stdout = stdout_buf.lock().map(|b| b.clone()).unwrap_or_default();
        let stderr = stderr_buf.lock().map(|b| b.clone()).unwrap_or_default();
        Ok((stdout, stderr))
    }
}

/// Reads one pipe to EOF into the shared buffer, so a chatty child cannot
/// deadlock the poll loop and a timeout still sees the partial output.
fn drain_pipe<R: std::io::Read + Send + 'static>(
    pipe: Option<R>,
    buffer: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let Some(mut pipe) = pipe else {
            return;
        };
        let mut scratch = [0u8; 8192];
        loop {
            match pipe.read(&mut scratch) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if let Ok(mut buf) = buffer.lock() {
                        buf.extend_from_slice(&scratch[..n]);
                    }
                }
            }
        }
    })
}

#[cfg(unix)]
fn status_code(status: i32) -> i32 {
    if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else if libc::WIFSIGNALED(status) {
        -libc::WTERMSIG(status)
    } else {
        -1
    }
}

impl SpawnedChild for OsChild {
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn pid(&self) -> u32 {
        self.pid
    }

    fn communicate(
        &mut self,
        timeout: Option<f64>,
    ) -> Result<(Vec<u8>, Vec<u8>), CommunicateFailure> {
        OsChild::communicate(self, timeout)
    }

    fn exit_code(&self) -> Option<i32> {
        self.exit
    }

    #[cfg(unix)]
    fn reap_if_exited(&mut self) -> bool {
        self.poll_exit().unwrap_or(false)
    }

    fn read_stdout_line(&mut self) -> Option<String> {
        use std::io::BufRead;
        let pipe = self.stdout_pipe.as_mut()?;
        let mut line = String::new();
        match pipe.read_line(&mut line) {
            Ok(0) => None,
            Ok(_) => Some(line.trim_end_matches(['\n', '\r']).to_string()),
            Err(_) => None,
        }
    }

    #[cfg(windows)]
    fn raw_handle(&self) -> Handle {
        use std::os::windows::io::AsRawHandle;
        self.child.as_raw_handle()
    }

    #[cfg(windows)]
    fn attach_job(&mut self, job: WindowsJob) {
        self.job = Some(job);
    }

    #[cfg(windows)]
    fn owned_job(&mut self) -> Option<&mut WindowsJob> {
        self.job.as_mut()
    }

    #[cfg(windows)]
    fn quiesce_owned(&mut self) -> Result<(), Error> {
        let OsChild { child, job, .. } = self;
        match job {
            None => Err(Error::UnsafeProcess(
                "Windows child has no owned job; restoration refused".into(),
            )),
            Some(job) => job.quiesce(Some(child)),
        }
    }
}

/// The real `spawn` seam (Python `subprocess.Popen`): piped stdout/stderr,
/// the environment replaced wholesale, and the process-group/job contract of
/// REQ-3 (`start_new_session` / `CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP`).
pub fn default_spawn(options: &SpawnOptions) -> Result<Box<dyn SpawnedChild>, Error> {
    use std::process::{Command, Stdio};
    let program = options
        .argv
        .first()
        .ok_or_else(|| Error::Io("missing argv".into()))?;
    let mut cmd = Command::new(program);
    cmd.args(&options.argv[1..])
        .current_dir(&options.cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if options.stdin_piped {
        cmd.stdin(Stdio::piped());
    }
    cmd.env_clear();
    for (k, v) in &options.env {
        cmd.env(k, v);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        if options.new_session {
            // A new process group, so cleanup kills only the runner's own tree.
            cmd.process_group(0);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(options.creation_flags);
    }
    let mut child = cmd.spawn()?;
    let pid = child.id();
    let stdout_pipe = child.stdout.take().map(std::io::BufReader::new);
    let stderr_pipe = child.stderr.take().map(std::io::BufReader::new);
    Ok(Box::new(OsChild {
        child,
        pid,
        exit: None,
        stdout_pipe,
        stderr_pipe,
        readers: None,
        #[cfg(windows)]
        job: None,
    }))
}

/// Python `quiesce` (the default `stop` seam): stop the runner's own child
/// tree before restoration; failure is explicitly unsafe. POSIX kills the
/// child's process group (SIGTERM, one grace period, SIGKILL) with SIGINT
/// masked for the duration; Windows quiesces the owned job.
pub fn quiesce(child: &mut dyn SpawnedChild, force: bool) -> Result<(), Error> {
    let _ = force; // Python ignored it on both platforms' group/job paths
    #[cfg(unix)]
    {
        let pid = child.pid();
        let mut reap = || child.reap_if_exited();
        quiesce_group(pid, &mut reap)
    }
    #[cfg(windows)]
    {
        child.quiesce_owned()
    }
}

/// Python `quiesce`'s POSIX branch: SIGTERM the child's process group, one
/// grace sleep, SIGKILL, with SIGINT deferred as Python did. A vanished group
/// ends the stop; every other error is raised (the caller records it as
/// unsafe). Only the runner's own group is signalled (REQ-3).
///
/// @cc:careful macOS `killpg` answers EPERM while any member of the group is
/// an unreaped zombie, so the runner reaps its own leader before the KILL
/// phase and retries the KILL briefly while launchd reaps the reparented
/// grandchildren. Python 3.13 tolerated only ProcessLookupError and would
/// fail-closed here; the contract (group-only kill, explicit unsafe when the
/// stop cannot be proven) is unchanged.
#[cfg(unix)]
pub fn quiesce_group(pid: u32, reap: &mut dyn FnMut() -> bool) -> Result<(), Error> {
    mask_sigint(|| {
        let pgid = pid as libc::pid_t;
        let rc = unsafe { libc::killpg(pgid, libc::SIGTERM) };
        if rc != 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::ESRCH) {
                return Ok(());
            }
            return Err(Error::Io(err.to_string()));
        }
        // A descendant can outlive its parent; do not wait only on the leader's PID.
        std::thread::sleep(std::time::Duration::from_millis(100));
        // Reap the runner's own leader: an unreaped zombie inside the group
        // makes macOS answer EPERM to the group-wide KILL.
        reap();
        let mut eperm_retries = 0;
        loop {
            let rc = unsafe { libc::killpg(pgid, libc::SIGKILL) };
            if rc == 0 {
                return Ok(());
            }
            let err = std::io::Error::last_os_error();
            match err.raw_os_error() {
                Some(libc::ESRCH) => return Ok(()),
                Some(libc::EPERM) if eperm_retries < 20 => {
                    // Zombie members launchd has not reaped yet; they are
                    // already dead, so keep trying briefly before reporting
                    // the tree as not proven stopped.
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    reap();
                    eperm_retries += 1;
                }
                _ => return Err(Error::Io(err.to_string())),
            }
        }
    })
}

/// Defers SIGINT for a cleanup sequence, restoring the previous mask after.
#[cfg(unix)]
fn mask_sigint<T>(body: impl FnOnce() -> T) -> T {
    unsafe {
        let mut mask: libc::sigset_t = std::mem::zeroed();
        let mut previous: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut mask);
        libc::sigaddset(&mut mask, libc::SIGINT);
        libc::pthread_sigmask(libc::SIG_BLOCK, &mask, &mut previous);
        let out = body();
        libc::pthread_sigmask(libc::SIG_SETMASK, &previous, std::ptr::null_mut());
        out
    }
}

/// Git blob oid of `data` in the repository's object format (Python
/// `hashlib.new(algorithm)` over `blob <len>\0` + `data`).
fn blob_oid(algorithm: &str, data: &[u8]) -> Result<String, Error> {
    let mut frame = format!("blob {}\0", data.len()).into_bytes();
    frame.extend_from_slice(data);
    Ok(match algorithm {
        "sha1" => sha1_hex(&frame),
        "sha256" => digest(&frame),
        other => {
            return Err(Error::Blocked(format!(
                "unsupported Git object format: {other}"
            )))
        }
    })
}

/// Python `_tracked_files`: the actual working-tree entries, independently of
/// git's index shortcuts. `entries` comes from `ls-files --stage -v -z`, the
/// ancestors carry the already-visited repository identities.
pub fn tracked_files_in(
    root: &Root,
    env: &Env,
    entries: &IndexEntries,
    ancestors: &[RepoIdentity],
) -> Result<BTreeMap<String, TrackedEntry>, Error> {
    let ancestors: Vec<RepoIdentity> = if ancestors.is_empty() {
        vec![repository_identity(root, env)?]
    } else {
        ancestors.to_vec()
    };
    let algorithm = fsdecode(
        git(root, env, &["rev-parse", "--show-object-format"])?
            .stdout
            .trim_ascii(),
    );
    if algorithm != "sha1" && algorithm != "sha256" {
        return Err(Error::Blocked(format!(
            "unsupported Git object format: {algorithm}"
        )));
    }
    let mut tracked = BTreeMap::new();
    for (name, entry) in entries {
        match read_tracked_entry(root, name)? {
            TrackedLeaf::File { mode, content } => {
                let oid = blob_oid(&algorithm, &content)?;
                tracked.insert(
                    name.clone(),
                    TrackedEntry::File {
                        mode,
                        digest: digest(&content),
                        oid,
                    },
                );
            }
            TrackedLeaf::Symlink { target } => {
                let oid = blob_oid(&algorithm, &target)?;
                tracked.insert(
                    name.clone(),
                    TrackedEntry::Symlink {
                        target: fsdecode(&target),
                        oid,
                    },
                );
            }
            TrackedLeaf::Directory { mode } if entry.mode == "160000" => {
                let state = gitlink_snapshot(root, name, env, &ancestors)?;
                tracked.insert(name.clone(), TrackedEntry::Gitlink { mode, state });
            }
            TrackedLeaf::Directory { mode } => {
                tracked.insert(
                    name.clone(),
                    TrackedEntry::Unsupported {
                        kind: "directory".into(),
                        mode,
                    },
                );
            }
        }
    }
    Ok(tracked)
}

/// Python `_tracked_files(workspace, env)`: snapshot with its own index read.
pub fn tracked_files(root: &Root, env: &Env) -> Result<BTreeMap<String, TrackedEntry>, Error> {
    let raw = git(root, env, &["ls-files", "--stage", "-v", "-z"])?.stdout;
    let entries = index_entries(&raw)?;
    tracked_files_in(root, env, &entries, &[])
}

/// One validated mutation (Python's `prepared` tuple).
#[derive(Debug)]
pub struct Prepared {
    /// The original mutation object from the spec.
    pub mutation: Value,
    /// The working file's original bytes.
    pub original: Vec<u8>,
    /// The file with `old` replaced by `new` on its one line.
    pub replacement: Vec<u8>,
    /// The working file's own mode (kept for the write-back; Python's
    /// execute loop also never read it, hence the `_source_mode` there).
    #[allow(dead_code)]
    pub source_mode: u32,
    /// One cargo argv per target selector, resolved like the Python runner's.
    pub commands: Vec<Vec<String>>,
}

/// Python's target-name rule: `[A-Za-z0-9_][A-Za-z0-9_.-]*` in full.
fn simple_target_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphanumeric() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

/// Python `bytes.rstrip(b"\r\n")`.
fn rstrip_crlf(line: &[u8]) -> &[u8] {
    let mut end = line.len();
    while end > 0 && (line[end - 1] == b'\r' || line[end - 1] == b'\n') {
        end -= 1;
    }
    &line[..end]
}

/// Python `validate`: the whole spec is checked against the source repository
/// before any target or scratch directory is created.
pub fn validate(spec: &Value, root: &Root, env: &Env) -> Result<(Vec<Prepared>, f64), Error> {
    let Some(obj) = spec.as_object() else {
        return Err(Error::Blocked("spec requires schema_version 1".into()));
    };
    if obj.get("schema_version").and_then(Value::as_i64) != Some(1) {
        return Err(Error::Blocked("spec requires schema_version 1".into()));
    }
    let timeout_value = obj
        .get("timeout_seconds")
        .cloned()
        .unwrap_or_else(|| json!(300));
    let timeout = match timeout_value.as_f64() {
        Some(t) => t,
        None => {
            return Err(Error::Blocked(
                "timeout_seconds must be positive and finite".into(),
            ))
        }
    };
    if !timeout.is_finite() || timeout <= 0.0 {
        return Err(Error::Blocked(
            "timeout_seconds must be positive and finite".into(),
        ));
    }
    let Some(mutations) = obj.get("mutations").and_then(Value::as_array) else {
        return Err(Error::Blocked("mutations must be a nonempty array".into()));
    };
    if mutations.is_empty() {
        return Err(Error::Blocked("mutations must be a nonempty array".into()));
    }
    let mut entries: HashMap<String, [String; 3]> = HashMap::new();
    for row in git(root, env, &["ls-files", "--stage", "-z"])?
        .stdout
        .split(|b| *b == 0)
    {
        if row.is_empty() {
            continue;
        }
        let tab = row
            .iter()
            .position(|b| *b == b'\t')
            .ok_or_else(|| Error::Io("malformed ls-files row".into()))?;
        let fields: Vec<&[u8]> = row[..tab].split(|b| *b == b' ').collect();
        if fields.len() != 3 {
            return Err(Error::Io("malformed ls-files row".into()));
        }
        entries.insert(
            fsdecode(&row[tab + 1..]),
            [
                fsdecode(fields[0]),
                fsdecode(fields[1]),
                fsdecode(fields[2]),
            ],
        );
    }
    let mut prepared = Vec::new();
    let mut identifiers = std::collections::HashSet::new();
    for mutation in mutations {
        let Some(m) = mutation.as_object() else {
            return Err(Error::Blocked("mutation must be an object".into()));
        };
        if !m
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.trim().is_empty() && identifiers.insert(id.to_string()))
        {
            return Err(Error::Blocked(
                "mutation ids must be nonempty and unique".into(),
            ));
        }
        let name = match m.get("file").and_then(Value::as_str) {
            Some(n)
                if !n.is_empty()
                    && !n.contains('\\')
                    && !n.contains('\0')
                    && !n.starts_with('/')
                    && !n.split('/').any(|p| p.is_empty() || p == "." || p == "..") =>
            {
                n
            }
            _ => {
                return Err(Error::Blocked(
                    "file must be a relative path without traversal".into(),
                ))
            }
        };
        let entry_ok = entries
            .get(name)
            .is_some_and(|e| (e[0] == "100644" || e[0] == "100755") && e[2] == "0");
        if !entry_ok {
            return Err(Error::Blocked(format!(
                "file must be a tracked regular file: {name}"
            )));
        }
        let (data, mode) = read_regular(root, name)?;
        let committed = git(root, env, &["show", &format!("HEAD:{name}")])?.stdout;
        if data != committed {
            return Err(Error::Blocked(format!(
                "working file differs from HEAD: {name}"
            )));
        }
        let old = m.get("old").and_then(Value::as_str);
        let new = m.get("new").and_then(Value::as_str);
        let (Some(old), Some(new)) = (old, new) else {
            return Err(Error::Blocked(
                "old/new must be distinct nonempty single lines".into(),
            ));
        };
        let single_line = [old, new]
            .iter()
            .all(|v| !v.is_empty() && !v.contains('\n') && !v.contains('\r') && !v.contains('\0'));
        if !single_line || old == new {
            return Err(Error::Blocked(
                "old/new must be distinct nonempty single lines".into(),
            ));
        }
        let stripped = old.trim_start();
        if stripped.starts_with("//") || stripped.starts_with('#') {
            return Err(Error::Blocked(
                "mutation must replace code, not comment/attribute lines".into(),
            ));
        }
        let lines = splitlines_keepends(&data);
        let matches: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| rstrip_crlf(line) == old.as_bytes())
            .map(|(i, _)| i)
            .collect();
        if count_sub(&data, old.as_bytes()) != 1 || matches.len() != 1 {
            return Err(Error::Blocked(format!(
                "old must occur uniquely as a complete line: {name}"
            )));
        }
        let Some(targets) = m.get("targets").and_then(Value::as_array) else {
            return Err(Error::Blocked("targets must be a nonempty array".into()));
        };
        if targets.is_empty() {
            return Err(Error::Blocked("targets must be a nonempty array".into()));
        }
        let mut commands = Vec::new();
        for target in targets {
            let Some(t) = target.as_object() else {
                return Err(Error::Blocked("invalid target selector".into()));
            };
            if t.keys()
                .any(|k| !matches!(k.as_str(), "kind" | "name" | "filter"))
            {
                return Err(Error::Blocked("invalid target selector".into()));
            }
            let kind = match t.get("kind").and_then(Value::as_str) {
                Some(k @ ("lib" | "bin" | "test" | "example" | "bench")) => k,
                _ => return Err(Error::Blocked("invalid target kind".into())),
            };
            // `shutil.which` resolves the cargo a test puts on PATH — an
            // extensionless shebang script on POSIX, a .bat shim on Windows —
            // so the fake is the one that runs (card C-910).
            let mut command = vec![
                moai_cli::program::resolve("cargo"),
                "test".into(),
                "--offline".into(),
                "--locked".into(),
                "--message-format=json".into(),
                format!("--{kind}"),
            ];
            if kind == "lib" {
                if t.contains_key("name") {
                    return Err(Error::Blocked("lib must not have a name".into()));
                }
            } else {
                let target_name = t.get("name").and_then(Value::as_str);
                if !target_name.is_some_and(simple_target_name) {
                    return Err(Error::Blocked(
                        "target name must be a simple literal".into(),
                    ));
                }
                command.push(target_name.unwrap().to_string());
            }
            if let Some(value) = t.get("filter") {
                let Some(value) = value.as_str() else {
                    return Err(Error::Blocked(
                        "filter must be nonempty and not an option".into(),
                    ));
                };
                if value.trim().is_empty() || value.starts_with('-') || value.contains('\0') {
                    return Err(Error::Blocked(
                        "filter must be nonempty and not an option".into(),
                    ));
                }
                command.push(value.to_string());
            }
            commands.push(command);
        }
        let at = matches[0];
        let ending = lines[at][old.len()..].to_vec();
        let mut replaced = lines;
        let mut newline = new.as_bytes().to_vec();
        newline.extend_from_slice(&ending);
        replaced[at] = &newline;
        let replacement: Vec<u8> = replaced.concat();
        prepared.push(Prepared {
            mutation: mutation.clone(),
            original: data,
            replacement,
            source_mode: mode,
            commands,
        });
    }
    Ok((prepared, timeout))
}

/// Python `_runtime_result`: separate Cargo build evidence from subsequent
/// stdout-only libtest output, and decide the row status from real counts.
pub fn runtime_result(row: &mut Value) {
    let argv: Vec<String> = row["argv"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default();
    let mut selectors: Vec<(&str, usize)> = Vec::new();
    for kind in ["lib", "bin", "test", "example", "bench"] {
        let selector = format!("--{kind}");
        if let Some(position) = argv.iter().position(|a| *a == selector) {
            selectors.push((kind, position));
        }
    }
    if selectors.len() != 1 {
        row["error"] = json!("target requires exactly one Cargo target selector");
        return;
    }
    let (kind, position) = selectors[0];
    let name: Option<String> = if kind != "lib" {
        if position + 1 >= argv.len() {
            row["error"] = json!("missing Cargo target name");
            return;
        }
        Some(argv[position + 1].clone())
    } else {
        None
    };
    let stdout = row["stdout"].as_str().unwrap_or_default().to_string();
    let lines: Vec<&str> = stdout.lines().collect();
    let mut builds: Vec<(usize, Option<bool>)> = Vec::new();
    let mut artifacts: Vec<(usize, Value)> = Vec::new();
    let mut malformed_build = false;
    for (position, line) in lines.iter().enumerate() {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if !message.is_object() {
            continue;
        }
        if message["reason"] == "build-finished" {
            let success = message.get("success").and_then(Value::as_bool);
            if success.is_none() {
                malformed_build = true;
            }
            builds.push((position, success));
        } else if message["reason"] == "compiler-artifact" {
            artifacts.push((position, message));
        }
    }
    if builds.iter().any(|(_, success)| *success == Some(false)) {
        row["build_success"] = json!(false);
        row["error"] = json!("Cargo reported an unsuccessful build");
        return;
    }
    if builds.is_empty() || malformed_build {
        row["error"] = json!("missing or invalid Cargo build-finished marker");
        return;
    }
    row["build_success"] = json!(true);
    let boundary = builds.last().unwrap().0;
    let mut selected = 0;
    for (position, artifact) in &artifacts {
        if *position >= boundary {
            continue;
        }
        let target = artifact.get("target").filter(|t| t.is_object());
        let profile = artifact.get("profile").filter(|p| p.is_object());
        let (Some(target), Some(profile)) = (target, profile) else {
            continue;
        };
        let Some(kinds) = target.get("kind").and_then(Value::as_array) else {
            continue;
        };
        if profile.get("test") != Some(&json!(true)) {
            continue;
        }
        if artifact
            .get("executable")
            .and_then(Value::as_str)
            .is_none_or(|e| e.is_empty())
        {
            continue;
        }
        let matches = if kind == "lib" {
            kinds.iter().any(|k| k == "lib" || k == "proc-macro")
        } else {
            kinds.iter().any(|k| k == kind)
                && target.get("name").and_then(Value::as_str) == name.as_deref()
        };
        if matches {
            selected += 1;
        }
    }
    if selected != 1 {
        row["error"] =
            json!("expected exactly one selected test compiler-artifact with executable");
        return;
    }
    let mut summaries: Vec<(&str, u64, u64)> = Vec::new();
    for line in lines.iter().skip(boundary + 1) {
        if let Some(summary) = parse_libtest_summary(line) {
            summaries.push(summary);
        }
    }
    let exit = row["exit"].as_i64().unwrap_or(-1);
    if summaries.is_empty() {
        if exit == 0 {
            row["status"] = json!("not_run");
        } else {
            row["error"] = json!("target exited without a stdout libtest summary after the build");
        }
        return;
    }
    if summaries.len() != 1 {
        row["error"] = json!("multiple libtest summaries for one target");
        return;
    }
    let (summary, passed, failed) = summaries[0];
    row["passed"] = json!(passed);
    row["failed"] = json!(failed);
    row["test_executed"] = json!(passed + failed > 0);
    if passed == 0 {
        row["status"] = json!("not_run");
    } else if summary == "FAILED" && failed > 0 && exit != 0 {
        row["status"] = json!("FAILED");
    } else if summary == "ok" && failed == 0 && exit == 0 {
        row["status"] = json!("survived");
    } else {
        row["error"] = json!("libtest summary and target exit disagree");
    }
}

/// Python's `re.fullmatch(r"test result: (ok|FAILED)\. (\d+) passed; (\d+)
/// failed;[^\r\n]*", line)`.
fn parse_libtest_summary(line: &str) -> Option<(&str, u64, u64)> {
    fn digits_then<'a>(s: &'a str, sep: &str) -> Option<(u64, &'a str)> {
        let digits = s.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let (number, tail) = s.split_at(digits);
        let number: u64 = number.parse().ok()?;
        tail.strip_prefix(sep).map(|tail| (number, tail))
    }
    let rest = line.strip_prefix("test result: ")?;
    let (status, rest) = if let Some(rest) = rest.strip_prefix("ok. ") {
        ("ok", rest)
    } else if let Some(rest) = rest.strip_prefix("FAILED. ") {
        ("FAILED", rest)
    } else {
        return None;
    };
    let (passed, rest) = digits_then(rest, " passed; ")?;
    let (failed, rest) = digits_then(rest, " failed;")?;
    if rest.contains('\r') {
        return None;
    }
    Some((status, passed, failed))
}

/// Python `time.monotonic` (the default `clock` seam): seconds from a
/// process-local anchor, so the value only ever moves forward.
fn monotonic() -> f64 {
    std::thread_local! {
        static ANCHOR: std::cell::Cell<Option<std::time::Instant>> =
            const { std::cell::Cell::new(None) };
    }
    ANCHOR.with(|anchor| {
        let now = std::time::Instant::now();
        let base = anchor.get().unwrap_or(now);
        anchor.set(Some(base));
        now.duration_since(base).as_secs_f64()
    })
}

/// The injected seam types of [`run_target`] (Python's keyword-only
/// `clock`/`started`/`spawn`/`stop` parameters as trait objects).
pub type ClockFn<'a> = dyn Fn() -> f64 + 'a;
pub type StartedFn<'a> = dyn FnMut(&mut dyn SpawnedChild) + 'a;
pub type SpawnFn<'a> = dyn FnMut(&SpawnOptions) -> Result<Box<dyn SpawnedChild>, Error> + 'a;
pub type StopFn<'a> = dyn FnMut(&mut dyn SpawnedChild, bool) -> Result<(), Error> + 'a;

/// Python `stop_owned`: run the stop seam (or [`quiesce`]) exactly once,
/// recording `quiescent` on the row. A plain OSError is reported as
/// `UnsafeProcess("child-tree termination failed: ...")`, as Python wrapped it.
fn stop_owned(
    row: &mut Value,
    attempted: &mut bool,
    child: &mut Option<Box<dyn SpawnedChild>>,
    stop: &mut Option<&mut StopFn<'_>>,
    force: bool,
) -> Result<(), Error> {
    if *attempted {
        return Ok(());
    }
    *attempted = true;
    // Unreachable without a child: the communicate region runs only with a
    // live process, and a failed spawn never reaches a stop (Python's
    // `process is not None` guards).
    let Some(c) = child.as_deref_mut() else {
        return Ok(());
    };
    let outcome = match stop.as_deref_mut() {
        Some(s) => s(c, force),
        None => quiesce(c, force),
    };
    match outcome {
        Ok(()) => {
            row["quiescent"] = json!(true);
            Ok(())
        }
        Err(Error::Io(m)) => {
            row["quiescent"] = json!(false);
            Err(Error::UnsafeProcess(format!(
                "child-tree termination failed: {m}"
            )))
        }
        Err(e) => {
            row["quiescent"] = json!(false);
            Err(e)
        }
    }
}

/// Python `process.communicate()` on the post-kill drain path.
fn blocking_communicate(child: &mut Option<Box<dyn SpawnedChild>>) -> (Vec<u8>, Vec<u8>) {
    match child.as_deref_mut().map(|c| c.communicate(None)) {
        Some(Ok(out)) => out,
        Some(Err(CommunicateFailure::Timeout { stdout, stderr })) => (stdout, stderr),
        _ => (Vec::new(), Vec::new()),
    }
}

/// Python `run_target`: run one target argv against the isolated workspace
/// clone under `timeout` seconds, with the runner's seams injectable. The
/// deadline begins after the child exists; `started` observes it before any
/// wait. Python's KeyboardInterrupt branches have no test-reachable Rust
/// counterpart (a signal kills this process by default), so `interrupted` is
/// always false here and the interrupt wording lives only in history.
#[allow(clippy::too_many_arguments)] // Python's run_target(argv, workspace, env, timeout, *, clock, started, spawn, stop): the eight parameters are the ported signature.
pub fn run_target(
    argv: &[String],
    workspace: &Path,
    env: &Env,
    timeout: f64,
    clock: Option<&ClockFn<'_>>,
    started: Option<&mut StartedFn<'_>>,
    spawn: Option<&mut SpawnFn<'_>>,
    mut stop: Option<&mut StopFn<'_>>,
) -> (Value, bool) {
    let default_clock = monotonic as fn() -> f64;
    let clock: &ClockFn<'_> = match clock {
        Some(c) => c,
        None => &default_clock,
    };
    let mut row = json!({
        "argv": argv, "exit": Value::Null, "stdout": "", "stderr": "",
        "passed": Value::Null, "failed": Value::Null, "status": "error",
        "build_success": Value::Null, "test_executed": false, "timed_out": false,
    });
    let mut problem: Option<String> = None;
    let interrupted = false;
    let mut child: Option<Box<dyn SpawnedChild>> = None;
    #[cfg(windows)]
    let mut job: Option<WindowsJob> = None;
    let mut stop_attempted = false;

    // Python defers SIGINT until the suspended child is owned and resumed;
    // no stdlib signal API covers that window, and the suspended child cannot
    // run user code, so only the job ownership checks guard it here.
    #[cfg(windows)]
    match WindowsJob::new() {
        Ok(j) => job = Some(j),
        Err(e) => problem = Some(e.message().to_string()),
    }
    if problem.is_none() {
        let options = SpawnOptions {
            argv: argv.to_vec(),
            cwd: workspace.to_path_buf(),
            env: env.clone(),
            new_session: true,
            #[cfg(windows)]
            creation_flags: 0x00000004 | 0x00000200, // CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP
            #[cfg(unix)]
            creation_flags: 0,
            stdin_piped: false,
        };
        let spawned = match spawn {
            Some(s) => s(&options),
            None => default_spawn(&options),
        };
        match spawned {
            Ok(c) => child = Some(c),
            Err(e) => problem = Some(e.message().to_string()),
        }
    }
    #[cfg(windows)]
    if let Some(owned) = child.as_deref_mut() {
        // Python attached the job to the process before assigning it, so a
        // refused assignment still quiesces through the owned job.
        if let Some(j) = job.take() {
            let pid = owned.pid();
            let handle = owned.raw_handle();
            owned.attach_job(j);
            let assigned = owned
                .owned_job()
                .expect("attach_job stored the job")
                .assign_and_resume(pid, handle);
            if let Err(e) = assigned {
                problem = Some(e.message().to_string());
            }
        }
    }
    if child.is_some() {
        let deadline = clock() + timeout;
        if let Some(s) = started {
            s(child.as_deref_mut().unwrap());
        }
        let remaining = deadline - clock();
        let mut drained: Option<(Vec<u8>, Vec<u8>)> = None;
        if remaining <= 0.0 {
            row["timed_out"] = json!(true);
            problem = Some("target timed out".into());
            if let Err(e) = stop_owned(&mut row, &mut stop_attempted, &mut child, &mut stop, true) {
                problem = Some(e.message().to_string());
            } else {
                drained = Some(blocking_communicate(&mut child));
            }
        } else {
            match child.as_deref_mut().unwrap().communicate(Some(remaining)) {
                Ok(out) => drained = Some(out),
                Err(CommunicateFailure::Timeout { stdout, stderr }) => {
                    row["timed_out"] = json!(true);
                    row["stdout"] = json!(fsdecode(&stdout));
                    row["stderr"] = json!(fsdecode(&stderr));
                    problem = Some("target timed out".into());
                    if let Err(e) =
                        stop_owned(&mut row, &mut stop_attempted, &mut child, &mut stop, true)
                    {
                        problem = Some(e.message().to_string());
                    } else {
                        drained = Some(blocking_communicate(&mut child));
                    }
                }
                Err(CommunicateFailure::Io(m)) => {
                    problem = Some(m);
                    if let Err(e) =
                        stop_owned(&mut row, &mut stop_attempted, &mut child, &mut stop, true)
                    {
                        problem = Some(e.message().to_string());
                    } else {
                        drained = Some(blocking_communicate(&mut child));
                    }
                }
            }
        }
        // The inner finally: the post-kill drain is the row's output, and the
        // stop seam has its last chance (a no-op after any earlier stop).
        if let Some((stdout, stderr)) = drained {
            row["stdout"] = json!(fsdecode(&stdout));
            row["stderr"] = json!(fsdecode(&stderr));
        }
        if let Err(e) = stop_owned(&mut row, &mut stop_attempted, &mut child, &mut stop, false) {
            problem = Some(e.message().to_string());
        }
    }
    // The outer finally: the exit code lands after the last stop attempt; a
    // job created before a failed spawn still owns a handle to close.
    let exit = child.as_deref_mut().and_then(|c| c.exit_code());
    if child.is_some() {
        if let Err(e) = stop_owned(
            &mut row,
            &mut stop_attempted,
            &mut child,
            &mut stop,
            problem.is_some(),
        ) {
            problem = Some(e.message().to_string());
        }
        row["exit"] = exit.map(|code| json!(code)).unwrap_or(Value::Null);
    } else {
        #[cfg(windows)]
        if let Some(j) = job.take() {
            if let Err(e) = j.quiesce_unowned() {
                row["quiescent"] = json!(false);
                problem = Some(e.message().to_string());
            }
        }
    }
    if let Some(problem) = problem {
        row["error"] = json!(problem);
        return (row, interrupted);
    }
    runtime_result(&mut row);
    (row, interrupted)
}

/// The in-process counterpart of Python's `patch.object(runner, "run_target",
/// side_effect=…)`: a test that drives [`run_cli`] installs a hook that
/// receives the pipeline's own `(argv, workspace, env, timeout)` and answers
/// by calling [`run_target`] with its injected seams.
pub type TargetHook = dyn FnMut(&[String], &Path, &Env, f64) -> (Value, bool);

std::thread_local! {
    static TARGET_HOOK: std::cell::RefCell<Option<Box<TargetHook>>> =
        const { std::cell::RefCell::new(None) };
}

/// Removes the installed [`TargetHook`] on drop, unwinding included.
pub struct TargetHookGuard;

impl Drop for TargetHookGuard {
    fn drop(&mut self) {
        TARGET_HOOK.with(|hook| *hook.borrow_mut() = None);
    }
}

/// Installs `hook` for this thread's [`execute`] runs until the returned guard
/// drops. @cc:careful only the unix-only deadline module installs one, so the
/// function is dead code on Windows builds.
#[cfg_attr(not(unix), allow(dead_code))]
pub fn install_target_hook(hook: Box<TargetHook>) -> TargetHookGuard {
    TARGET_HOOK.with(|slot| *slot.borrow_mut() = Some(hook));
    TargetHookGuard
}

/// The pipeline's one `run_target` call: the installed hook when a test set
/// one, otherwise the real seams. The hook is taken out for the call (and put
/// back after it) so a hook that calls [`run_target`] itself never re-enters
/// the cell.
fn run_target_hooked(argv: &[String], workspace: &Path, env: &Env, timeout: f64) -> (Value, bool) {
    let taken = TARGET_HOOK.with(|hook| hook.borrow_mut().take());
    match taken {
        Some(mut hook) => {
            let answer = hook(argv, workspace, env, timeout);
            TARGET_HOOK.with(|slot| {
                let mut slot = slot.borrow_mut();
                if slot.is_none() {
                    *slot = Some(hook);
                }
            });
            answer
        }
        None => run_target(argv, workspace, env, timeout, None, None, None, None),
    }
}

/// Python `restore`: write the original bytes back and prove every source
/// surface equals the clone baseline. A failure is reported, never raised.
/// The tracked comparison re-snapshots the workspace; `(diff.returncode or 1)`
/// keeps Python's zero-means-elsewhere exit.
#[allow(clippy::too_many_arguments)]
pub fn restore(
    workspace: &Root,
    env: &Env,
    name: &str,
    data: &[u8],
    mode: u32,
    index: &[u8],
    head: &str,
    head_bytes: &[u8],
    tracked: &BTreeMap<String, TrackedEntry>,
) -> (bool, i32, Option<String>) {
    let inner = || -> Result<(bool, i32), Error> {
        write_regular(workspace, name, data, mode)?;
        let diff = git_unchecked(
            workspace,
            env,
            &[
                "diff",
                "--no-ext-diff",
                "--ignore-submodules=none",
                "--quiet",
                "HEAD",
                "--",
            ],
        )?;
        let (current, current_mode) = read_regular(workspace, name)?;
        let current_index = git(workspace, env, &["ls-files", "--stage", "-v", "-z"])?.stdout;
        let current_tracked = tracked_files(workspace, env)?;
        let head_path = match workspace {
            Root::Path(p) => p.join(".git/HEAD"),
            #[cfg(unix)]
            Root::Fd(_) => return Err(Error::Io("restore needs a path workspace".into())),
        };
        let head_file = std::fs::read(&head_path)?;
        let head_now = fsdecode(
            git(workspace, env, &["rev-parse", "HEAD"])?
                .stdout
                .trim_ascii(),
        );
        let cached_clean = git_unchecked(
            workspace,
            env,
            &[
                "diff",
                "--cached",
                "--ignore-submodules=none",
                "--quiet",
                "HEAD",
            ],
        )?
        .returncode
            == 0;
        let restored = diff.returncode == 0
            && current == data
            && current_mode == mode
            && current_index == index
            && current_tracked == *tracked
            && head_file.as_slice() == head_bytes
            && head_now == head
            && cached_clean;
        let exit = if restored {
            0
        } else if diff.returncode != 0 {
            diff.returncode
        } else {
            1
        };
        Ok((restored, exit))
    };
    match inner() {
        Ok((restored, exit)) => (restored, exit, None),
        Err(e) => (false, 1, Some(e.message().to_string())),
    }
}

/// Python `execute`: run every mutation of the spec in a retained, independent
/// HEAD clone, restoring and re-verifying the source around each target.
pub fn execute(spec: &Path, report: &mut Value) -> Result<(), Error> {
    #[cfg(unix)]
    let devnull = "/dev/null";
    #[cfg(windows)]
    let devnull = "NUL";
    let cwd = std::env::current_dir()?;
    let root = std::fs::canonicalize(&cwd)?;
    let scratch = root
        .join("target")
        .join(format!("mutation-run-{}", unique_hex()));
    let mut env: Env = std::env::vars_os()
        .filter(|(k, _)| !k.to_string_lossy().starts_with("GIT_"))
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect();
    for (key, name) in [
        ("HOME", "home"),
        ("XDG_CONFIG_HOME", "xdg"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_STATE_HOME", "state"),
        ("TMPDIR", "tmp"),
        ("TMP", "tmp"),
        ("TEMP", "tmp"),
    ] {
        env.insert(
            key.into(),
            scratch.join(name).to_string_lossy().into_owned(),
        );
    }
    for key in ["CARGO_HOME", "RUSTUP_HOME"] {
        if !env.contains_key(key) {
            let name = if key == "CARGO_HOME" {
                "cargo-home"
            } else {
                "rustup-home"
            };
            env.insert(
                key.into(),
                scratch.join(name).to_string_lossy().into_owned(),
            );
        }
    }
    env.insert("GIT_CONFIG_NOSYSTEM".into(), "1".into());
    env.insert("GIT_CONFIG_GLOBAL".into(), devnull.into());
    env.insert("GIT_CONFIG_SYSTEM".into(), devnull.into());
    env.insert("GIT_OPTIONAL_LOCKS".into(), "0".into());
    env.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    #[cfg(windows)]
    {
        env.insert(
            "USERPROFILE".into(),
            scratch.join("home").to_string_lossy().into_owned(),
        );
        env.insert(
            "APPDATA".into(),
            scratch.join("data").to_string_lossy().into_owned(),
        );
        env.insert(
            "LOCALAPPDATA".into(),
            scratch.join("cache").to_string_lossy().into_owned(),
        );
    }
    let source = Root::Path(root.clone());
    let toplevel = fsdecode(trim_trailing_newlines(
        &git(&source, &env, &["rev-parse", "--show-toplevel"])?.stdout,
    ));
    let actual = std::fs::canonicalize(Path::new(&toplevel))?;
    if actual != root {
        return Err(Error::Blocked("run from the actual source Git root".into()));
    }
    let before = source_snapshot(&source, &env, &[])?;
    report["head"] = json!(before.head);
    let body = (|| -> Result<(), Error> {
        require_clean_source(&before)?;
        let value = std::env::var("CARGO_TARGET_DIR")
            .ok()
            .filter(|v| !v.is_empty());
        let Some(value) = value else {
            return Err(Error::Blocked("CARGO_TARGET_DIR is required".into()));
        };
        let owned_root = root.join("target");
        if owned_root.is_symlink() || std::fs::canonicalize(&owned_root)? != owned_root {
            return Err(Error::Blocked(
                "source target directory must not redirect elsewhere".into(),
            ));
        }
        let owned = std::fs::canonicalize(Path::new(&value))?;
        // Python's `owned_root not in owned.parents` excludes the path itself, so
        // CARGO_TARGET_DIR equal to source target/ is refused; Rust's ancestors()
        // includes it, hence the skip(1).
        if !owned.ancestors().skip(1).any(|a| a == owned_root) {
            return Err(Error::Blocked(
                "CARGO_TARGET_DIR must resolve strictly below source target/".into(),
            ));
        }
        for artifact in [&scratch, &owned.join("mutation-run-probe")] {
            let ignored = git_unchecked(
                &source,
                &env,
                &[
                    "check-ignore",
                    "--quiet",
                    "--no-index",
                    "--",
                    &artifact.to_string_lossy(),
                ],
            )?
            .returncode
                == 0;
            if !ignored {
                return Err(Error::Blocked(
                    "retained artifact paths must be ignored by source Git".into(),
                ));
            }
        }
        let spec_text = std::fs::read_to_string(spec)?;
        let spec_value: Value = serde_json::from_str(&spec_text)
            .map_err(|e| Error::Io(format!("JSONDecodeError: {e}")))?;
        let (prepared, timeout) = validate(&spec_value, &source, &env)?;
        // No target or scratch directory is created until the entire spec passes.
        std::fs::create_dir_all(&scratch)?;
        for name in [
            "home",
            "xdg",
            "cache",
            "data",
            "state",
            "tmp",
            "cargo-home",
            "rustup-home",
        ] {
            std::fs::create_dir(scratch.join(name))?;
        }
        std::fs::create_dir_all(&owned)?;
        let cargo_target = owned.join(format!("run-{}", unique_hex()));
        std::fs::create_dir(&cargo_target)?;
        let workspace = scratch.join("workspace");
        report["workspace"] = json!(workspace.to_string_lossy());
        report["cargo_target_dir"] = json!(cargo_target.to_string_lossy());
        env.insert(
            "CARGO_TARGET_DIR".into(),
            cargo_target.to_string_lossy().into_owned(),
        );
        let root_str = root.to_string_lossy().into_owned();
        let workspace_str = workspace.to_string_lossy().into_owned();
        git(
            &source,
            &env,
            &[
                "-c",
                "protocol.allow=never",
                "-c",
                "protocol.file.allow=always",
                "clone",
                "--depth",
                "1",
                "--no-local",
                "--no-hardlinks",
                "--no-checkout",
                "--",
                &root_str,
                &workspace_str,
            ],
        )?;
        let clone = Root::Path(workspace.clone());
        git(&clone, &env, &["checkout", "--detach", &before.head])?;
        if workspace.join(".git/objects/info/alternates").exists() {
            return Err(Error::Blocked(
                "clone unexpectedly uses alternate objects".into(),
            ));
        }
        // Fresh detached checkout supplies the HEAD working-tree baseline.
        // Unlike git diff, this content snapshot cannot hide assume-unchanged
        // or skip-worktree edits, and ignores harmless index stat-cache churn.
        let clone_index = git(&clone, &env, &["ls-files", "--stage", "-v", "-z"])?.stdout;
        let clone_tracked = tracked_files(&clone, &env)?;
        let clone_head_bytes = std::fs::read(workspace.join(".git/HEAD"))?;
        for item in &prepared {
            let name = item.mutation["file"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let id = item.mutation["id"].as_str().unwrap_or_default().to_string();
            // Git preserves executable bits, not all source permission bits.
            let mode = match clone_tracked.get(&name) {
                Some(TrackedEntry::File { mode, .. }) => *mode,
                // validate() refused non-regular tracked files; any other clone
                // entry kind fails the byte comparison below.
                _ => 0o644,
            };
            let row_index = report["mutations"].as_array().map(|a| a.len()).unwrap_or(0);
            report["mutations"]
                .as_array_mut()
                .expect("report keeps a mutations array")
                .push(json!({
                    "id": id, "file": name, "diff": "", "targets": [],
                    "restored": false, "restore_diff_exit": 1,
                }));
            let mut interrupted = false;
            let body_result = (|| -> Result<(), Error> {
                let (current, _) = read_regular(&clone, &name)?;
                if current != item.original {
                    return Err(Error::Blocked(format!(
                        "clone bytes do not match saved HEAD: {name}"
                    )));
                }
                write_regular(&clone, &name, &item.replacement, mode)?;
                let diff = git(
                    &clone,
                    &env,
                    &[
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--no-color",
                        "--no-renames",
                        "-U0",
                        "HEAD",
                        "--",
                        &name,
                    ],
                )?
                .stdout;
                let diff_text = fsdecode(&diff);
                report["mutations"][row_index]["diff"] = json!(diff_text);
                let removed: Vec<&str> = diff_text
                    .lines()
                    .filter(|l| l.starts_with('-') && !l.starts_with("---"))
                    .map(|l| &l[1..])
                    .collect();
                let added: Vec<&str> = diff_text
                    .lines()
                    .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
                    .map(|l| &l[1..])
                    .collect();
                let old = item.mutation["old"].as_str().unwrap_or_default();
                let new = item.mutation["new"].as_str().unwrap_or_default();
                if removed != [old] || added != [new] {
                    return Err(Error::Blocked(
                        "actual diff is not exactly the specified one-line mutation".into(),
                    ));
                }
                for command in &item.commands {
                    let (target, was_interrupted) =
                        run_target_hooked(command, &workspace, &env, timeout);
                    interrupted = was_interrupted;
                    report["mutations"][row_index]["targets"]
                        .as_array_mut()
                        .expect("the row keeps a targets array")
                        .push(target.clone());
                    if target["status"] == "not_run" || target["status"] == "error" {
                        report["errors"]
                            .as_array_mut()
                            .expect("report keeps an errors array")
                            .push(json!(format!("{}: target {}", id, target["status"])));
                    }
                    let unquiescent = target.get("quiescent") == Some(&Value::Bool(false));
                    if interrupted || unquiescent {
                        break;
                    }
                }
                Ok(())
            })();
            // The finally of Python's per-mutation try: a child tree that is
            // not proven stopped refuses restoration outright.
            let unquiescent = report["mutations"][row_index]["targets"]
                .as_array()
                .map(|targets| {
                    targets
                        .iter()
                        .any(|t| t.get("quiescent") == Some(&Value::Bool(false)))
                })
                .unwrap_or(false);
            let (restored, diff_exit, restore_error) = if unquiescent {
                (
                    false,
                    1,
                    Some("child tree not proven stopped; restoration refused".to_string()),
                )
            } else {
                restore(
                    &clone,
                    &env,
                    &name,
                    &item.original,
                    mode,
                    &clone_index,
                    &before.head,
                    &clone_head_bytes,
                    &clone_tracked,
                )
            };
            report["mutations"][row_index]["restored"] = json!(restored);
            report["mutations"][row_index]["restore_diff_exit"] = json!(diff_exit);
            if !restored {
                let suffix = restore_error
                    .map(|error| format!(": {error}"))
                    .unwrap_or_default();
                report["errors"]
                    .as_array_mut()
                    .expect("report keeps an errors array")
                    .push(json!(format!("{}: restoration failed{}", id, suffix)));
                report["status"] = json!("blocked");
            }
            // Python's finally ran above; the body's exception now escapes.
            body_result?;
            if !restored || interrupted {
                break;
            }
        }
        if report["status"] != "blocked" {
            let has_errors = report["errors"].as_array().is_some_and(|a| !a.is_empty());
            report["status"] = json!(if has_errors { "error" } else { "completed" });
        }
        Ok(())
    })();
    // The outer finally: the source must be unchanged when the run ends,
    // whatever the body decided.
    let unchanged = source_snapshot(&source, &env, &[])
        .map(|after| after == before)
        .unwrap_or(false);
    report["source_unchanged"] = json!(unchanged);
    if !unchanged {
        report["errors"]
            .as_array_mut()
            .expect("report keeps an errors array")
            .push(json!(
                "source HEAD/index/tracked state/refs changed; source was not repaired"
            ));
        report["status"] = json!("blocked");
    }
    body
}

/// Python `main` as a library call: parse `--spec`, run [`execute`], and
/// return `(report, exit_code)` with the report's final shape (`0` exits only
/// for `completed`). Printing the JSON stays with the caller.
pub fn run_cli(argv: &[String]) -> (Value, i32) {
    let mut report = json!({
        "schema_version": 1, "head": Value::Null, "workspace": Value::Null,
        "cargo_target_dir": Value::Null, "source_unchanged": false,
        "mutations": [], "status": "error", "errors": [],
    });
    let outcome = (|| -> Result<(), Error> {
        let spec = parse_cli(argv)?;
        execute(Path::new(&spec), &mut report)
    })();
    if let Err(e) = outcome {
        report["status"] = json!(if e.is_blocked() { "blocked" } else { "error" });
        report["errors"]
            .as_array_mut()
            .expect("report keeps an errors array")
            .push(json!(e.message()));
    }
    let code = if report["status"] == "completed" {
        0
    } else {
        1
    };
    (report, code)
}

/// Python's `Parser` (argparse, `add_help=False`, `--spec` required): a parse
/// failure raises Blocked with the argparse wording.
fn parse_cli(argv: &[String]) -> Result<String, Error> {
    let mut spec: Option<String> = None;
    let mut unrecognized: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        if argv[i] == "--spec" {
            match argv.get(i + 1) {
                Some(value) => {
                    spec = Some(value.clone());
                    i += 2;
                }
                None => {
                    return Err(Error::Blocked(
                        "argument --spec: expected one argument".into(),
                    ))
                }
            }
        } else {
            unrecognized.push(&argv[i]);
            i += 1;
        }
    }
    let Some(spec) = spec else {
        return Err(Error::Blocked(
            "the following arguments are required: --spec".into(),
        ));
    };
    if !unrecognized.is_empty() {
        return Err(Error::Blocked(format!(
            "unrecognized arguments: {}",
            unrecognized.join(" ")
        )));
    }
    Ok(spec)
}
