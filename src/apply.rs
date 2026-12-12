//! File apply engine (Issue #1989, 01-B): the three-way decision, atomic per-file
//! publish and per-file receipts with recovery. This module is the shared apply engine
//! of 03-A/03-C (generation) and 04-B/04-C (UPDATE and partial-failure recovery).
//!
//! A multi-file apply is NOT a transaction: each file is published atomically
//! (unique temp in the target directory → write → sync_all → rename, or an exclusive
//! create via hard link → directory sync_all), the receipt records exactly what this
//! request published, and `apply-recover` reverts exactly those files — only while
//! their bytes still match the receipt's `after` digest, and a HOME file only after its
//! confirmation (SPEC-20261202-apply-recover-home).

use crate::identity;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;

/// HOLD-B1 (user-confirmed 2026-11-08, ADK_1989_CONFIRMED_20261108_01, P09 pending):
/// receipts live under the project
/// state dir and stay out of git through the agents-managed `.gitignore` block. The
/// constant is the swap point for the later home-side layout. Worktree deletion loses
/// the receipt with the tree — a documented known gap.
// @MX:DEBT [P09 pending] Project-local receipt directory, HOLD-B1 A user-confirmed 2026-11-08 (ADK_1989_CONFIRMED_20261108_01).
// @MX:CEILING Worktree deletion loses the receipt with the tree; the recovery gap is documented in docs/rust-product-path.md.
// @MX:UPGRADE Move to the home-side runs layout when P09 resolves — this function is the single swap point.
/// The project-relative receipt store of `root` (#2725 S2b: under the project's state folder).
pub fn receipts_rel(root: &Path) -> String {
    crate::state_root::rel(root, "receipts")
}
const RECEIPT_SCHEMA_VERSION: u32 = 1;
/// Same bounded-file rule as every other state file.
pub(crate) const RECEIPT_LIMIT: u64 = 262_144;

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    KeepCurrent,
    Apply,
    Conflict,
}

/// Three-way decision on digests. Missing values are distinct from present values and
/// drift away from the baseline is never overwritten (REQ-01B-01).
pub fn decide(baseline: Option<&str>, current: Option<&str>, desired: Option<&str>) -> Decision {
    if current == desired || desired == baseline {
        Decision::KeepCurrent
    } else if current == baseline {
        Decision::Apply
    } else {
        Decision::Conflict
    }
}

/// Shared repo-relative path rule of the managed files (moved from agents.rs).
pub fn relative_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && !s.starts_with('/')
        && !s.contains('\\')
        && !s.contains(':')
        && !s.chars().any(char::is_control)
        && !s.split('/').any(|seg| seg == "..")
}

pub fn root_of(root: &Path) -> Result<PathBuf> {
    // The verbatim spelling `fs::canonicalize` answers on Windows rejects the
    // forward-slash joins the specs carry (`os error 123`, "target metadata
    // unavailable"), so the resolved root is spelled plain before anything derives
    // from it. `canonical_plain` already strips the prefix; `identity::plain_of` is the
    // product-wide spelling and a no-op on a root that is already plain.
    let root = crate::identity::plain_of(
        &canonical_plain(root).map_err(|_| "project directory unavailable")?,
    );
    if !root.is_dir() {
        return Err("project must be a directory".into());
    }
    Ok(root)
}

/// `canonicalize` with the Windows verbatim prefix stripped (SPEC-20261210-windows-plain-root):
/// every place that resolves a project root and then joins repo-relative forward-slash targets
/// onto it uses this one helper, because a verbatim path with a `/` in it is a syntax error for
/// the Windows metadata calls (os error 123). The same location either way; on macOS and Linux
/// the canonical path comes back exactly as it arrived.
pub(crate) fn canonical_plain(path: &Path) -> std::io::Result<PathBuf> {
    path.canonicalize().map(plain_root)
}

/// The Windows verbatim prefixes a canonical path can carry, stripped exactly once at the
/// start: the device form `\\?\` goes away, the UNC form `\\?\UNC\` becomes a leading
/// double backslash. Anything else comes back unchanged — a `\\?\` past the start is
/// content, not a prefix.
fn plain_root_text(text: &str) -> String {
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text.to_string()
    }
}

/// [`root_of`]'s canonical root in the plain form: a verbatim root joined with the
/// repo-relative forward-slash targets is a syntax error for the metadata calls
/// (os error 123 — verbatim paths are not normalized), and every call of the apply
/// flow failed that way on Windows (release run 48398445067). Pure text: the path is
/// the same location either way, and the symlink checks keep their meaning. Only a
/// Windows canonicalize produces the prefixes, so when [`plain_root_text`] finds
/// nothing to strip the root comes back exactly as it arrived.
fn plain_root(root: PathBuf) -> PathBuf {
    let text = root.as_os_str().to_string_lossy();
    let plain = plain_root_text(&text);
    if plain == text {
        root
    } else {
        PathBuf::from(plain)
    }
}

/// Resolves a repo-relative target and refuses symlinks on the target or any ancestor
/// below the project root (moved from agents.rs, messages unchanged).
pub fn target(root: &Path, rel: &str) -> Result<PathBuf> {
    // A root that reaches here still verbatim (a caller that canonicalized it on its own, or a
    // test that handed in a canonical temporary folder) would turn the slash in `rel` into
    // os error 123 on Windows (SPEC-20261210-windows-plain-root REQ-1).
    let root = plain_root(root.to_path_buf());
    let root = root.as_path();
    let path = root.join(rel);
    let mut cursor = path.clone();
    loop {
        match retrying_transient(|| fs::symlink_metadata(&cursor)) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err("symlink target refused".into())
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(metadata_unavailable(&e, &cursor)),
        }
        match cursor.parent() {
            Some(parent) if parent.starts_with(root) && parent != root => cursor = parent.into(),
            _ => break,
        }
    }
    Ok(path)
}

/// Removes `dir` and then each parent of it below `stop`, as long as the folder is a real,
/// empty one (#2936 R-C): the folders a removal emptied go, nothing else does. `stop` itself
/// (the project root) is never removed, a link is never followed or removed, and the first
/// folder that still holds anything ends the walk. A folder that is not under `stop` is left
/// alone. Errors are not reported: a folder that stays is only untidy.
pub(crate) fn prune_empty_dirs(dir: &Path, stop: &Path) {
    let mut cur = dir.to_path_buf();
    while cur != stop && cur.starts_with(stop) {
        let real = fs::symlink_metadata(&cur).is_ok_and(|m| m.is_dir());
        // `remove_dir` succeeds only on an empty folder.
        if !real || fs::remove_dir(&cur).is_err() {
            return;
        }
        match cur.parent() {
            Some(p) => cur = p.to_path_buf(),
            None => return,
        }
    }
}

pub fn read_opt(path: &Path) -> Result<Option<Vec<u8>>> {
    read_within(path, RECEIPT_LIMIT, false)
}

/// The refusal of a replace whose existing file is above the limit of that replace. It names the
/// limit and carries none of the phrases the contract reads as a stale plan: a size is not a
/// changed target (`contract::classify` reads "changed during apply" as `stale_plan`).
fn oversize(limit: u64) -> String {
    format!("target larger than {limit} bytes; refused")
}

/// [`read_opt`] with its own limit. With `named_size` a file above the limit is refused with
/// [`oversize`] (the replace re-reads its target this way); without it the old message stays.
fn read_within(path: &Path, limit: u64, named_size: bool) -> Result<Option<Vec<u8>>> {
    match retrying_transient(|| fs::metadata(path)) {
        Ok(m) if m.is_file() && m.len() > limit && named_size => Err(oversize(limit)),
        Ok(m) if !m.is_file() || m.len() > limit => {
            Err("target is not a bounded regular file".into())
        }
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|_| "target read failed".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(metadata_unavailable(&e, path)),
    }
}

/// The refusal of a target whose metadata cannot be read: the system error and, since the
/// Windows os error 123 run could not say where it happened, the path that failed
/// (SPEC-20261210-windows-plain-root REQ-3). The `target metadata unavailable` prefix is what
/// `contract::classify` reads as an `io` error.
pub(crate) fn metadata_unavailable(e: &std::io::Error, path: &Path) -> String {
    format!("target metadata unavailable ({e}) at {}", path.display())
}

fn cross_device(e: &std::io::Error) -> bool {
    // EXDEV (Linux/macOS errno 18) / ERROR_NOT_SAME_DEVICE (Windows 17).
    matches!(e.raw_os_error(), Some(18) | Some(17))
}

/// Retries a metadata or read call a few times while Windows reports a transient
/// sharing or lock violation (os error 32/33): the runner's real-time scanner
/// holds a file it was just handed, and the next try passes. Every other error,
/// and every call on macOS and Linux, comes back on the first attempt unchanged.
pub(crate) fn retrying_transient<T>(
    mut call: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let mut attempt = 0;
    loop {
        match call() {
            Err(e) if transient_locked(&e) && attempt < 4 => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(10 * attempt as u64));
            }
            other => return other,
        }
    }
}

/// The Windows errors a real-time scanner produces while it holds a fresh file.
#[cfg(windows)]
fn transient_locked(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(32) | Some(33))
}

#[cfg(not(windows))]
fn transient_locked(_e: &std::io::Error) -> bool {
    false
}

/// Test builds only: `MOAI_TEST_PUBLISH_SYNC=skip` leaves out the two syncs of a publish, the
/// temporary file's `sync_all` in [`stage`] and the directory's in [`sync_parent`]. The write
/// order, the temporary file and the rename stay as they are. A test that saves a receipt a
/// thousand times asks for it: `sync_all` is `F_FULLFSYNC` on macOS, about 9 ms a call. The name
/// is read only here, in a function a release build does not compile with it.
#[cfg(debug_assertions)]
fn publish_sync_skipped() -> bool {
    std::env::var_os("MOAI_TEST_PUBLISH_SYNC").is_some_and(|v| v == "skip")
}

#[cfg(not(debug_assertions))]
fn publish_sync_skipped() -> bool {
    false
}

fn sync_parent(path: &Path) {
    if publish_sync_skipped() {
        return;
    }
    if let Some(parent) = path.parent() {
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
}

/// Stages `after` into a unique temporary file in the target's directory (create_new,
/// write, sync_all), re-verifying the target still matches `before` before publishing.
/// The temporary file carries the target's permissions on unix and is removed on every
/// failure path (REQ-01B-03). A new file takes `mode` (unix permission bits) when one is
/// given, from its creation on, so bytes that may be a secret are never readable more widely
/// than the caller allows; an existing target's permissions win.
fn stage(
    path: &Path,
    before: Option<&[u8]>,
    after: &[u8],
    mode: Option<u32>,
    limit: u64,
) -> Result<PathBuf> {
    let parent = path.parent().ok_or("target parent unavailable")?;
    fs::create_dir_all(parent).map_err(|_| "target directory unavailable")?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = parent.join(format!(".moai-apply-{}-{nanos}.tmp", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if let Some(mode) = mode {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    let mut file = options.open(&temp).map_err(|_| "temporary file refused")?;
    #[cfg(unix)]
    match fs::metadata(path) {
        Ok(meta) => {
            let _ = fs::set_permissions(&temp, meta.permissions());
        }
        Err(_) => {
            if let Some(mode) = mode {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&temp, fs::Permissions::from_mode(mode));
            }
        }
    }
    #[cfg(not(unix))]
    let _ = mode;
    let written = file
        .write_all(after)
        .and_then(|_| {
            if publish_sync_skipped() {
                Ok(())
            } else {
                file.sync_all()
            }
        })
        .map_err(|_| "temporary write failed".to_string());
    // The re-check may itself fail (for example a permission change mid-apply); the
    // temporary file is removed on that path too, never left behind.
    let verified = read_within(path, limit, true);
    let size_refused = matches!(&verified, Err(e) if *e == oversize(limit));
    let changed = match &verified {
        Ok(now) => now.as_deref() != before,
        Err(_) => true,
    };
    if changed || written.is_err() {
        let _ = fs::remove_file(&temp);
        return Err(match written {
            Err(message) => message,
            _ if size_refused => oversize(limit),
            _ => "target changed during apply; temporary file discarded".into(),
        });
    }
    Ok(temp)
}

/// Atomic replace (REQ-01B-03): stage → rename → directory sync. A rename across
/// filesystems is refused, never downgraded to copy+delete (REQ-01B-05).
pub fn publish_replace(path: &Path, before: Option<&[u8]>, after: &[u8]) -> Result<()> {
    publish_replace_limited(path, before, after, RECEIPT_LIMIT)
}

/// [`publish_replace`] for a file that may be larger than the 256 KiB every other target keeps:
/// the caller names the limit its own readers use, and the re-read of the old file before the
/// rename honours it. A file above it is refused with a message that names the limit.
pub fn publish_replace_limited(
    path: &Path,
    before: Option<&[u8]>,
    after: &[u8],
    limit: u64,
) -> Result<()> {
    let temp = stage(path, before, after, None, limit)?;
    match fs::rename(&temp, path) {
        Ok(()) => {}
        Err(e) => {
            let _ = fs::remove_file(&temp);
            return Err(if cross_device(&e) {
                "cross-filesystem move refused; temporary and target must share one filesystem"
                    .into()
            } else {
                "atomic replace failed".into()
            });
        }
    }
    sync_parent(path);
    Ok(())
}

/// Exclusive create (REQ-01B-04, HOLD-B2): stage → publish via hard link, which fails
/// when the target appeared meanwhile (`exclusive create refused`). Chosen over
/// renameat2 (OS branching, libc dependency) and over a direct `create_new` write
/// (a crash could leave a partial target behind). A filesystem without hard links
/// fails the publish explicitly; no fallback, no support claim.
// @MX:NOTE [HOLD-B2 A] Hard-link publish verified on macOS/APFS fixtures only; a
// no-hard-link filesystem fails explicitly and no wider OS/FS claim is made.
pub fn publish_exclusive(path: &Path, after: &[u8]) -> Result<()> {
    publish_exclusive_mode(path, after, None)
}

/// [`publish_exclusive`] with the unix permission bits of the new file (`None`: the process
/// default). The file has them from its creation, not after a later `chmod`.
pub fn publish_exclusive_mode(path: &Path, after: &[u8], mode: Option<u32>) -> Result<()> {
    let temp = stage(path, None, after, mode, RECEIPT_LIMIT)?;
    let published = fs::hard_link(&temp, path)
        .map_err(|_| "exclusive create refused")
        .map(|_| ());
    let _ = fs::remove_file(&temp);
    published?;
    sync_parent(path);
    Ok(())
}

/// One file's apply outcome (REQ-01B-06). `decision` carries the three-way action
/// (`create|append|merge|unchanged|conflict`) or `stale_target` when the apply refused
/// the file (REQ-01B-02).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptEntry {
    pub path: String,
    pub decision: String,
    pub before_sha256: Option<String>,
    pub after_sha256: Option<String>,
    pub published: bool,
    pub error: Option<String>,
}

/// Per-request receipt (shared interface of 03-C/04-B/04-C). The JSON schema carries
/// digests only; the reverted-to bytes are kept beside the receipt under
/// `<request-id>.before/` so recovery can restore actual content (REQ-01B-08).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub schema_version: u32,
    pub request_id: String,
    pub operation: String,
    pub clone_id: Option<String>,
    pub workspace_id: Option<String>,
    pub entries: Vec<ReceiptEntry>,
    /// complete | partial | refused
    pub status: String,
}

impl Receipt {
    pub fn new(request_id: &str, operation: &str, root: &Path) -> Self {
        let (clone_id, workspace_id) = identity_fields(root);
        Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            request_id: request_id.into(),
            operation: operation.into(),
            clone_id,
            workspace_id,
            entries: Vec::new(),
            status: "partial".into(),
        }
    }

    pub fn entry(
        &mut self,
        path: &str,
        decision: &str,
        before: Option<&str>,
        after: Option<&str>,
        published: bool,
        error: Option<String>,
    ) {
        self.entries.push(ReceiptEntry {
            path: path.into(),
            decision: decision.into(),
            before_sha256: before.map(str::to_string),
            after_sha256: after.map(str::to_string),
            published,
            error,
        });
    }

    /// Writes the receipt through the same publish procedure as a target file
    /// (REQ-01B-06). Callers save after every published file, so a crash leaves the
    /// newest state on disk; the window between a publish and its receipt save is the
    /// known recovery gap documented in docs/rust-product-path.md.
    pub fn save(&self, root: &Path) -> Result<()> {
        let path = receipt_path(root, &self.request_id)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| "receipt encode failed")?;
        let before = read_opt(&path)?;
        publish_replace(&path, before.as_deref(), &bytes)
    }
}

/// Receipt file name for `--receipt`; only the request ids this engine creates pass.
fn receipt_id_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The receipt store directory, honouring the P09 opt-in home layout (#2175): once
/// `layout.json` is switched in the home project directory, receipts resolve there;
/// otherwise the project-side store stays authoritative (read-compatible fallback).
fn receipts_dir(root: &Path) -> Result<PathBuf> {
    // SPEC-20261124-home-writer-links: every receipt, backup and recovery path goes through here,
    // so a symlinked home state folder is refused once for all of them.
    Ok(crate::layout::switched_dir_checked(root, "receipts")?
        .unwrap_or_else(|| crate::state_root::path(root, "receipts")))
}

/// SPEC-20261127-home-write-check REQ-32: a project whose receipts are switched into HOME is not
/// changed while that HOME is refused. Each apply asks before its first change: a receipt is
/// saved after files are already written, so asking there would be too late.
pub(crate) fn check_switched_receipts(root: &Path) -> Result<()> {
    // A switched store the resolver itself refuses stops the apply here too, with its answer.
    crate::home_write::check_store(&receipts_dir(root)?, "receipts").map_err(String::from)
}

/// SPEC-20261127-home-write-check REQ-32: [`check_switched_receipts`] for the store a profile
/// about to be written names, which the profile on disk may not name yet. A passing HOME is
/// answered as before: a linked store is still refused where the receipt is saved.
pub(crate) fn check_switched_receipts_of_id(project_id: &str) -> Result<()> {
    match crate::layout::switched_dir_of_id(project_id, "receipts") {
        Some(dir) => crate::home_write::check_store(&dir, "receipts").map_err(String::from),
        None => Ok(()),
    }
}

pub fn receipt_path(root: &Path, request_id: &str) -> Result<PathBuf> {
    let dir = receipts_dir(root)?;
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_symlink() => {
            return Err("receipt directory is a symlink; refused".into())
        }
        Ok(m) if !m.is_dir() => return Err("receipt path is not a directory".into()),
        Ok(_) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(_) => return Err("receipt directory unavailable".into()),
    }
    Ok(dir.join(format!("{request_id}.json")))
}

/// New unique request id: operation, a plan-digest head (which request it belongs to)
/// and the nanosecond clock (which run it is). File-name-safe characters only.
pub fn new_request_id(operation: &str, plan_digest: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let hex = plan_digest.strip_prefix("sha256:").unwrap_or(plan_digest);
    let head: String = hex.chars().take(12).collect();
    format!("{}-{}-{}", operation.replace('.', "-"), head, nanos)
}

/// Best-effort clone/workspace identity of the project root (01-A). Identity is
/// recorded for traceability; a resolver failure never fails the apply.
fn identity_fields(root: &Path) -> (Option<String>, Option<String>) {
    // The environment HOME is read here, as `claim::journal_root` reads it, so a HOME whose state
    // root is refused keeps being refused (SPEC-20261124-identity-home-arg D-13); it is also the
    // process HOME given with it (D-17).
    let home = crate::layout::environment_home();
    match identity::identity_in_from(root, home.as_deref(), home.as_deref()) {
        Ok(v) if v["identity_status"] == "ok" => (
            v["clone_id"].as_str().map(str::to_string),
            v["workspace_id"].as_str().map(str::to_string),
        ),
        _ => (None, None),
    }
}

/// Keeps the before bytes of a published file so recovery can restore content
/// (REQ-01B-08). Stored beside the receipt under `<request-id>.before/`, same
/// directory policy and publish procedure as the receipt itself.
pub fn save_before_bytes(root: &Path, request_id: &str, rel: &str, bytes: &[u8]) -> Result<()> {
    let dir = receipts_dir(root)?.join(format!("{request_id}.before"));
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_symlink() => {
            return Err("receipt backup directory is a symlink; refused".into())
        }
        Ok(_) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(&dir).map_err(|_| "receipt backup directory unavailable")?
        }
        Err(_) => return Err("receipt backup directory unavailable".into()),
    }
    let path = dir.join(rel);
    let before = read_opt(&path)?;
    publish_replace(&path, before.as_deref(), bytes)
}

fn before_bytes_path(root: &Path, request_id: &str, rel: &str) -> Result<PathBuf> {
    let dir = receipts_dir(root)?.join(format!("{request_id}.before"));
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_symlink() => {
            return Err("receipt backup directory is a symlink; refused".into())
        }
        Ok(_) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err("receipt backup directory unavailable".into())
        }
        Err(_) => return Err("receipt backup directory unavailable".into()),
    }
    Ok(dir.join(rel))
}

/// What a recorded path names once the parts that name nothing are left out: a `.` part and an
/// empty part (a leading `./`, a `//`) lead nowhere, so `./a//b` is `a/b`
/// (SPEC-20261202-receipt-save-path-guard REQ-1).
fn named_parts(rel: &str) -> Vec<&str> {
    rel.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect()
}

/// Whether `parts` names the folder `blocked` (written with `/`) or anything under it, in any
/// letter case (REQ-2). A disk that folds case reads such a path as the blocked folder, and the
/// rule is the same on a disk that does not.
fn under_by_name(parts: &[&str], blocked: &str) -> bool {
    let folder: Vec<&str> = blocked.split('/').collect();
    parts.len() >= folder.len()
        && parts
            .iter()
            .zip(&folder)
            .all(|(part, name)| part.to_lowercase() == name.to_lowercase())
}

/// What the disk calls one folder: device and inode where there are such, else the canonical path.
#[cfg(unix)]
type FolderId = (u64, u64);
#[cfg(not(unix))]
type FolderId = PathBuf;

#[cfg(unix)]
fn folder_id(meta: &fs::Metadata, _path: &Path) -> Option<FolderId> {
    use std::os::unix::fs::MetadataExt;
    Some((meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
fn folder_id(_meta: &fs::Metadata, path: &Path) -> Option<FolderId> {
    path.canonicalize().ok()
}

fn is_absent(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

/// Whether an existing part of `parts` below `root` is, on this disk, the same folder as
/// `blocked` (REQ-3): a spelling the disk folds onto it (a letter case, a long s, a short name)
/// leads there however the names differ. A part that is not there ends the walk; a link part is
/// left to [`target`], which refuses it. What cannot be examined refuses the path.
fn leads_to_folder(root: &Path, parts: &[&str], blocked: &str) -> Result<bool> {
    let unreadable = || String::from("receipt path cannot be examined; refused");
    let blocked_path = root.join(blocked);
    let blocked_id = match fs::metadata(&blocked_path) {
        Ok(meta) => folder_id(&meta, &blocked_path).ok_or_else(unreadable)?,
        Err(e) if is_absent(&e) => return Ok(false),
        Err(_) => return Err(unreadable()),
    };
    let mut path = root.to_path_buf();
    for part in parts {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => return Ok(false),
            Ok(meta) => {
                if folder_id(&meta, &path).ok_or_else(unreadable)? == blocked_id {
                    return Ok(true);
                }
            }
            Err(e) if is_absent(&e) => return Ok(false),
            Err(_) => return Err(unreadable()),
        }
    }
    Ok(false)
}

/// REQ-01B-09: no receipt or recovery under Go-generation state; the receipt store
/// itself is also out of bounds for recovery (a receipt must not be "recovered"). Once the
/// project's state lives in `.moai/` (#2725, marker valid), `.moai/` is this generation's
/// state and only its receipt store stays blocked; the earlier store stays blocked too.
/// The path is judged by its named parts, in any letter case, and by what the disk says each
/// existing part is (SPEC-20261202-receipt-save-path-guard): `./a`, `a//b`, `A` and a spelling the
/// disk folds onto `a` are `a`.
fn guard_recoverable_path(root: &Path, rel: &str) -> Result<()> {
    if !relative_ok(rel) {
        return Err("receipt path is not a bounded relative path; refused".into());
    }
    let parts = named_parts(rel);
    let current = crate::state_root::rel(root, "receipts");
    let legacy = format!("{}/receipts", crate::state_root::EARLIER_PROJECT_DIR);
    // SPEC-20261202-receipt-save-path-guard revision 2: the store a switched layout keeps in HOME
    // is blocked too. It is named once relative to the project, when it lies inside it (the names
    // are then compared as for the other folders), and once as the absolute folder, which the disk
    // comparison reaches however the project path is spelled. Without a switched layout neither
    // exists and nothing else changes.
    let switched = crate::layout::switched_dir(root, "receipts");
    let switched_rel = switched
        .as_deref()
        .and_then(|dir| dir.strip_prefix(root).ok())
        .map(|rel| {
            rel.components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        })
        .filter(|rel| !rel.is_empty());
    let switched_abs = switched.as_deref().map(|dir| dir.to_string_lossy());
    let mut blocked = vec![
        (current.as_str(), "receipt store path"),
        (legacy.as_str(), "receipt store path"),
    ];
    blocked.extend(
        switched_rel
            .as_deref()
            .into_iter()
            .chain(switched_abs.as_deref())
            .map(|folder| (folder, "receipt store path")),
    );
    if crate::state_root::dir(root) != crate::state_root::MOAI_DIR {
        // In a mixed layout a write follows the read (SPEC-20261121-mixed-profile-read): the
        // receipt's own `.moai/project.yaml` is this apply's publish and stays recoverable,
        // with its before bytes; every other `.moai/` path is still the Go generation's state.
        // Only that exact name is the exception (REQ-5): another letter case is not.
        let own_profile =
            parts == ["project.yaml"] || parts == [crate::state_root::MOAI_DIR, "project.yaml"];
        if !(own_profile && crate::profile::reads_newer_profile(root)) {
            blocked.push((crate::state_root::MOAI_DIR, "go generation state path"));
        }
    }
    for (prefix, why) in blocked {
        if under_by_name(&parts, prefix) || leads_to_folder(root, &parts, prefix)? {
            return Err(format!("receipt names a {why}; refused"));
        }
    }
    Ok(())
}

/// The tool folders of HOME beside its two state folders (SPEC-20261202-apply-recover-home D-4).
const HOME_TOOL_FOLDERS: [&str; 4] = [".claude", ".codex", ".omp", ".agents"];
/// The variables that may name a tool folder anywhere else.
const TOOL_FOLDER_VARIABLES: [&str; 2] = ["CLAUDE_CONFIG_DIR", "CODEX_HOME"];
/// How many links that lead nowhere yet are followed before the answer is a doubt.
const DANGLING_LINK_LIMIT: usize = 40;

/// One file system object, however its path is spelled.
#[cfg(unix)]
type DiskId = (u64, u64);
#[cfg(not(unix))]
type DiskId = PathBuf;

/// A missing path is an answer; any other failure to look stays an error.
fn present<T>(read: std::io::Result<T>) -> std::io::Result<Option<T>> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// What `path` is on disk, links followed; `None` when nothing is there.
// @cc:careful compare identities, never resolved path text: a file system may ignore case, and
// on macOS a path through `/System/Volumes/Data` resolves to itself although it is the same folder.
#[cfg(unix)]
fn disk_id(path: &Path) -> std::io::Result<Option<DiskId>> {
    use std::os::unix::fs::MetadataExt;
    present(fs::metadata(path).map(|m| (m.dev(), m.ino())))
}

/// What `path` resolves to, links followed; `None` when nothing is there.
#[cfg(not(unix))]
fn disk_id(path: &Path) -> std::io::Result<Option<DiskId>> {
    present(fs::canonicalize(path))
}

/// A name that does not exist yet has no identity, and a file system that ignores case or the
/// composition of letters may still make `a` and `b` one name. Every such doubt is a match.
fn may_be_one_name(a: &OsStr, b: &OsStr) -> bool {
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    a.to_lowercase() == b.to_lowercase()
        || a.to_uppercase() == b.to_uppercase()
        || (!a.is_ascii() && !b.is_ascii())
}

/// A folder as the disk holds it: its deepest part that exists, and the names below that part
/// that do not exist yet.
struct Place {
    anchor: DiskId,
    missing: Vec<OsString>,
}

impl Place {
    /// Where `folder` is, a link that leads nowhere yet followed too. `None`: it cannot be told.
    fn of(folder: &Path) -> Option<Place> {
        // Rebuilt from its parts: behind a trailing separator a link that leads nowhere would
        // read as a missing folder, and where it points would never be looked at.
        let plain = |path: &Path| path.components().collect::<PathBuf>();
        let mut at = plain(folder);
        let mut missing = Vec::new();
        let mut links = 0;
        loop {
            if let Some(anchor) = disk_id(&at).ok()? {
                missing.reverse();
                return Some(Place { anchor, missing });
            }
            match present(fs::symlink_metadata(&at)).ok()? {
                // Something is here that leads nowhere: only a link says where to go on.
                Some(meta) => {
                    if !meta.file_type().is_symlink() || links == DANGLING_LINK_LIMIT {
                        return None;
                    }
                    links += 1;
                    let to = fs::read_link(&at).ok()?;
                    at = plain(&at.parent()?.join(to));
                }
                // A `..` below a missing folder has no name here, so it is a doubt as well.
                None => {
                    missing.push(at.file_name()?.to_os_string());
                    at = at.parent()?.to_path_buf();
                }
            }
        }
    }

    /// Whether `target`, which passes through the anchor at `at`, goes on into this folder.
    fn may_hold(&self, at: &Path, target: &Path) -> bool {
        let Ok(below) = target.strip_prefix(at) else {
            return true;
        };
        let mut below = below.components();
        self.missing.iter().all(|name| {
            below
                .next()
                .is_some_and(|part| may_be_one_name(part.as_os_str(), name))
        })
    }
}

/// What makes a published target a HOME file (SPEC-20261202-apply-recover-home REQ-3).
struct HomeFolders {
    home: DiskId,
    tools: Vec<Place>,
}

impl HomeFolders {
    /// `None`: HOME or one of its folders cannot be told, and then every published target counts
    /// as a HOME file (REQ-6).
    fn find() -> Option<HomeFolders> {
        let home = crate::key_vault::home().ok().filter(|h| h.is_absolute())?;
        if !fs::metadata(&home).ok()?.is_dir() {
            return None;
        }
        let mut folders: Vec<PathBuf> = crate::home_root::both_state_dirs(&home)
            .into_iter()
            .chain(HOME_TOOL_FOLDERS.iter().map(|name| home.join(name)))
            .collect();
        for variable in TOOL_FOLDER_VARIABLES {
            if let Some(value) = std::env::var_os(variable).filter(|v| !v.is_empty()) {
                // A relative value is read from the current folder.
                folders.push(std::path::absolute(value).ok()?);
            }
        }
        Some(HomeFolders {
            home: disk_id(&home).ok()??,
            tools: folders
                .iter()
                .map(|f| Place::of(f))
                .collect::<Option<_>>()?,
        })
    }

    /// Whether publishing to `target`, below the resolved `root`, writes a HOME file. A look that
    /// fails answers yes: asking once too often is safe, writing without asking is not.
    fn holds(&self, root: &Path, target: &Path) -> bool {
        // The root is HOME, or holds it, when HOME lies on the way from the root to the target.
        // A project below HOME does not pass through it on that way.
        let under_home = target
            .ancestors()
            .take_while(|a| a.starts_with(root))
            .any(|a| match disk_id(a) {
                Ok(found) => found.as_ref() == Some(&self.home),
                Err(_) => true,
            });
        // A tool folder counts wherever the root is, so the whole way up is looked at.
        under_home
            || target.ancestors().any(|a| match disk_id(a) {
                Ok(Some(found)) => self
                    .tools
                    .iter()
                    .any(|t| t.anchor == found && t.may_hold(a, target)),
                Ok(None) => false,
                Err(_) => true,
            })
    }
}

/// Appends `field` behind its length, so no two lists of fields encode alike.
fn bind(into: &mut Vec<u8>, field: &[u8]) {
    into.extend_from_slice(&(field.len() as u64).to_le_bytes());
    into.extend_from_slice(field);
}

/// SPEC-20261202-apply-recover-home: a receipt that publishes a HOME file writes nothing unless
/// `confirm` is the token of the resolved root, the receipt bytes in use and those files as they
/// are now. It runs after every other refusal and before the first write; without a HOME file it
/// reads no target and `confirm` is ignored.
fn confirm_home_files(
    root: &Path,
    receipt_bytes: &[u8],
    published: &[(&ReceiptEntry, PathBuf)],
    confirm: Option<&str>,
) -> Result<()> {
    let folders = HomeFolders::find();
    let mut listed = Vec::new();
    let mut bound = Vec::new();
    bind(&mut bound, b"moai apply-recover HOME confirmation 1");
    bind(&mut bound, root.as_os_str().as_encoded_bytes());
    bind(&mut bound, crate::digest(receipt_bytes).as_bytes());
    for (entry, target) in published {
        if folders.as_ref().is_some_and(|f| !f.holds(root, target)) {
            continue;
        }
        // A file that cannot be read stops here with its plain error, before anything changes.
        let current = read_opt(target)?.as_deref().map(crate::digest);
        // The same test the revert makes, so the list does not announce a write it will skip.
        let (action, note) = if current != entry.after_sha256 {
            ("skipped", " (changed since the apply)")
        } else if entry.before_sha256.is_none() {
            ("remove", "")
        } else {
            ("restore", "")
        };
        listed.push(format!("{action} {}{note}", entry.path));
        bind(&mut bound, entry.path.as_bytes());
        bind(&mut bound, action.as_bytes());
        // Empty means absent: a digest is never empty.
        bind(&mut bound, current.unwrap_or_default().as_bytes());
    }
    if listed.is_empty() {
        return Ok(());
    }
    let token = crate::digest(&bound);
    match confirm {
        Some(given) if given == token => Ok(()),
        // The current token is not repeated: it belongs to a list the caller has to show first.
        Some(_) => Err(
            "stale or altered plan: the --confirm-home value does not match this \
             receipt and its HOME files as they are now; nothing was written. Run apply-recover \
             without --confirm-home to list the files again"
                .into(),
        ),
        None => Err(format!(
            "recover blocked: this receipt reverts HOME files and nothing was written; HOME \
             files: {}; show these files to the user first, then run `moai apply-recover` with \
             the same receipt and permission reference and add --confirm-home {token} to confirm",
            listed.join(", ")
        )),
    }
}

/// SPEC-20261202-home-root-apply-confirm: what a command that writes into a project does with
/// the HOME files among its writes.
#[derive(Clone, Copy, Debug)]
pub enum HomeAsk<'a> {
    /// Write as before: a library caller, a rollback of the command's own write, or a part of a
    /// command that was confirmed as a whole.
    Never,
    /// Write a HOME file only when the value is the token that the refusal without it gave; the
    /// refusal and the token come from [`confirm_home_writes`].
    Ask(Option<&'a str>),
}

/// One file a command is about to write: what it does with it and where it lies.
pub struct HomeWrite {
    action: &'static str,
    name: String,
    target: PathBuf,
    /// `target` is a stand-in whose file name is made later: no file system is asked about it
    /// (`<` and `>` are no file name characters on Windows, and a look at it fails there with
    /// os error 123), and its state is "not there".
    placeholder: bool,
}

impl HomeWrite {
    /// `action` (`create`, `replace`, `remove` or `restore`) of the project file `rel`.
    pub fn at(root: &Path, action: &'static str, rel: &str) -> Self {
        Self {
            action,
            name: rel.to_string(),
            target: root.join(rel),
            placeholder: false,
        }
    }

    /// The `create` of the receipt of the request, whose name is made when it is written.
    pub fn receipt(root: &Path) -> Result<Self> {
        Ok(Self {
            action: "create",
            name: format!("{}/<receipt>", receipts_rel(root)),
            target: receipts_dir(root)?.join("<receipt>"),
            placeholder: true,
        })
    }

    /// The path whose place on the disk says whether this write lands in HOME: the file itself,
    /// or for a placeholder the folder it will be created in.
    fn place(&self) -> &Path {
        match (self.placeholder, self.target.parent()) {
            (true, Some(folder)) => folder,
            _ => &self.target,
        }
    }

    /// The bytes the file holds now. A placeholder is not there yet and is never looked at.
    fn current(&self) -> Result<Option<Vec<u8>>> {
        if self.placeholder {
            return Ok(None);
        }
        read_opt(&self.target)
    }
}

/// SPEC-20261202-home-root-apply-confirm: a command that writes a HOME file writes nothing unless
/// `ask` carries the token of the resolved root, the command (`operation`), its plan or receipt
/// bytes (`material`) and those files as they are now. It runs after every other refusal and
/// before the first write; without a HOME file it reads no target and `ask` is ignored. The
/// judgement is [`HomeFolders::holds`], the one that `apply-recover` makes.
pub fn confirm_home_writes(
    root: &Path,
    operation: &str,
    material: &[u8],
    writes: &[HomeWrite],
    ask: HomeAsk,
) -> Result<()> {
    let HomeAsk::Ask(confirm) = ask else {
        return Ok(());
    };
    let folders = HomeFolders::find();
    let mut listed = Vec::new();
    let mut bound = Vec::new();
    bind(&mut bound, b"moai apply HOME confirmation 1");
    bind(&mut bound, root.as_os_str().as_encoded_bytes());
    bind(&mut bound, operation.as_bytes());
    bind(&mut bound, crate::digest(material).as_bytes());
    for write in writes {
        if folders
            .as_ref()
            .is_some_and(|f| !f.holds(root, write.place()))
        {
            continue;
        }
        // A file that cannot be read stops here with its plain error, before anything changes.
        let current = write.current()?.as_deref().map(crate::digest);
        listed.push(format!("{} {}", write.action, write.name));
        bind(&mut bound, write.name.as_bytes());
        bind(&mut bound, write.action.as_bytes());
        // Empty means absent: a digest is never empty.
        bind(&mut bound, current.unwrap_or_default().as_bytes());
    }
    if listed.is_empty() {
        return Ok(());
    }
    let token = crate::digest(&bound);
    match confirm {
        Some(given) if given == token => Ok(()),
        // The current token is not repeated: it belongs to a list the caller has to show first.
        Some(_) => Err(format!(
            "stale or altered plan: the --confirm-home value does not match this {operation} \
             and its HOME files as they are now; nothing was written. Run the command without \
             --confirm-home to list the files again"
        )),
        None => Err(format!(
            "write blocked: this {operation} writes HOME files and nothing was written; HOME \
             files: {}; show these files to the user first, then run the same command again, \
             with the same plan on stdin when it took one, and add --confirm-home {token} to \
             confirm",
            listed.join(", ")
        )),
    }
}

/// REQ-01B-08: reverts exactly the files one apply request published — and only while
/// the file's current bytes still match the receipt's `after` digest. A file changed
/// meanwhile is skipped as `user_changed_since_apply`, never overwritten. A created
/// file is removed again; a replaced file is restored from the stored before bytes
/// through the same publish procedure. This is a mutation: it requires the same
/// permission reference as an apply (REQ-01C-03).
///
/// A library caller never confirms by itself: a receipt that publishes a HOME file fails here
/// without a write (SPEC-20261202-apply-recover-home REQ-8).
pub fn recover(root: &Path, receipt_id: &str, permission: &str) -> Result<Value> {
    recover_confirmed(root, receipt_id, permission, None)
}

/// [`recover`] with the confirmation of the HOME files. `confirm` is the token that the refusal
/// without it gave, handed on only after the files it lists were shown to the user.
pub fn recover_confirmed(
    root: &Path,
    receipt_id: &str,
    permission: &str,
    confirm: Option<&str>,
) -> Result<Value> {
    recover_in(root, receipt_id, permission, HomeAsk::Ask(confirm))
}

/// [`recover`] for a part of a command whose HOME files were confirmed as a whole, or for the
/// rollback of that command's own write: it writes without asking again
/// (SPEC-20261202-home-root-apply-confirm REQ-10).
pub(crate) fn recover_unasked(root: &Path, receipt_id: &str, permission: &str) -> Result<Value> {
    recover_in(root, receipt_id, permission, HomeAsk::Never)
}

/// The files [`recover`] of `receipt_id` would write, for the list of a command that recovers it
/// as one of its parts. A receipt that cannot be read lists nothing: the recovery names it itself.
pub(crate) fn recover_writes(root: &Path, receipt_id: &str) -> Vec<HomeWrite> {
    if !receipt_id_ok(receipt_id) {
        return Vec::new();
    }
    let Ok(Some(bytes)) = receipt_path(root, receipt_id).and_then(|path| read_opt(&path)) else {
        return Vec::new();
    };
    let Ok(receipt) = serde_json::from_slice::<Receipt>(&bytes) else {
        return Vec::new();
    };
    receipt
        .entries
        .iter()
        .filter(|e| e.published)
        .map(|e| {
            let action = if e.before_sha256.is_some() {
                "restore"
            } else {
                "remove"
            };
            HomeWrite::at(root, action, &e.path)
        })
        .collect()
}

fn recover_in(root: &Path, receipt_id: &str, permission: &str, ask: HomeAsk) -> Result<Value> {
    // Caller authorization remains host-owned; this reference is not an authorization verifier.
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    if !receipt_id_ok(receipt_id) {
        return Err("invalid receipt id; refused".into());
    }
    let root = root_of(root)?;
    let path = receipt_path(&root, receipt_id)?;
    let bytes = read_opt(&path)?.ok_or("receipt not found")?;
    let receipt: Receipt = serde_json::from_slice(&bytes)
        .map_err(|_| "receipt unreadable; inspect before recovering".to_string())?;
    // Every path is checked before anything changes, so a refused receipt changes nothing.
    let published: Vec<(&ReceiptEntry, PathBuf)> = receipt
        .entries
        .iter()
        .filter(|e| e.published)
        .map(|e| {
            guard_recoverable_path(&root, &e.path)?;
            Ok((e, target(&root, &e.path)?))
        })
        .collect::<Result<_>>()?;
    if let HomeAsk::Ask(confirm) = ask {
        confirm_home_files(&root, &bytes, &published, confirm)?;
    }
    let mut reverted: Vec<String> = Vec::new();
    let mut skipped = Vec::new();
    for (i, (entry, target)) in published.iter().enumerate() {
        let step = || -> Result<bool> {
            let current = read_opt(target)?;
            let current_digest = current.as_deref().map(crate::digest);
            if current_digest.as_deref() != entry.after_sha256.as_deref() {
                return Ok(false);
            }
            match &entry.before_sha256 {
                None => {
                    // The request created this file; reverting means removing it.
                    fs::remove_file(target).map_err(|_| "target remove failed")?;
                }
                Some(before_digest) => {
                    let bytes = read_opt(&before_bytes_path(&root, receipt_id, &entry.path)?)?
                        .ok_or("receipt backup not found; inspect before recovering")?;
                    if crate::digest(&bytes) != *before_digest {
                        return Err(
                            "receipt backup digest mismatch; inspect before recovering".into()
                        );
                    }
                    // The stage-time re-check compares against the file's current bytes, so
                    // a change between the digest check and the rename still refuses.
                    publish_replace(target, current.as_deref(), &bytes)?;
                }
            }
            Ok(true)
        };
        match step() {
            Ok(true) => reverted.push(entry.path.clone()),
            Ok(false) => {
                skipped.push(json!({"path": entry.path, "reason": "user_changed_since_apply"}))
            }
            // Nothing changed yet: the plain refusal is the whole truth.
            Err(e) if reverted.is_empty() => return Err(e),
            // Part of the request is already reverted (Issue #2072): say exactly what.
            Err(e) => {
                let skipped_list: Vec<String> = skipped
                    .iter()
                    .map(|s| {
                        format!(
                            "{}: {}",
                            s["path"].as_str().unwrap_or(""),
                            s["reason"].as_str().unwrap_or("")
                        )
                    })
                    .collect();
                let rest: Vec<&str> = published[i + 1..]
                    .iter()
                    .map(|(e, _)| e.path.as_str())
                    .collect();
                return Err(format!(
                    "partial apply: recover {receipt_id} reverted [{}]; failed at {}: {e}; skipped [{}]; not attempted [{}]",
                    reverted.join(", "),
                    entry.path,
                    skipped_list.join(", "),
                    rest.join(", "),
                ));
            }
        }
    }
    Ok(json!({
        "state": if reverted.is_empty() { "nothing_to_revert" } else { "reverted" },
        "receipt": receipt_id,
        "operation": receipt.operation,
        "reverted": reverted,
        "skipped": skipped,
        "host_verified": false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_metadata_sentence_with_a_raw_os_error_keeps_the_io_classification() {
        let message = format!(
            "target metadata unavailable ({})",
            std::io::Error::from_raw_os_error(5)
        );
        assert!(message.contains("target metadata unavailable"));
        assert_eq!(
            crate::contract::classify(&message),
            crate::contract::Kind::Io
        );
        assert!(crate::contract::Kind::Io.retryable());
    }

    #[test]
    fn the_retry_passes_the_first_success_through_and_returns_other_errors_at_once() {
        let mut calls = 0;
        let ok: std::io::Result<u32> = retrying_transient(|| {
            calls += 1;
            Ok(7)
        });
        assert_eq!(ok.unwrap(), 7);
        assert_eq!(calls, 1);
        let mut calls = 0;
        let err: std::io::Result<u32> = retrying_transient(|| {
            calls += 1;
            Err(std::io::Error::from_raw_os_error(5))
        });
        assert!(err.is_err());
        assert_eq!(calls, 1);
    }

    /// A file above the limit of a replace is refused with its own message. The message names
    /// the limit, is not the stale-plan phrase (a size is not a changed target: the contract
    /// classes "changed during apply" as `stale_plan`) and leaves no temporary file behind.
    #[test]
    fn a_replace_over_the_size_limit_names_the_limit() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("big.json");
        fs::write(&path, vec![b'x'; RECEIPT_LIMIT as usize + 1]).unwrap();
        let err = publish_replace(&path, Some(&b"x"[..]), b"small").unwrap_err();
        assert!(err.contains("262144"), "{err}");
        assert!(!err.contains("changed"), "{err}");
        assert!(!err.contains("stale"), "{err}");
        assert_eq!(
            crate::contract::classify(&err),
            crate::contract::Kind::InvalidInput,
            "{err}"
        );
        let left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, [std::ffi::OsString::from("big.json")], "{left:?}");
    }

    /// The limit-aware replace honours the limit its caller names: a file above the default of
    /// 256 KiB is replaced under a larger limit, a file exactly at the limit is replaced, and one
    /// byte over it is refused with the limit in the message and nothing left behind.
    #[test]
    fn a_replace_with_its_own_limit_stops_exactly_one_byte_over() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("receipt.json");
        let above_default = vec![b'x'; RECEIPT_LIMIT as usize + 10];
        fs::write(&path, &above_default).unwrap();
        publish_replace_limited(&path, Some(&above_default), b"a", RECEIPT_LIMIT * 4).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"a");

        let at_limit = vec![b'y'; 16];
        fs::write(&path, &at_limit).unwrap();
        publish_replace_limited(&path, Some(&at_limit), b"b", 16).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"b");

        let over = vec![b'z'; 17];
        fs::write(&path, &over).unwrap();
        let err = publish_replace_limited(&path, Some(&over), b"c", 16).unwrap_err();
        assert_eq!(err, "target larger than 16 bytes; refused");
        assert_eq!(fs::read(&path).unwrap(), over, "the file is untouched");
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [std::ffi::OsString::from("receipt.json")]);
    }

    /// A changed target is still a changed target: the size message is only for a size.
    #[test]
    fn a_target_that_changed_is_still_reported_as_changed() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("t.json");
        fs::write(&path, b"now").unwrap();
        let err = publish_replace(&path, Some(&b"before"[..]), b"after").unwrap_err();
        assert_eq!(err, "target changed during apply; temporary file discarded");
    }

    /// #2936 R-fix (audit mutant M16): the walk stops at the project root. When the removal
    /// empties every folder up to it, the root stays, and so does what sits beside it. The
    /// writers always leave a state folder in the root, so only a direct call reaches this edge.
    #[test]
    fn prune_empty_dirs_keeps_the_project_root_and_its_siblings() {
        let parent = tempfile::TempDir::new().unwrap();
        let root = parent.path().join("project");
        let sibling = parent.path().join("sibling");
        fs::create_dir_all(root.join(".agents/skills/moai")).unwrap();
        fs::create_dir_all(&sibling).unwrap();

        prune_empty_dirs(&root.join(".agents/skills/moai"), &root);
        assert!(!root.join(".agents").exists(), "the emptied folders go");
        assert!(root.is_dir(), "the project root was removed");
        assert!(sibling.is_dir(), "a sibling of the root was removed");

        // A start at the root itself removes nothing.
        prune_empty_dirs(&root, &root);
        assert!(root.is_dir(), "the project root was removed");
    }

    /// SPEC-20261202-apply-recover-home REQ-3: a tool folder that is a link leading nowhere yet
    /// is judged where the link points, also when its name is written with a trailing separator
    /// (a variable may hold it that way).
    #[cfg(unix)]
    #[test]
    fn a_dangling_link_is_followed_with_and_without_a_trailing_separator() {
        let base = tempfile::TempDir::new().unwrap();
        let project = base.path().join("project");
        fs::create_dir(&project).unwrap();
        let link = base.path().join("config");
        std::os::unix::fs::symlink(project.join("missing"), &link).unwrap();
        let slashed = link.join("");
        assert!(slashed.to_str().unwrap().ends_with('/'), "{slashed:?}");

        let anchor = disk_id(&project).unwrap().unwrap();
        for spelled in [link, slashed] {
            let place = Place::of(&spelled).expect("a dangling link can be told");
            assert_eq!(place.anchor, anchor, "{spelled:?}");
            assert_eq!(place.missing, [OsString::from("missing")], "{spelled:?}");
            let below = project.join("missing/settings.json");
            assert!(place.may_hold(&project, &below), "{spelled:?}");
            let beside = project.join("other/settings.json");
            assert!(!place.may_hold(&project, &beside), "{spelled:?}");
        }
    }

    #[test]
    fn three_way_decisions() {
        // The eight rows of the decision table (REQ-01B-01).
        assert_eq!(decide(None, None, Some("new")), Decision::Apply); // create
        assert_eq!(
            decide(Some("old"), Some("old"), Some("new")),
            Decision::Apply
        ); // clean update
        assert_eq!(decide(None, Some("x"), Some("x")), Decision::KeepCurrent);
        assert_eq!(
            decide(Some("old"), Some("user"), Some("old")),
            Decision::KeepCurrent
        ); // user edit is final
        assert_eq!(
            decide(Some("old"), Some("new"), Some("new")),
            Decision::KeepCurrent
        ); // already applied
        assert_eq!(decide(None, Some("user"), Some("new")), Decision::Conflict);
        assert_eq!(
            decide(Some("old"), Some("user"), Some("new")),
            Decision::Conflict
        ); // user edit + template change
        assert_eq!(decide(Some("old"), None, Some("new")), Decision::Conflict);
    }

    #[test]
    fn relative_paths_are_bounded() {
        assert!(relative_ok("skills/moai/workflows/"));
        assert!(relative_ok(crate::project_state!(
            "manifests/generation.json"
        )));
        assert!(!relative_ok("/abs"));
        assert!(!relative_ok("../up"));
        assert!(!relative_ok("a/../b"));
        assert!(!relative_ok("C:\\x"));
        assert!(!relative_ok(""));
    }

    #[test]
    fn request_ids_are_file_name_safe() {
        let id = new_request_id("agents.apply", "sha256:0123456789abcdef");
        assert!(id.starts_with("agents-apply-0123456789ab-"));
        assert!(receipt_id_ok(&id));
        assert!(!receipt_id_ok("../escape"));
        assert!(!receipt_id_ok(""));
    }

    /// The `<receipt>` stand-in of a HOME write is not a file name on Windows (`<` and `>`), so a
    /// look at it ends there in os error 123 and stops every apply that lists its receipt. The
    /// stand-in is "not there" without a look, and the folder it will be created in is what is
    /// judged. The target of this test is a folder, so a look at it is an error on every
    /// platform ("not a bounded regular file"); a name below a file would be "not found" on
    /// Windows and no error there, so that is not the stand-in used here.
    #[test]
    fn a_receipt_placeholder_is_never_looked_at() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("receipts");
        let target = folder.join("stand-in");
        fs::create_dir_all(&target).unwrap();
        let write = |placeholder| HomeWrite {
            action: "create",
            name: "receipts/<receipt>".to_string(),
            target: target.clone(),
            placeholder,
        };
        assert!(
            read_opt(&target).is_err(),
            "the stand-in of this test fails when it is looked at"
        );
        assert!(matches!(write(true).current(), Ok(None)), "not there");
        assert_eq!(write(true).place(), folder.as_path(), "its folder");
        assert!(
            write(false).current().is_err(),
            "a file that is no placeholder is still looked at"
        );
        assert_eq!(write(false).place(), target.as_path());
    }

    #[test]
    fn the_receipt_write_is_a_placeholder_in_the_receipt_folder() {
        let project = tempfile::tempdir().unwrap();
        let write = HomeWrite::receipt(project.path()).unwrap();
        assert!(write.placeholder);
        assert_eq!(write.place(), receipts_dir(project.path()).unwrap());
        assert!(matches!(write.current(), Ok(None)));
        assert!(write.name.ends_with("/<receipt>"), "{}", write.name);
        let file = HomeWrite::at(project.path(), "replace", ".moai/project.yaml");
        assert!(!file.placeholder);
    }

    #[test]
    fn recover_guard_blocks_go_and_receipt_paths() {
        // An earlier-root project (an earlier `.moai-cli`, no `.moai/` marker): `.moai` is Go
        // state.
        let legacy = tempfile::tempdir().unwrap();
        fs::create_dir(legacy.path().join(".moai-cli")).unwrap();
        let g = |rel: &str| guard_recoverable_path(legacy.path(), rel);
        assert!(g("AGENTS.md").is_ok());
        assert!(g(".moai-cli/manifests/generation.json").is_ok());
        assert!(g(".moai/state/x.json").is_err());
        assert!(g(".moai").is_err());
        assert!(g(".moai-cli/receipts/x.json").is_err());
        assert!(g("/abs").is_err());
        assert!(g("a/../b").is_err());
    }

    #[test]
    fn recover_guard_in_a_moai_state_project() {
        // #2725 S2b: with a valid marker `.moai/` is this generation's state: its files are
        // recoverable, both receipt stores are not.
        let p = tempfile::tempdir().unwrap();
        fs::create_dir_all(p.path().join(".moai")).unwrap();
        fs::write(
            p.path().join(".moai/moai-cli.json"),
            r#"{"schema_version":1,"generation":"moai-cli"}"#,
        )
        .unwrap();
        let g = |rel: &str| guard_recoverable_path(p.path(), rel);
        assert!(g(".moai/manifests/generation.json").is_ok());
        assert!(g(".moai/receipts/x.json").is_err());
        assert!(g(".moai/receipts").is_err());
        assert!(g(".moai-cli/receipts/x.json").is_err());
        assert_eq!(receipts_rel(p.path()), ".moai/receipts");
    }

    /// A file of this checkout, read at run time. The two scans below read text, so each names what
    /// it looks for and fails when that is gone. They live here and not in
    /// `tests/go_state_cli.rs`: a test file that names the manifest folder joins the repository
    /// scan list (`tools/repo_scans.json`), and the lines of that list are not this change's.
    fn checkout_text(rel: &str) -> String {
        fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap()
    }

    /// Every `.rs` file under `dir` (relative to the manifest folder), as `(path, text)`.
    fn checkout_rust_files(dir: &str) -> Vec<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut out = Vec::new();
        let mut stack = vec![std::path::PathBuf::from(dir)];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(root.join(&d)).unwrap() {
                let rel = d.join(e.unwrap().file_name());
                if root.join(&rel).is_dir() {
                    stack.push(rel);
                } else if rel.extension().is_some_and(|x| x == "rs") {
                    let text = fs::read_to_string(root.join(&rel)).unwrap();
                    out.push((rel.display().to_string(), text));
                }
            }
        }
        out
    }

    /// Condition 1 of the switch (SPEC-20261125-slow-test-top2 REQ-4 and REQ-5): no release build
    /// compiles a read of its name. Every line of `src/` that names it outside a comment sits in a
    /// function that carries `#[cfg(debug_assertions)]` directly above it (doc lines and other
    /// attributes may stand between). The scan needs at least one such line, so a deleted switch
    /// does not pass by having nothing to check. Notations it does not follow, and so a reader of
    /// this scan has to know: a function with another visibility than the three it lists, a read
    /// inside a `const fn` (it is credited to the function above it), and a name built by
    /// `concat!` or held in a module constant.
    #[test]
    fn the_publish_sync_switch_is_read_only_by_a_debug_build_function() {
        let name = ["MOAI_TEST", "PUBLISH", "SYNC"].join("_");
        let mut reads = 0;
        for (path, text) in checkout_rust_files("src") {
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                if !line.contains(&name) || line.trim_start().starts_with("//") {
                    continue;
                }
                reads += 1;
                let f = (0..=i)
                    .rev()
                    .find(|&j| {
                        let t = lines[j].trim_start();
                        t.starts_with("fn ")
                            || t.starts_with("pub fn ")
                            || t.starts_with("pub(crate) fn ")
                    })
                    .unwrap_or_else(|| {
                        panic!("{path}:{}: the switch is read outside a function", i + 1)
                    });
                let mut debug_only = false;
                for above in lines[..f].iter().rev() {
                    let t = above.trim_start();
                    if t.starts_with("#[") || t.starts_with("///") {
                        debug_only |= t == "#[cfg(debug_assertions)]";
                    } else {
                        break;
                    }
                }
                assert!(
                    debug_only,
                    "{path}:{}: a release build compiles this read of the switch; put it in a function with #[cfg(debug_assertions)]",
                    i + 1
                );
            }
        }
        assert!(reads >= 1, "the switch is not read anywhere in src/");
    }

    /// REQ-5: a release build keeps both syncs. Its `publish_sync_skipped` is the one under
    /// `#[cfg(not(debug_assertions))]`, which a test build does not compile, so the scan reads the
    /// text: its body is `false` and nothing else, and the two `sync_all` calls of `stage` and
    /// `sync_parent` are still there, once each, above this test module.
    #[test]
    fn a_release_build_keeps_both_publish_syncs() {
        let source = checkout_text("src/apply.rs");
        let code = &source[..source
            .find("#[cfg(test)]\nmod tests {")
            .expect("the unit test module")];
        let head = "#[cfg(not(debug_assertions))]\nfn publish_sync_skipped() -> bool {\n";
        let at = code
            .find(head)
            .expect("the release build's publish_sync_skipped")
            + head.len();
        let body = &code[at..at + code[at..].find("\n}").expect("end of the function")];
        assert_eq!(
            body.trim(),
            "false",
            "the release build's publish_sync_skipped must be `false`"
        );
        assert_eq!(code.matches(head).count(), 1, "one release function");
        for call in ["file.sync_all()", "dir.sync_all()"] {
            assert_eq!(code.matches(call).count(), 1, "{call} must stay, once");
        }
        assert_eq!(
            code.matches("if publish_sync_skipped() {").count(),
            2,
            "the two syncs are skipped only through publish_sync_skipped"
        );
    }

    /// Condition 3 of the switch (REQ-6): only the receipt-size test hands the switch to a
    /// command. In all of `tests/` the name is spelled once, in the `UNSYNCED` list of
    /// `tests/go_state_cli.rs`; `UNSYNCED` is used by the two calls of the receipt-size test and
    /// by nothing else, and its body gives it to both commands that save the receipt.
    #[test]
    fn only_the_receipt_size_test_gives_the_commands_the_switch() {
        let name = ["MOAI_TEST", "PUBLISH", "SYNC"].join("_");
        let list = "UNSYNCED";
        let code_lines = |text: &str, word: &str| {
            text.lines()
                .filter(|l| !l.trim_start().starts_with("//") && l.contains(word))
                .count()
        };
        for (path, text) in checkout_rust_files("tests") {
            let (names, uses) = (code_lines(&text, &name), code_lines(&text, list));
            if path.replace('\\', "/") == "tests/go_state_cli.rs" {
                assert_eq!(names, 1, "{path} spells the switch once, in the list");
                assert_eq!(
                    uses, 3,
                    "{path}: the list and its two uses in the receipt-size test, nothing else"
                );
            } else {
                assert_eq!((names, uses), (0, 0), "{path} must not carry the switch");
            }
        }
        let me = checkout_text("tests/go_state_cli.rs");
        let start = me
            .find("fn a_receipt_above_256_kib_reverts_completely()")
            .expect("the receipt-size test");
        let body = &me[start..start + me[start..].find("\n}\n").expect("end of the test")];
        for call in ["apply_env(", "revert_env("] {
            let at = body
                .find(call)
                .unwrap_or_else(|| panic!("the receipt-size test does not call {call}"));
            let args_end = body[at..].find(");").expect("end of the call") + at;
            assert!(
                body[at..args_end].contains(list),
                "{call} in the receipt-size test does not carry {list}"
            );
        }
        assert_eq!(code_lines(body, list), 2, "both uses sit in the test body");
    }

    /// SPEC-20261124-identity-home-arg AC-18 (REQ-20, REQ-21, REQ-29): the receipt resolves the
    /// identity with the environment HOME. Under a HOME whose state root is a symlink the
    /// resolver refuses and both ids are recorded as null; under a sound HOME both are there.
    /// The test re-runs itself in a child process once per HOME.
    #[cfg(unix)]
    #[test]
    fn home_arg_rest_apply_receipt_records_no_ids_under_a_linked_home() {
        use crate::layout::home_arg_tests::{
            child_var, init_repo, run_in_child_of, symlinked_home,
        };
        const CHILD_PROJECT: &str = "MOAI_APPLY_TEST_PROJECT";
        const CHILD_EXPECT: &str = "MOAI_APPLY_TEST_EXPECT";
        let test = "home_arg_rest_apply_receipt_records_no_ids_under_a_linked_home";
        let (Some(project), Some(expect)) = (child_var(CHILD_PROJECT), child_var(CHILD_EXPECT))
        else {
            let dir = tempfile::tempdir().unwrap();
            let project = dir.path().join("project");
            fs::create_dir(&project).unwrap();
            init_repo(&project);
            let linked = symlinked_home(dir.path());
            let sound = dir.path().join("sound");
            fs::create_dir(&sound).unwrap();
            for (home, expect) in [(&linked, "none"), (&sound, "ids")] {
                run_in_child_of(
                    module_path!(),
                    test,
                    Some(&std::ffi::OsString::from(home.as_os_str())),
                    &[(CHILD_PROJECT, &project), (CHILD_EXPECT, Path::new(expect))],
                );
            }
            return;
        };
        let receipt = Receipt::new("req-1", "apply.test", &project);
        let ids = (receipt.clone_id.is_some(), receipt.workspace_id.is_some());
        let want = expect == Path::new("ids");
        assert_eq!(ids, (want, want), "{expect:?}: {receipt:?}");
    }

    /// The verbatim device prefix of a canonical root strips once, at the start: only
    /// the leading `\\?\` goes (the pure-text helper of [`root_of`], the same rule
    /// install.rs's `plain_windows_path` applies to the receipt's `binary_path`).
    #[test]
    fn the_verbatim_device_prefix_strips_once_at_the_start_of_a_canonical_root() {
        assert_eq!(
            plain_root_text(r"\\?\C:\Users\x\project"),
            r"C:\Users\x\project"
        );
    }

    /// The verbatim UNC form keeps a leading double backslash: only `?\UNC\` goes.
    #[test]
    fn the_verbatim_unc_form_becomes_a_leading_double_backslash() {
        assert_eq!(
            plain_root_text(r"\\?\UNC\server\share\project"),
            r"\\server\share\project"
        );
    }

    /// The strip reads only the start of the text: a `\\?\` shape past the start is
    /// content, not a prefix, and a plain path comes back unchanged.
    #[test]
    fn a_prefix_shape_past_the_start_and_a_plain_path_are_content() {
        assert_eq!(plain_root_text(r"C:\unc?\project"), r"C:\unc?\project");
        assert_eq!(
            plain_root_text(r"C:\dir\\?\weird.exe"),
            r"C:\dir\\?\weird.exe"
        );
        assert_eq!(
            plain_root_text(r"C:\Users\x\project"),
            r"C:\Users\x\project"
        );
    }

    /// SPEC-20261210-windows-plain-root AC-1: a real canonical directory comes back in the
    /// plain form, so a repo-relative forward-slash target joined onto it is "not found" and
    /// never a syntax error (os error 123 on a verbatim path). The same location as the
    /// canonical path on every OS.
    #[test]
    fn canonical_plain_returns_a_root_that_takes_a_slash_join() {
        let dir = tempfile::tempdir().unwrap();
        let root = canonical_plain(dir.path()).unwrap();
        assert!(
            !root.to_string_lossy().starts_with(r"\\?\"),
            "verbatim prefix kept: {root:?}"
        );
        let missing = root.join("manifests/profile-baseline.json");
        let err = fs::symlink_metadata(&missing).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound, "{err}");
        assert_eq!(
            root.canonicalize().unwrap(),
            dir.path().canonicalize().unwrap()
        );
        assert!(canonical_plain(&dir.path().join("absent")).is_err());
    }

    /// SPEC-20261210-windows-plain-root AC-1: `target` hands back a path without the verbatim
    /// prefix even when its root arrives with one, so the slash targets stay valid on Windows.
    #[test]
    fn canonical_plain_target_keeps_no_verbatim_prefix_when_the_root_arrives_with_one() {
        let verbatim = Path::new(r"\\?\C:\moai-test-root-that-does-not-exist");
        let path = target(verbatim, "manifests/profile-baseline.json").unwrap();
        assert!(
            !path.to_string_lossy().starts_with(r"\\?\"),
            "verbatim prefix kept: {path:?}"
        );
        assert!(path.ends_with("profile-baseline.json"));
    }

    /// SPEC-20261210-windows-plain-root AC-3: the refusal names the path and still reads as `io`.
    #[test]
    fn target_metadata_message_names_the_path_and_keeps_the_io_classification() {
        let error = std::io::Error::from_raw_os_error(5);
        let message = metadata_unavailable(&error, Path::new("project/manifests/profile.json"));
        assert!(
            message.starts_with("target metadata unavailable ("),
            "{message}"
        );
        assert!(
            message.contains("project/manifests/profile.json"),
            "{message}"
        );
        assert_eq!(
            crate::contract::classify(&message),
            crate::contract::Kind::Io
        );
    }
}
