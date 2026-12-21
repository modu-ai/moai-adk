//! Installation receipts and read-only install inspection (Issue #1998, 04-A).
//!
//! A receipt records one installed moai-cli binary under
//! `~/.moai/installations/<install_id>.json` (REQ-04A-01). `install_id` is the
//! lowercase hex sha256 of the canonical absolute binary path
//! (`sha256-canonical-path-hex-v0`); hex only, so the file name is valid on Windows too
//! (identity's `sha256-canonical-path-v0` id carries a `sha256:` prefix that NTFS
//! rejects in a file name). Self-identification (REQ-04A-03) matches BOTH the receipt's
//! `binary_path` (its `~` token expanded against the current home) and its
//! `binary_sha256` against `std::env::current_exe`; a path match with a digest mismatch
//! is reported as `stale_receipt` and never rewritten here (REQ-04A-06; the explicit
//! update path belongs to 04-B). Nothing in this module writes to the Go generation's
//! `.moai/`, `~/.moai/` or `~/go/bin/moai`: `inspect` reports existence booleans for the
//! folders (REQ-04A-04) and, since #2791, runs each `moai` candidate (PATH, the Go install
//! places) once with `--version` to tell Rust from Go.
//!
//! The Go generation's updater selection rules are characterized in
//! `tests/install_cli.rs` against the recorded feed `tests/fixtures/go-releases-sample.json`;
//! none of that logic is implemented here.

use crate::contract::PROTOCOL_VERSION;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, String>;

/// Same bound as the profile files in lib.rs; receipts are smaller still.
const RECEIPT_LIMIT: u64 = 65536;
/// A release binary may legitimately be tens of MiB; this only refuses absurd inputs.
const BINARY_HASH_LIMIT: u64 = 512 * 1024 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// The probe limit in force. Debug builds take `MOAI_TEST_PROBE_TIMEOUT_MS=<1..=5000>`
/// instead, so a test fixes the budget rather than waiting on the wall clock (#2808 audit
/// B1, `verify.md`); release builds never read it.
fn probe_timeout() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("MOAI_TEST_PROBE_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| (1..=5000).contains(ms))
    {
        return Duration::from_millis(ms);
    }
    PROBE_TIMEOUT
}
/// After a timed-out probe is killed, how long its already printed output is still awaited.
const PROBE_GRACE: Duration = Duration::from_millis(200);
/// `--version` output beyond this is discarded (drained, not stored).
const PROBE_STDOUT_CAP: usize = 4096;
/// The only `PATH` a `--version` probe sees (#2800 audit B1).
const PROBE_PATH: &str = if cfg!(windows) {
    r"C:\Windows\System32"
} else {
    "/usr/bin:/bin"
};
/// The longest `--version` first line reported (characters); the rest is cut.
const PROBE_LINE_CAP: usize = 200;
/// Every `moai` beyond this many candidates is counted, not probed (#2791 AC-2).
const CANDIDATE_LIMIT: usize = 64;
/// How `install_id` is derived; recorded in `inspect` output and docs/rust-product-path.md.
const INSTALL_ID_DERIVATION: &str = "sha256-canonical-path-hex-v0";

/// Identity fields fixed by REQ-04A-01; the schema refuses anything else on read. Version 2
/// (SPEC-20261203-build-commit-metadata REQ-5) adds `build_commit`; the reader accepts
/// versions 1 and 2 (REQ-6) and refuses every other version.
pub const RECEIPT_SCHEMA_VERSION: u32 = 2;
pub const PRODUCT: &str = "moai-cli";
pub const GENERATION: &str = "rust-rc";

/// One installed moai-cli binary (REQ-04A-01). Unknown keys are refused on read; no
/// field may carry a credential-shaped value (each of the shared `SECRET_SHAPES` anywhere, list of
/// the profile filter).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct InstallReceipt {
    pub schema_version: u32,
    pub product: String,
    pub generation: String,
    pub channel: String,
    pub version: String,
    /// Absolute path of the installed binary; the user home is normalized to the `~` token.
    pub binary_path: String,
    /// `sha256:<64 lowercase hex>` of the binary bytes (lib.rs `digest` form).
    pub binary_sha256: String,
    /// The commit this binary was built from (SPEC-20261203-build-commit-metadata REQ-5):
    /// the same string `--version` shows — 40 lowercase hex, optionally `-dirty`. `None`
    /// for a build that could not name one. `default` keeps version-1 receipts (written
    /// without the field) readable (REQ-6).
    #[serde(default)]
    pub build_commit: Option<String>,
    pub installer_owner: InstallerOwner,
    pub protocol_version: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum InstallerOwner {
    Direct,
    Cargo,
    Homebrew,
    Msi,
    Unknown,
}

/// What `plan_receipt` hands to `record_receipt`: the receipt plus its file identity.
#[derive(Clone, Debug)]
pub struct ReceiptPlan {
    pub install_id: String,
    pub receipt: InstallReceipt,
}

fn valid_sha256_field(s: &str) -> bool {
    s.len() == 71
        && s.starts_with("sha256:")
        && s[7..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Every shape anywhere, `sk-` included (C-90 audit N2): the rule of `channel` and `version`,
/// short words where a false match costs nothing a person typed.
fn secret_shaped(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    crate::SECRET_SHAPES
        .iter()
        .any(|shape| lower.contains(shape))
}

fn no_control(s: &str) -> bool {
    !s.chars().any(char::is_control)
}

/// channel/version: short portable words, no separators, no credential shapes.
fn portable_word(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 64 && no_control(s) && !secret_shaped(s)
}

fn is_windows_absolute(s: &str) -> bool {
    let b = s.as_bytes();
    // A leading double backslash is the UNC rooted form (SPEC-20261209-install-verbatim-path
    // AC-1): the stripped UNC variant of a real install location must validate. The secret
    // and control rules below are unchanged by this.
    (b.len() >= 2 && b[0] == b'\\' && b[1] == b'\\')
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && (b[2] == b'\\' || b[2] == b'/'))
}

/// The rule of `binary_path`: a folder such as `disk-1` or `task-board` is no key, so `sk-`
/// counts only at a word start (`crate::secret_shaped`) or right after a percent escape such as
/// `%3D` (C-90 audit N2). Every other shape still counts anywhere.
fn secret_shaped_path(s: &str) -> bool {
    // Lowering ASCII keeps every byte position, so an index of the copy is one of `s`.
    crate::secret_shaped(s)
        || s.to_ascii_lowercase().match_indices("sk-").any(|(i, _)| {
            matches!(
                &s.as_bytes()[..i],
                [.., b'%', high, low] if high.is_ascii_hexdigit() && low.is_ascii_hexdigit()
            )
        })
}

/// `binary_path` is a path by design, so unlike `portable` it allows `/`, `~/` and a
/// Windows drive prefix — but still refuses credential shapes and control characters.
fn valid_binary_path(s: &str) -> bool {
    let rooted = s == "~" || s.starts_with("~/") || s.starts_with('/') || is_windows_absolute(s);
    rooted && s.len() <= 2048 && no_control(s) && !secret_shaped_path(s)
}

/// RFC3339 UTC second precision, `YYYY-MM-DDTHH:MM:SSZ` — the only form this module writes.
fn rfc3339(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
        && (b[10] == b'T' || b[10] == b't')
        && b[11..13].iter().all(u8::is_ascii_digit)
        && b[13] == b':'
        && b[14..16].iter().all(u8::is_ascii_digit)
        && b[16] == b':'
        && b[17..19].iter().all(u8::is_ascii_digit)
        && (b[19] == b'Z' || b[19] == b'z')
}

/// Validates a receipt against REQ-04A-01; serde has already refused unknown keys.
pub fn validate_receipt(r: &InstallReceipt) -> Result<()> {
    // REQ-6 (SPEC-20261203-build-commit-metadata): version 1 (written before
    // `build_commit`) and version 2 (with it) both read; any other version refuses.
    if (r.schema_version != 1 && r.schema_version != RECEIPT_SCHEMA_VERSION)
        || r.product != PRODUCT
        || r.generation != GENERATION
        || r.protocol_version != PROTOCOL_VERSION
        || !portable_word(&r.channel)
        || !portable_word(&r.version)
        || !valid_binary_path(&r.binary_path)
        || !valid_sha256_field(&r.binary_sha256)
        || r.build_commit
            .as_deref()
            .is_some_and(|value| !crate::build_commit::well_formed(value))
        || !rfc3339(&r.created_at)
        || !rfc3339(&r.updated_at)
    {
        return Err("invalid installation receipt; no values were logged".into());
    }
    Ok(())
}

fn rfc3339_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    // Howard Hinnant's civil_from_days, the standard days->Y/M/D conversion.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Replaces a leading home prefix with the `~` token (REQ-04A-01). Both inputs must be
/// canonical; when the binary lives outside the home the absolute path is kept as is.
fn normalize_home(canonical_home: &Path, canonical_exe: &Path) -> Result<String> {
    let abs = canonical_exe
        .to_str()
        .ok_or("non UTF-8 binary path")?
        .to_string();
    let home = canonical_home.to_str().ok_or("non UTF-8 home path")?;
    if let Some(rest) = abs.strip_prefix(home) {
        if rest.is_empty() {
            return Ok("~".into());
        }
        if rest.starts_with('/') || rest.starts_with('\\') {
            return Ok(format!("~{rest}"));
        }
    }
    Ok(abs)
}

/// Strips, once and only at the start, the verbatim prefixes `fs::canonicalize` returns on
/// Windows (SPEC-20261209-install-verbatim-path REQ-1): the device form (`\\?\C:\...`) loses
/// the prefix, the UNC form (`\\?\UNC\srv\share\...`) keeps its leading double backslash.
/// Any other path returns unchanged, so the receipt validates ordinary rooted paths and two
/// spellings of one location strip to one string (REQ-2). Shared with the other product
/// sites that hand a canonicalized path to git or compare it against one (C-893).
pub(crate) fn plain_windows_path(path: &str) -> std::borrow::Cow<'_, str> {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        // The leading two backslashes are the UNC form's own; only `?\UNC\` goes.
        return std::borrow::Cow::Owned(format!(r"\\{rest}"));
    }
    std::borrow::Cow::Borrowed(path.strip_prefix(r"\\?\").unwrap_or(path))
}

/// [`plain_windows_path`] for a [`Path`]: what `fs::canonicalize` answers, spelled without the
/// Windows verbatim prefix, so the path can be stored, shown, compared with the spelling git
/// reports and used as a command argument (C-986). A path with non-UTF-8 bytes has no verbatim
/// prefix (the prefix is ASCII) and comes back exactly as it was; on unix every path does.
pub(crate) fn plain_path(path: &Path) -> PathBuf {
    match path.to_str() {
        Some(text) => PathBuf::from(plain_windows_path(text).into_owned()),
        None => path.to_path_buf(),
    }
}

/// `fs::canonicalize` with the verbatim prefix stripped ([`plain_path`]): the one spelling of
/// "the real path of this folder" a product site keeps or compares (C-986).
pub(crate) fn canonical_plain(path: &Path) -> std::io::Result<PathBuf> {
    fs::canonicalize(path).map(|real| plain_path(&real))
}

/// Expands a receipt's `~` token against `home`, for comparison only.
fn expand_home(home: &Path, stored: &str) -> PathBuf {
    if stored == "~" {
        home.to_path_buf()
    } else if let Some(rest) = stored.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(stored)
    }
}

pub(crate) fn sha256_file(path: &Path) -> Result<String> {
    let meta = fs::metadata(path).map_err(|_| "binary metadata unavailable")?;
    if !meta.is_file() {
        return Err("binary path is not a regular file".into());
    }
    if meta.len() > BINARY_HASH_LIMIT {
        return Err("binary exceeds the hashing size limit".into());
    }
    let mut file = fs::File::open(path).map_err(|_| "binary read failed")?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|_| "binary read failed")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("sha256:{:x}", hasher.finalize()))
}

/// The identity path's per-run digest cache (SPEC-20261202-update-identity-hash-cache D-1):
/// process memory only — nothing on disk, nothing shared across processes. One entry per
/// whole-file hash the identity path performed this run, with the file identity key it was
/// proven under.
static IDENTITY_CACHE: Mutex<Vec<IdentityDigest>> = Mutex::new(Vec::new());

/// One whole-file digest the identity path computed this run, and the file identity key it
/// was proven under.
struct IdentityDigest {
    key: IdentityKey,
    digest: String,
}

/// The file identity a cached digest may be reused under: the canonical path, size and mtime
/// captured with the hash, and on Unix the device and inode. Every element is compared again
/// before a reuse; a mismatch in any one means the bytes may have changed, so the lookup is
/// a miss and the identity path takes the full fresh hash (REQ-2, REQ-3).
#[derive(PartialEq)]
struct IdentityKey {
    path: PathBuf,
    size: u64,
    mtime: SystemTime,
    #[cfg(unix)]
    dev: u64,
    #[cfg(unix)]
    ino: u64,
}

impl IdentityKey {
    /// Whether the digest cached under this key may be served for a file now measured as
    /// `now`: the same file — the same canonical path, or on Unix the same device and inode
    /// (one file under two names, the installed hardlink layout) — whose size and mtime are
    /// still the ones captured with the hash (D-2).
    fn serves(&self, now: &IdentityKey) -> bool {
        self.size == now.size
            && self.mtime == now.mtime
            && (self.path == now.path || same_inode_key(self, now))
    }
}

#[cfg(unix)]
fn same_inode_key(a: &IdentityKey, b: &IdentityKey) -> bool {
    a.dev == b.dev && a.ino == b.ino
}

#[cfg(not(unix))]
fn same_inode_key(_: &IdentityKey, _: &IdentityKey) -> bool {
    false
}

/// The identity key of the file at `path` as it is right now: the canonical path, size and
/// mtime, and on Unix the device and inode. `None` when the file cannot be measured, which
/// leaves nothing proven and nothing cached.
fn identity_key(path: &Path) -> Option<IdentityKey> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt as _;
    let path = fs::canonicalize(path).ok()?;
    let meta = fs::metadata(&path).ok()?;
    let mtime = meta.modified().ok()?;
    Some(IdentityKey {
        path,
        size: meta.len(),
        mtime,
        #[cfg(unix)]
        dev: meta.dev(),
        #[cfg(unix)]
        ino: meta.ino(),
    })
}

/// The digest of `path` served from this run's identity cache, if one is proven fresh: the
/// cache must hold an entry and the file's key must still match it (D-2). Nothing cached, or
/// a key mismatch, is a miss and takes the full fresh hash.
fn cached_identity_digest(path: &Path) -> Option<String> {
    let Ok(cache) = IDENTITY_CACHE.lock() else {
        return None;
    };
    if cache.is_empty() {
        return None;
    }
    // @cc:careful: this seam runs BEFORE the key is stat-ed and compared, never after — the
    // whole point (tests/update_identity_cache.rs AC-2) is that the comparison sees the file
    // the seam changed and falls back to the fresh hash.
    test_identity_before_reuse();
    let now = identity_key(path)?;
    cache
        .iter()
        .find(|entry| entry.key.serves(&now))
        .map(|entry| entry.digest.clone())
}

/// The whole-file sha256 of `path` the way the identity path always computed it, cached for
/// the rest of this run when the file's key survives the hash unchanged (D-2): the key is
/// captured before the hash and re-verified after it, and a changed key leaves nothing
/// cached — the digest value is returned exactly as before the cache existed.
fn fresh_identity_digest(path: &Path) -> Result<String> {
    fresh_identity_digest_with(path, coarse_mtime_window())
}

/// How far an mtime must lie behind the moment a hash began for the cache to trust it: the
/// coarse clock a Windows file system stamps files with ticks about every 16 ms, so a file
/// rewritten in place inside one tick keeps its size and its mtime and nothing else in the key
/// tells it from the file that was hashed (the file index of an in-place rewrite is the same).
/// Four ticks leave a margin. Unix stamps and compares at full resolution and keeps the inode
/// proof, so its window is zero and its behavior is as before.
const COARSE_MTIME_WINDOW: Duration = Duration::from_millis(64);

/// The window this platform needs ([`COARSE_MTIME_WINDOW`] on Windows, none elsewhere).
fn coarse_mtime_window() -> Duration {
    if cfg!(windows) {
        COARSE_MTIME_WINDOW
    } else {
        Duration::ZERO
    }
}

/// Whether a file stamped `mtime` can still be rewritten to the same stamp after a hash that
/// began at `hash_began`: not when the stamp lies at least `window` behind it, because any
/// later write is stamped later than that. A stamp inside the window, or ahead of the clock,
/// is racy and proves nothing (the same rule git applies to a racily clean index entry). With
/// no window every stamp is settled.
fn mtime_is_settled(mtime: SystemTime, hash_began: SystemTime, window: Duration) -> bool {
    window.is_zero()
        || hash_began
            .duration_since(mtime)
            .is_ok_and(|age| age >= window)
}

/// [`fresh_identity_digest`] under an explicit window, so a test can stand for the coarse clock
/// on any platform. The digest is cached only when the key survives the hash AND its mtime is
/// settled by `window`; a racy file is hashed afresh on every call, as before the cache.
fn fresh_identity_digest_with(path: &Path, window: Duration) -> Result<String> {
    let hash_began = SystemTime::now();
    let before = identity_key(path);
    let digest = sha256_file(path)?;
    test_record_identity_read(path, &digest);
    if let (Some(key), Some(after)) = (before, identity_key(path)) {
        if key == after && mtime_is_settled(key.mtime, hash_began, window) {
            if let Ok(mut cache) = IDENTITY_CACHE.lock() {
                cache.retain(|entry| entry.key.path != key.path);
                cache.push(IdentityDigest {
                    key,
                    digest: digest.clone(),
                });
            }
        }
    }
    Ok(digest)
}

/// The identity path's whole-file digest of `path` (REQ-1): computed once per run and served
/// again from the run's in-memory cache while the file's identity key still proves the bytes
/// unchanged; a miss or a mismatch takes the full fresh hash exactly as before the cache
/// existed (REQ-2, REQ-3), so every refusal of the identity path stays byte-identical (D-4).
fn identity_digest(path: &Path) -> Result<String> {
    if let Some(digest) = cached_identity_digest(path) {
        return Ok(digest);
    }
    fresh_identity_digest(path)
}

/// Test seam (SPEC-20261202-update-identity-hash-cache): `MOAI_TEST_IDENTITY_READS=<file>`
/// makes every full read-and-hash of the identity path append one `<digest> <path>` line to
/// that file after the read completes; a digest served again from the run's cache appends
/// nothing. Debug builds only.
fn test_record_identity_read(path: &Path, digest: &str) {
    #[cfg(debug_assertions)]
    if let Ok(file) = std::env::var("MOAI_TEST_IDENTITY_READS") {
        let line = format!("{digest} {}\n", path.display());
        if let Ok(mut f) = OpenOptions::new().append(true).create(true).open(file) {
            let _ = f.write_all(line.as_bytes());
        }
    }
    let _ = (path, digest);
}

/// Test seam (SPEC-20261202-update-identity-hash-cache): `MOAI_TEST_FAULT=\
/// identity_before_reuse` appends one byte `x` to the binary's own executable file at the
/// moment the identity path is about to consult its cached digest again, before its sameness
/// key is compared — standing in for a writer that changes the binary between the first
/// identity hash and a later comparison of the same run, so the next comparison takes the
/// fallback fresh hash. Fires once per process. Debug builds only.
#[cfg(debug_assertions)]
static IDENTITY_FAULT_FIRED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn test_identity_before_reuse() {
    #[cfg(debug_assertions)]
    if std::env::var("MOAI_TEST_FAULT").as_deref() == Ok("identity_before_reuse")
        && !IDENTITY_FAULT_FIRED.swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Ok(mut f) = OpenOptions::new().append(true).open(exe) {
                let _ = f.write_all(b"x");
            }
        }
    }
}

/// Release channel derived from the version string; provisional until the P12 release
/// matrix decides channel naming (HOLD reported, not decided here).
fn channel_of(version: &str) -> String {
    if version.contains("-rc") {
        "rc".into()
    } else {
        "stable".into()
    }
}

/// The path an installation is identified by (#2790 R1, impact table B2): the binary under
/// its canonical name. `moai` and `moai-cli` are built from one `main`; a `moai` (or
/// `moai.exe`) whose sibling `moai-cli` (`moai-cli.exe`) is a regular file with the same bytes
/// — a hard link or a copy of the same build — is the same installation, so its receipt and
/// `install_id` are the sibling's. Any other path, a missing or different sibling included,
/// is its own identity, as before. The byte comparison goes through the run's identity digest
/// cache, so the same bytes are hashed once per run, not once per comparison (D-1, D-2).
pub(crate) fn identity_exe(canonical_exe: PathBuf) -> PathBuf {
    let (Some(stem), ext) = (
        canonical_exe.file_stem().and_then(|s| s.to_str()),
        canonical_exe.extension().and_then(|e| e.to_str()),
    ) else {
        return canonical_exe;
    };
    if stem != "moai" || !matches!(ext, None | Some("exe")) {
        return canonical_exe;
    }
    let name = match ext {
        Some(ext) => format!("{PRODUCT}.{ext}"),
        None => PRODUCT.to_string(),
    };
    let sibling = canonical_exe.with_file_name(name);
    let same = fs::symlink_metadata(&sibling).is_ok_and(|m| m.file_type().is_file())
        && same_bytes_as_running_exe(&sibling, &canonical_exe);
    if same {
        sibling
    } else {
        canonical_exe
    }
}

/// Whether `sibling` is proven to hold the running executable's bytes (D-3, D-2). One file
/// under two names — the installed hardlink layout — is proven by the shared device and
/// inode, and the run's digest of the executable is reused for the comparison; a file on
/// another inode cannot be proven the same bytes, so both sides are hashed through the run's
/// digest cache and compared, exactly as before the inode proof existed (REQ-2, REQ-4).
fn same_bytes_as_running_exe(sibling: &Path, exe: &Path) -> bool {
    if same_file(sibling, exe) {
        // The sibling IS the executable: acquiring the run's digest here keeps the identity
        // path to one whole-file hash per run and primes the cache the receipt digest reads.
        return identity_digest(exe).is_ok();
    }
    matches!(
        (identity_digest(sibling), identity_digest(exe)),
        (Ok(a), Ok(b)) if a == b
    )
}

/// Whether the two paths name one file: the same device and inode on Unix; never proven
/// anywhere else, so the digest comparison decides there.
#[cfg(unix)]
fn same_file(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(_: &Path, _: &Path) -> bool {
    false
}

pub(crate) fn install_id(canonical_exe: &Path) -> Result<String> {
    let bytes = canonical_exe
        .to_str()
        .ok_or("non UTF-8 binary path")?
        .as_bytes();
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

/// Plans the receipt the current executable would be recorded under. Computes everything
/// from the binary itself; writes nothing.
///
/// The binary is identified by the regular file its path resolves to, so a call through a
/// link (the installed layout `~/.moai/path/moai`, decisions L165) plans the same
/// receipt and `install_id` as the target itself (#2495). Whether `std::env::current_exe`
/// reports the link is platform dependent (macOS keeps it, Linux resolves it); the result
/// is the same either way. A link to a non-file or a dangling link is refused.
pub fn plan_receipt(
    current_exe: &Path,
    home: &Path,
    installer_owner: InstallerOwner,
) -> Result<ReceiptPlan> {
    fs::symlink_metadata(current_exe).map_err(|_| "binary metadata unavailable")?;
    let canonical_exe = fs::canonicalize(current_exe).map_err(|_| "binary path unavailable")?;
    if !canonical_exe.is_file() {
        return Err("binary path is not a regular file".into());
    }
    let canonical_exe = identity_exe(canonical_exe);
    // SPEC-20261209-install-verbatim-path REQ-1: on Windows `fs::canonicalize` returns the
    // verbatim `\\?\` form, which the receipt's rooted-path rule refuses; strip it once at
    // the start so `binary_path`, the digest and the install id all see the ordinary form
    // of the same location (REQ-2). A non-UTF-8 path stays and is refused below, as before.
    let canonical_exe = canonical_exe
        .to_str()
        .map(|p| std::path::PathBuf::from(plain_windows_path(p).into_owned()))
        .unwrap_or(canonical_exe);
    let canonical_home = fs::canonicalize(home).map_err(|_| "home directory unavailable")?;
    let version = env!("CARGO_PKG_VERSION").to_string();
    let receipt = InstallReceipt {
        schema_version: RECEIPT_SCHEMA_VERSION,
        product: PRODUCT.into(),
        generation: GENERATION.into(),
        channel: channel_of(&version),
        binary_path: normalize_home(&canonical_home, &canonical_exe)?,
        binary_sha256: identity_digest(&canonical_exe)?,
        build_commit: crate::build_commit::BUILD_COMMIT.map(str::to_string),
        version,
        installer_owner,
        protocol_version: PROTOCOL_VERSION,
        created_at: rfc3339_now(),
        updated_at: rfc3339_now(),
    };
    validate_receipt(&receipt)?;
    Ok(ReceiptPlan {
        install_id: install_id(&canonical_exe)?,
        receipt,
    })
}

/// The nine identity fields a rerun compares; timestamps are deliberately excluded so a
/// rerun with identical inputs is `unchanged` (AC-04A-05).
fn identity_fields_equal(a: &InstallReceipt, b: &InstallReceipt) -> bool {
    a.schema_version == b.schema_version
        && a.product == b.product
        && a.generation == b.generation
        && a.channel == b.channel
        && a.version == b.version
        && a.binary_path == b.binary_path
        && a.binary_sha256 == b.binary_sha256
        && a.installer_owner == b.installer_owner
        && a.protocol_version == b.protocol_version
}

fn installations_dir(home: &Path) -> Result<PathBuf> {
    let dir = crate::home_root::path(home).join("installations");
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_symlink() => {
            Err("installations directory is a symlink; refused".into())
        }
        Ok(m) if !m.is_dir() => Err("installations path is not a directory".into()),
        Ok(_) => Ok(dir),
        Err(_) => {
            fs::create_dir_all(&dir).map_err(|_| "installations directory unavailable")?;
            match fs::symlink_metadata(&dir) {
                Ok(m) if m.is_dir() => Ok(dir),
                _ => Err("installations directory unavailable".into()),
            }
        }
    }
}

fn read_bounded(path: &Path, limit: u64, what: &str) -> Result<Vec<u8>> {
    let m = fs::metadata(path).map_err(|_| format!("{what} metadata unavailable"))?;
    if !m.is_file() || m.len() > limit {
        return Err(format!("{what} is not a bounded regular file"));
    }
    fs::read(path).map_err(|_| format!("{what} read failed"))
}

fn parse_receipt_file(path: &Path) -> Result<InstallReceipt> {
    let bytes = read_bounded(path, RECEIPT_LIMIT, "installations receipt")?;
    let receipt: InstallReceipt = serde_json::from_slice(&bytes)
        .map_err(|_| "invalid installation receipt; no values were logged".to_string())?;
    validate_receipt(&receipt)?;
    Ok(receipt)
}

/// Records the planned receipt as `<home>/.moai/installations/<install_id>.json`.
/// Writes only inside `~/.moai/`. A rerun with identical identity fields reports
/// `unchanged` and touches nothing (AC-04A-05); different fields for the same binary
/// path are refused — updating a receipt is the explicit 04-B apply path, never an
/// automatic rewrite (REQ-04A-06). A HOME the write check refuses (`home_write::check`)
/// gets no receipt, a rerun included: the error is the check's refusal, and no folder or
/// file is created.
pub fn record_receipt(home: &Path, plan: &ReceiptPlan) -> Result<Value> {
    validate_receipt(&plan.receipt)?;
    crate::home_write::check(home)?;
    let dir = installations_dir(home)?;
    let path = dir.join(format!("{}.json", plan.install_id));
    let mut bytes = serde_json::to_vec_pretty(&plan.receipt).map_err(|_| "encode failed")?;
    bytes.push(b'\n');
    match fs::symlink_metadata(&path) {
        Ok(m) if m.file_type().is_symlink() => {
            return Err("installations receipt is a symlink; refused".into())
        }
        Ok(_) => {
            let existing = parse_receipt_file(&path)?;
            if identity_fields_equal(&existing, &plan.receipt) {
                return Ok(json!({"state":"unchanged","install_id":plan.install_id}));
            }
            return Err("conflict in installations: a different receipt exists for this binary path; nothing written".into());
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(_) => return Err("installations receipt metadata unavailable".into()),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| "exclusive create refused")?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "partial creation possible; preserve and inspect target")?;
    Ok(json!({
        "state":"created",
        "install_id":plan.install_id,
        "receipt_digest": crate::digest(&bytes),
        "host_verified":false,
    }))
}

/// Reads every `*.json` receipt under `<home>/.moai/installations/`, oldest-independent
/// sorted by id. A malformed sibling is reported as `invalid`, never fails the listing.
pub fn read_receipts(home: &Path) -> Result<Vec<Value>> {
    let dir = crate::home_root::path(home).join("installations");
    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err("installations directory unavailable".into()),
    };
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| "directory entry unavailable".to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".json") {
            continue;
        }
        let install_id = name.trim_end_matches(".json").to_string();
        let path = entry.path();
        let item = match fs::symlink_metadata(&path) {
            Ok(m) if m.file_type().is_symlink() => {
                json!({"install_id":install_id,"status":"invalid","reason":"receipt is a symlink; refused"})
            }
            Ok(_) => match parse_receipt_file(&path) {
                Ok(receipt) => json!({"install_id":install_id,"status":"ok","receipt":receipt}),
                Err(reason) => json!({"install_id":install_id,"status":"invalid","reason":reason}),
            },
            Err(_) => {
                json!({"install_id":install_id,"status":"invalid","reason":"receipt metadata unavailable"})
            }
        };
        out.push((install_id, item));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out.into_iter().map(|(_, v)| v).collect())
}

/// REQ-04A-03: a receipt is this installation only when BOTH the path (its `~` token
/// expanded) and the digest match the current executable. A path match with a digest
/// mismatch is `stale_receipt` (REQ-04A-06); anything else is `foreign`.
fn match_receipt(
    receipt: &InstallReceipt,
    canonical_home: &Path,
    canonical_exe: &Path,
    exe_sha256: &str,
    moved_here: bool,
) -> &'static str {
    // `moved_here`: the receipt's id is one this build had before its folder moved, so the old
    // path it names is this binary's earlier place and is not looked up (R5, #2871 U3b).
    if !moved_here {
        let expanded = expand_home(canonical_home, &receipt.binary_path);
        let Ok(resolved) = fs::canonicalize(&expanded) else {
            return "foreign";
        };
        if resolved != canonical_exe {
            return "foreign";
        }
    }
    if receipt.binary_sha256 == exe_sha256 {
        "self"
    } else {
        "stale_receipt"
    }
}

/// `--version` output of one candidate (REQ-04A-02, #2791). Spawns the binary with the
/// single argument `--version`, stdin closed, stdout capped, killed after
/// `PROBE_TIMEOUT`; returns `None` when nothing was printed, else the first line (at most
/// `PROBE_LINE_CAP` characters, trimmed). The child gets a cleared environment — only
/// `PROBE_PATH` and a `HOME` of its own (`USERPROFILE` too on Windows), plus `SYSTEMROOT` on
/// Windows, which process start needs — and that new empty temporary folder as its working
/// folder, so no token or key in this process's environment reaches it, it does not start inside
/// a project (#2800 audit B1) and nothing it writes under its `HOME` reaches the caller's home
/// (SPEC-20261201-install-probe-home).
///
/// The limit holds for the whole probe, not only the direct child (#2791 pre-audit
/// 6865400825 B1): a shell wrapper's own children may keep stdout open after the wrapper is
/// killed. On unix the child leads a process group of its own and the whole group is killed
/// when the time is up; on every platform the output is awaited only for the time left, so a
/// pipe some leftover process still holds never keeps this call waiting.
// @MX:WARN: [AUTO] executes whatever binary a PATH entry or a Go install place holds under the expected name
// @MX:REASON: REQ-04A-02 and #2791 AC-2 tell Rust from Go by the `--version` line; a hostile PATH entry runs at inspect time, without this process's environment; project-tree binaries are never run
pub(crate) fn probe_version(path: &Path) -> Option<String> {
    probe_args_env(path, &["--version"])
}

/// [`probe_version`] for any harmless argument list (#3004 P4-3 asks `statusline --help`).
/// Every limit of the version probe holds: a cleared environment but the fixed `PATH` and a
/// `HOME` that is a new empty temporary folder of the probe's own (never the caller's home; a
/// routing shim that looks for the Rust build below `$HOME` does not find it there and reads as
/// not the Rust build), that folder as working folder, stdin closed, stderr dropped, stdout capped
/// and read for at most the probe time, the whole process group killed on time-out. The folder is
/// removed when the program has ended or been stopped, never following a link inside it; when it
/// cannot be made no program is started and nothing is reported.
// @MX:WARN: [AUTO] executes whatever binary a caller hands it, with a temporary HOME it removes afterwards
// @MX:REASON: SPEC-20261201-install-probe-home: the home write scan holds this process start by an entry that names the test a_found_program_gets_a_home_of_its_own_from_every_probe
pub(crate) fn probe_args_env(path: &Path, args: &[&str]) -> Option<String> {
    let home = tempfile::Builder::new()
        .prefix("moai-probe-")
        .tempdir()
        .ok()?;
    let mut cmd = std::process::Command::new(path);
    cmd.env_clear()
        .env("HOME", home.path())
        .env("PATH", PROBE_PATH)
        .current_dir(home.path());
    if cfg!(windows) {
        cmd.env("USERPROFILE", home.path());
    }
    if let Some(root) = std::env::var_os("SYSTEMROOT") {
        cmd.env("SYSTEMROOT", root);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        cmd.process_group(0);
    }
    let Ok(mut child) = cmd
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return None;
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        return None;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut total = 0usize;
        let mut chunk = [0u8; 512];
        let mut handle = stdout;
        while total <= PROBE_STDOUT_CAP {
            match handle.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if kept.len() < PROBE_STDOUT_CAP {
                        let room = PROBE_STDOUT_CAP - kept.len();
                        kept.extend_from_slice(&chunk[..n.min(room)]);
                    }
                    total += n;
                }
                Err(_) => break,
            }
        }
        let _ = tx.send((total > 0).then(|| first_line(&kept)));
    });
    let deadline = Instant::now() + probe_timeout();
    let exited = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if Instant::now() >= deadline => break false,
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break false,
        }
    };
    // The output is complete once every holder of the pipe closed it; wait only the time left.
    let output = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    if !exited || output.is_err() {
        kill_probe(&mut child);
    }
    match output {
        Ok(line) => line,
        // Killed: what was printed before the limit, if the reader still finishes promptly.
        Err(_) => rx.recv_timeout(PROBE_GRACE).unwrap_or(None),
    }
}

/// Ends a probe that ran out of time, with the process group it leads on unix, and reaps it.
fn kill_probe(child: &mut std::process::Child) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        // SAFETY: `kill` takes plain integers; `-pid` names only the group this child leads
        // (`process_group(0)` at spawn), never this process's own group.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// The first line of `--version` output, trimmed, at most `PROBE_LINE_CAP` characters.
fn first_line(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let line = text.lines().next().unwrap_or("").trim();
    line.chars().take(PROBE_LINE_CAP).collect()
}

/// Which generation a `--version` first line names (#2791 AC-2, #3004 P4-1): both names of the
/// Rust build print `<name> <version> (rust)` (`VERSION_SIGNATURE`), so the line is Rust when it
/// has that shape — `moai-cli` or `moai`, one space, a version that starts with a digit and holds
/// no whitespace, then ` (rust)` — whatever this build's own version is. The suffix is checked
/// first because the Go `moai` also prints `moai <version>` (`moai 3.2.0`), and the Go lines
/// `moai-adk <version>` (moai-adk-go `internal/cli/root.go` version template) and
/// `moai version v3…` stay Go. Anything else, or no output at all, is `unknown` — never guessed.
pub(crate) fn generation_of(first: Option<&str>) -> &'static str {
    match first {
        Some(l) if is_rust_signature(l) => "rust",
        Some(l) if l.starts_with("moai-adk ") || l.starts_with("moai ") => "go",
        _ => "unknown",
    }
}

/// `^(moai-cli|moai) [0-9]\S* \(rust\)$`.
fn is_rust_signature(line: &str) -> bool {
    let Some(rest) = line.strip_suffix(" (rust)") else {
        return false;
    };
    let Some(version) = rest
        .strip_prefix("moai-cli ")
        .or_else(|| rest.strip_prefix("moai "))
    else {
        return false;
    };
    version.starts_with(|c: char| c.is_ascii_digit()) && !version.contains(char::is_whitespace)
}

fn is_executable(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// First PATH entry holding an executable `<name>` (shell order); on Windows the
/// `.exe` spelling is tried after the bare name.
pub(crate) fn resolve_on_path(path_env: &str, name: &str) -> Option<PathBuf> {
    for dir in std::env::split_paths(path_env) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        if let Some(found) = executable_in(&dir, name) {
            return Some(found);
        }
    }
    None
}

/// The executable `<dir>/<name>` (on Windows `<name>.exe` after the bare name), if any.
fn executable_in(dir: &Path, name: &str) -> Option<PathBuf> {
    let candidate = dir.join(name);
    if is_executable(&candidate) {
        return Some(candidate);
    }
    #[cfg(windows)]
    {
        let mut with_ext = candidate.clone();
        with_ext.set_extension("exe");
        if is_executable(&with_ext) {
            return Some(with_ext);
        }
    }
    None
}

/// Where a Go-generation `moai` may sit besides PATH (#2791 AC-2, design #2725 C2·C4).
pub struct CandidatePlaces<'a> {
    /// `$CLAUDE_PROJECT_DIR`; its `.moai/bin` holds a project-local Go `moai`.
    pub project_dir: Option<&'a Path>,
    /// `$GOBIN`.
    pub gobin: Option<&'a Path>,
}

/// Every `moai` on PATH and in the Go install places, told apart by `--version` (#2791
/// AC-2). Report only: nothing is written, linked or reordered. Candidates are listed in
/// PATH order first, then the fixed places; one file reached twice (same canonical path)
/// is one item with every source named. Beyond `CANDIDATE_LIMIT` items the rest are
/// counted in `more`, not probed.
fn moai_candidates(home: &Path, path_env: &str, places: &CandidatePlaces) -> Value {
    let mut found: Vec<(PathBuf, String, Option<usize>)> = Vec::new();
    for (i, dir) in std::env::split_paths(path_env).enumerate() {
        if dir.as_os_str().is_empty() {
            continue;
        }
        if let Some(p) = executable_in(&dir, "moai") {
            found.push((p, "path".into(), Some(i)));
        }
    }
    let fixed = [
        (
            "claude_project_dir",
            places.project_dir.map(|d| d.join(".moai").join("bin")),
        ),
        ("gobin", places.gobin.map(Path::to_path_buf)),
        ("go_bin", Some(home.join("go").join("bin"))),
        ("local_bin", Some(home.join(".local").join("bin"))),
    ];
    for (source, dir) in fixed {
        if let Some(p) = dir.as_deref().and_then(|d| executable_in(d, "moai")) {
            found.push((p, source.into(), None));
        }
    }
    let first_on_path = resolve_on_path(path_env, "moai").and_then(|p| fs::canonicalize(p).ok());
    let mut items: Vec<(PathBuf, Value)> = Vec::new();
    let mut more = 0usize;
    for (path, source, order) in found {
        let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if let Some((_, item)) = items.iter_mut().find(|(c, _)| *c == canonical) {
            let sources = item["sources"].as_array_mut().expect("sources array");
            if !sources.contains(&json!(source)) {
                sources.push(json!(source));
            }
            continue;
        }
        if items.len() >= CANDIDATE_LIMIT {
            more += 1;
            continue;
        }
        // A `moai` inside the project tree is repository content, not a place the user
        // chose: it is reported, never run (#2800 audit B1). Reached through PATH first, the
        // user's PATH chose it and it is probed like any PATH entry.
        let probed = source != "claude_project_dir";
        let line = if probed { probe_version(&path) } else { None };
        let generation = if probed {
            generation_of(line.as_deref())
        } else {
            "not_probed"
        };
        let item = json!({
            "path": path.to_string_lossy(),
            "sources": [source],
            "path_order": order,
            "first_on_path": first_on_path.as_ref() == Some(&canonical),
            "sha256": sha256_file(&path).ok(),
            "probed": probed,
            "version_line": line,
            "generation": generation,
            "shim_mcp": crate::shim_check::candidate_report(&path, probed),
        });
        items.push((canonical, item));
    }
    let first = items
        .iter()
        .find(|(_, i)| i["first_on_path"] == json!(true))
        .map(|(_, i)| i["generation"].clone())
        .unwrap_or(Value::Null);
    json!({
        "items": items.into_iter().map(|(_, i)| i).collect::<Vec<_>>(),
        "more": more,
        "first_on_path_generation": first,
    })
}

/// The note a person sees when the first `moai` on PATH is not this generation's (#2867).
pub const PATH_FIRST_NOTE: &str = "the first moai on PATH is not the Rust build; the generated \
     hooks call moai, so hooks-apply writes them only after a Rust moai is first on PATH \
     (nothing was changed)";

/// #2867 (R5a): the first `moai` on PATH — its path, generation and the evidence for it, read
/// from the R2 candidates (`moai_candidates`) without probing again. A `go` or `unknown` first
/// `moai` carries [`PATH_FIRST_NOTE`]: a generated hook would reach it. Reports only.
pub fn path_first_moai(candidates: &Value) -> Value {
    let first = candidates["items"]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["first_on_path"] == json!(true)));
    let Some(item) = first else {
        return json!({"path": null, "generation": "absent", "probed": false,
            "basis": "no moai on PATH", "note": null});
    };
    let generation = item["generation"].as_str().unwrap_or("unknown");
    let basis = match item["version_line"].as_str() {
        Some(line) => format!("--version: {line}"),
        None if item["probed"] == json!(false) => "not probed: repository content".to_string(),
        None => "--version gave no line".to_string(),
    };
    json!({
        "path": item["path"],
        "generation": generation,
        "probed": item["probed"],
        "basis": basis,
        "note": matches!(generation, "go" | "unknown" | "not_probed").then_some(PATH_FIRST_NOTE),
    })
}

/// What a `moai` that is not the Rust build tells the person (#3004): the generated hooks call
/// `moai`, and the sentence names what a hook that reached this `moai` would do.
pub const MOAI_ON_PATH_NOTE: &str =
    "the moai found on PATH is not the Rust build; hooks generated \
     to call moai would fail as a non-blocking error and the claim guard would not run (hooks-apply \
     writes them only after a Rust moai is first on PATH); put the Rust moai first on PATH or run \
     `moai update`";

/// Whether `path` — a PATH hit — is relative or lies inside the project tree `root` (already
/// canonical), by its own spelling or after links are followed. A link that cannot be resolved
/// counts as inside: the file is then never run.
fn in_project_tree(path: &Path, root: &Path) -> bool {
    if path.is_relative() || path.starts_with(root) {
        return true;
    }
    fs::canonicalize(path).map_or(true, |real| real.starts_with(root))
}

/// The state of the first `moai` on `path_env` for the project at `project_root` (#3004 P4-1),
/// in the vocabulary of `hooks::binary_state`: `resolved` (the Rust build), `wrong_generation`
/// (Go, or anything whose `--version` is not the Rust signature, including no output within the
/// probe limit), `binary_unresolved` (no `moai` on PATH) and `not_probed` (a relative path or a
/// file inside the project tree: repository content, never run, #2800 audit B1). The probed child
/// gets a `HOME` of its own, not `home` (the argument is kept for the callers); see
/// [`probe_args_env`]. Reports only.
// @MX:WARN: [AUTO] executes the first `moai` on PATH that is outside the project tree
// @MX:REASON: the Rust build and the Go one are told apart by `--version`; the child gets a cleared environment plus a temporary HOME, and a project-tree or relative hit is reported, never run
pub fn moai_on_path_state(project_root: &Path, path_env: &str, _home: Option<&Path>) -> Value {
    let Some(path) = resolve_on_path(path_env, "moai") else {
        return json!({
            "name": "moai",
            "state": "binary_unresolved",
            "generation": "absent",
            "basis": "no moai on PATH",
            "note": "moai is not on this PATH; each generated hook fails as a non-blocking error \
                     and the claim guard does not run",
        });
    };
    let root = fs::canonicalize(project_root).unwrap_or_else(|_| project_root.to_path_buf());
    if in_project_tree(&path, &root) {
        return json!({
            "name": "moai",
            "state": "not_probed",
            "reason": "project_tree",
            "path": path.to_string_lossy(),
            "generation": "not_probed",
            "basis": "not probed: repository content",
        });
    }
    let line = probe_version(&path);
    let generation = generation_of(line.as_deref());
    let basis = match &line {
        Some(l) => format!("--version: {l}"),
        None => "--version gave no line".to_string(),
    };
    if generation == "rust" {
        return json!({
            "name": "moai",
            "state": "resolved",
            "path": path.to_string_lossy(),
            "generation": generation,
            "version_line": line,
            "basis": basis,
        });
    }
    json!({
        "name": "moai",
        "state": "wrong_generation",
        "path": path.to_string_lossy(),
        "generation": generation,
        "version_line": line,
        "basis": basis,
        "note": MOAI_ON_PATH_NOTE,
    })
}

fn path_resolution(found: Option<PathBuf>) -> Value {
    match found {
        None => json!({"found":false,"path":null,"sha256":null,"version_output":null}),
        Some(path) => {
            let sha256 = sha256_file(&path).ok();
            let version_output = probe_version(&path).is_some();
            json!({
                "found":true,
                "path":path.to_string_lossy(),
                "sha256":sha256,
                "version_output":version_output,
            })
        }
    }
}

fn exists_dir(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.is_dir())
        .unwrap_or(false)
}

fn text_or_null(path: &Path) -> Value {
    match path.to_str() {
        Some(s) => json!(s),
        None => Value::Null,
    }
}

/// The `home_state_root` answer of [`inspect`]: the layout root under the canonical home as text,
/// without the Windows verbatim prefix (`\\?\`, `\\?\UNC\`), which a script that reads it cannot use
/// (GitHub #3269). The canonical home itself stays canonical for the receipt comparisons.
fn home_state_root_value(canonical_home: &Path) -> Value {
    text_or_null(&plain_path(&crate::home_root::path(canonical_home)))
}

/// Read-only installation inventory (REQ-04A-02): PATH resolution of `moai` and
/// `moai-cli`, the receipts under `~/.moai/installations/`, and existence of the Go
/// generation's paths. Creates and modifies nothing; the Go paths are only probed with
/// `symlink_metadata` existence checks (REQ-04A-04). Self-identification follows the
/// receipts, never the first PATH `moai` (REQ-04A-03).
pub fn inspect(home: &Path, path_env: &str, places: &CandidatePlaces) -> Result<Value> {
    let canonical_home = fs::canonicalize(home).map_err(|_| "home directory unavailable")?;
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    let canonical_exe =
        fs::canonicalize(&exe).map_err(|_| "current executable unavailable".to_string())?;
    let exe_sha256 = sha256_file(&canonical_exe)?;
    // A `moai` that is the same build as its sibling `moai-cli` matches that receipt (B2).
    let identity = identity_exe(canonical_exe.clone());

    let moai = resolve_on_path(path_env, "moai");
    let moai_cli = resolve_on_path(path_env, "moai-cli");

    let mut self_state = "unrecorded";
    let mut installations = Vec::new();
    // R5 (#2871 U3b): a receipt written under an id this build had before its folder moved is
    // this build's own; only a committed install journal says so.
    let current_id = install_id(&identity).ok();
    let aliases = crate::home_install::committed_aliases(&canonical_home);
    for mut entry in read_receipts(&canonical_home)? {
        if entry["status"] == "ok" {
            let receipt: InstallReceipt =
                serde_json::from_value(entry["receipt"].clone()).map_err(|_| "encode failed")?;
            let moved_here = entry["install_id"]
                .as_str()
                .and_then(|id| aliases.get(id))
                .is_some_and(|new| Some(new) == current_id.as_ref());
            let state = match_receipt(
                &receipt,
                &canonical_home,
                &identity,
                &exe_sha256,
                moved_here,
            );
            if state == "self" {
                self_state = "self";
            } else if state == "stale_receipt" && self_state == "unrecorded" {
                self_state = "stale_receipt";
            }
            entry["match_state"] = json!(state);
        }
        installations.push(entry);
    }

    let cwd = std::env::current_dir().map_err(|_| "project directory unavailable")?;
    let candidates = moai_candidates(&canonical_home, path_env, places);
    Ok(json!({
        "install_id_derivation": INSTALL_ID_DERIVATION,
        "home_state_root": home_state_root_value(&canonical_home),
        "path_resolution": {
            "moai": path_resolution(moai),
            "moai_cli": path_resolution(moai_cli),
        },
        "path_first_moai": path_first_moai(&candidates),
        "moai_candidates": candidates,
        "installations": installations,
        "self": {
            "current_exe": normalize_home(&canonical_home, &canonical_exe)?,
            "binary_sha256": exe_sha256,
            "state": self_state,
            // The path the platform reported before resolution, and whether it was a link
            // (macOS reports a link it was started through; Linux already resolves it).
            "invoked_exe": normalize_home(&canonical_home, &exe)?,
            "invoked_via_link": fs::symlink_metadata(&exe).is_ok_and(|m| m.file_type().is_symlink()),
        },
        "go_generation": {
            "home_moai_exists": exists_dir(&canonical_home.join(".moai")),
            "project_moai_exists": exists_dir(&cwd.join(".moai")),
            "project_root": text_or_null(&cwd),
        },
        "writes": false,
    }))
}

#[cfg(test)]
mod receipt_read_tests {
    //! The receipt reader's schema gate (SPEC-20261203-build-commit-metadata AC-5, REQ-6).

    use super::InstallReceipt;
    use serde_json::json;

    /// One receipt as JSON: `version` is its `schema_version`, `commit` the optional
    /// `build_commit` field.
    fn receipt_json(version: u32, commit: Option<&str>) -> String {
        let commit_segment = match commit {
            Some(value) => format!(r#","build_commit":"{value}""#),
            None => String::new(),
        };
        format!(
            r#"{{"schema_version":{version}{commit_segment},"product":"moai-cli","generation":"rust-rc","channel":"rc","version":"2026.11.0-rc.1","binary_path":"~/.moai/bin/moai","binary_sha256":"sha256:{}","installer_owner":"unknown","protocol_version":1,"created_at":"2026-11-08T10:00:00Z","updated_at":"2026-11-08T10:00:00Z"}}"#,
            "a".repeat(64)
        )
    }

    /// AC-5 (REQ-6): a version-1 receipt (written before `build_commit` existed) reads; a
    /// version-2 receipt with a valid commit reads and carries the field; a version the
    /// reader does not know, and an unknown field, are still refused.
    #[test]
    fn a_version_2_receipt_with_the_commit_field_reads_and_a_version_1_receipt_still_reads() {
        let v1: InstallReceipt =
            serde_json::from_str(&receipt_json(1, None)).expect("a version-1 receipt reads");
        assert!(super::validate_receipt(&v1).is_ok(), "version 1 validates");
        assert_eq!(
            serde_json::to_value(&v1).unwrap()["build_commit"],
            json!(null),
            "the field is absent on a version-1 receipt"
        );

        let commit = "785c4e29cc5f107d739c523fc9b74d428667b004";
        let v2: InstallReceipt = serde_json::from_str(&receipt_json(2, Some(commit)))
            .expect("a version-2 receipt with the commit reads");
        assert_eq!(
            serde_json::to_value(&v2).unwrap()["build_commit"],
            json!(commit),
            "the field round-trips"
        );

        let unknown_version: InstallReceipt =
            serde_json::from_str(&receipt_json(3, Some(commit))).unwrap();
        assert!(
            super::validate_receipt(&unknown_version).is_err(),
            "a version the reader does not know is refused"
        );
        let mut unknown_field =
            serde_json::from_str::<serde_json::Value>(&receipt_json(2, Some(commit))).unwrap();
        unknown_field["skill_pack"] = json!("x");
        assert!(
            serde_json::from_value::<InstallReceipt>(unknown_field).is_err(),
            "an unknown field is still refused"
        );

        let malformed: InstallReceipt =
            serde_json::from_str(&receipt_json(2, Some("not-a-commit-shape"))).unwrap();
        assert!(
            super::validate_receipt(&malformed).is_err(),
            "a malformed build_commit value is refused"
        );
    }
}

/// The coarse-clock rule of the identity cache (a file rewritten in place inside one tick of
/// the file system's clock keeps its size and mtime, so the key alone cannot tell it from the
/// file that was hashed). The window is injected, so the Windows case runs on any platform.
#[cfg(test)]
mod identity_cache_window_tests {
    use super::{
        cached_identity_digest, fresh_identity_digest_with, mtime_is_settled, sha256_file,
        COARSE_MTIME_WINDOW,
    };
    use std::fs::{self, FileTimes, OpenOptions};
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    fn set_mtime(path: &Path, mtime: SystemTime) {
        let f = OpenOptions::new().write(true).open(path).unwrap();
        f.set_times(FileTimes::new().set_modified(mtime)).unwrap();
    }

    fn mtime_of(path: &Path) -> SystemTime {
        fs::metadata(path).unwrap().modified().unwrap()
    }

    #[test]
    fn a_stamp_is_settled_only_when_it_lies_a_window_behind_the_hash() {
        let began = SystemTime::now();
        let window = Duration::from_millis(64);
        assert!(!mtime_is_settled(began, began, window), "the same instant");
        assert!(
            !mtime_is_settled(began - Duration::from_millis(63), began, window),
            "inside the window"
        );
        assert!(
            mtime_is_settled(began - window, began, window),
            "exactly a window behind"
        );
        assert!(
            !mtime_is_settled(began + Duration::from_secs(5), began, window),
            "a stamp ahead of the clock proves nothing"
        );
        assert!(
            mtime_is_settled(began + Duration::from_secs(5), began, Duration::ZERO),
            "no window, every stamp is settled"
        );
        assert!(COARSE_MTIME_WINDOW >= Duration::from_millis(32));
    }

    /// The Windows failure: the file is rewritten in place with the same size inside one tick,
    /// so its stamp is the stamp that was hashed. A racy stamp is never cached, so the second
    /// hash reads the new bytes.
    #[test]
    fn a_file_rewritten_inside_one_tick_is_hashed_again() {
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join("moai-cli");
        fs::write(&p, b"build-1").unwrap();
        // The window stands for a clock coarse enough to hold both writes in one stamp.
        let coarse = Duration::from_secs(3600);
        let first = fresh_identity_digest_with(&p, coarse).unwrap();
        assert_eq!(
            cached_identity_digest(&p),
            None,
            "a racy stamp is not cached"
        );
        let stamp = mtime_of(&p);
        fs::write(&p, b"build-2").unwrap();
        set_mtime(&p, stamp);
        assert_eq!(mtime_of(&p), stamp, "the premise: the same stamp and size");
        let second = fresh_identity_digest_with(&p, coarse).unwrap();
        assert_ne!(second, first, "the rewritten bytes were not read");
        assert_eq!(second, {
            let q = d.path().join("expected");
            fs::write(&q, b"build-2").unwrap();
            sha256_file(&q).unwrap()
        });
    }

    /// A stamp that lies behind the hash by the window is trusted: the digest is cached and
    /// served again, so the reuse the identity cache exists for is kept for settled files.
    #[test]
    fn a_settled_file_is_cached_and_served_again() {
        let d = tempfile::TempDir::new().unwrap();
        let p = d.path().join("moai");
        fs::write(&p, b"build-1").unwrap();
        set_mtime(&p, SystemTime::now() - Duration::from_secs(3600));
        let digest = fresh_identity_digest_with(&p, COARSE_MTIME_WINDOW).unwrap();
        assert_eq!(cached_identity_digest(&p), Some(digest));
    }
}

#[cfg(test)]
mod identity_tests {
    use super::identity_exe;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, bytes).unwrap();
        p
    }

    /// #2790 R1 (B2): `moai` beside the same build's `moai-cli` is identified as `moai-cli`;
    /// a different or missing sibling, or any other name, keeps its own path.
    #[test]
    fn moai_takes_the_canonical_name_only_beside_the_same_build() {
        let d = tempfile::TempDir::new().unwrap();
        let dir = d.path();
        let moai = write(dir, "moai", b"build-1");
        assert_eq!(identity_exe(moai.clone()), moai, "no sibling");
        let cli = write(dir, "moai-cli", b"build-1");
        assert_eq!(identity_exe(moai.clone()), cli, "same bytes");
        assert_eq!(
            identity_exe(cli.clone()),
            cli,
            "the canonical name is itself"
        );
        write(dir, "moai-cli", b"build-2");
        assert_eq!(identity_exe(moai.clone()), moai, "a different build");

        let exe = write(dir, "moai.exe", b"w");
        let cli_exe = write(dir, "moai-cli.exe", b"w");
        assert_eq!(identity_exe(exe), cli_exe, "Windows names");
        for other in ["moaix", "moai.old", "xmoai"] {
            let p = write(dir, other, b"build-2");
            assert_eq!(identity_exe(p.clone()), p, "{other}");
        }
    }

    /// A sibling that is a symlink is not a file of this installation, even to the same bytes.
    #[cfg(unix)]
    #[test]
    fn a_linked_sibling_is_not_the_same_installation() {
        let d = tempfile::TempDir::new().unwrap();
        let dir = d.path();
        let moai = write(dir, "moai", b"build-1");
        let target = write(dir, "elsewhere", b"build-1");
        std::os::unix::fs::symlink(&target, dir.join("moai-cli")).unwrap();
        assert_eq!(identity_exe(moai.clone()), moai);
    }
}

#[cfg(test)]
mod probe_limit_tests {
    use std::time::Duration;

    /// The probe budget numbers as literals (#2808 audit B1): the integration test injects a
    /// short limit, so the real values are pinned here — 5 s per probe, 200 ms of grace.
    #[test]
    fn the_probe_limits_are_pinned() {
        assert_eq!(super::PROBE_TIMEOUT, Duration::from_secs(5));
        assert_eq!(super::PROBE_GRACE, Duration::from_millis(200));
    }
}

#[cfg(test)]
mod generation_tests {
    use super::generation_of;

    /// #3004 P4-1: both binary names print `<name> <version> (rust)`; the suffix decides, so a
    /// Go `moai 3.2.0` (same name, no suffix) stays Go. Matched on shape, never on this build's
    /// version.
    #[test]
    fn the_rust_signature_is_matched_by_shape_under_both_names() {
        for line in [
            "moai-cli 2026.11.0-rc.1 (rust)",
            "moai-cli 2026.11.0-rc.1+local.8 (rust)",
            "moai 2026.11.0-rc.1 (rust)",
            "moai-cli 0 (rust)",
            "moai 9.9.9-x (rust)",
            // The suffix is checked first: a Go-looking name with it is the Rust build.
            "moai 3.2.0 (rust)",
        ] {
            assert_eq!(generation_of(Some(line)), "rust", "{line}");
        }
    }

    #[test]
    fn the_go_lines_stay_go() {
        for line in [
            "moai-adk v3.2.1-rc.6",
            "moai-adk 3.2.0",
            "moai 3.2.0",
            "moai version v3.2.0",
        ] {
            assert_eq!(generation_of(Some(line)), "go", "{line}");
        }
    }

    /// Everything that is neither the exact Rust shape nor a Go prefix is `unknown`, in every
    /// direction the shape can miss: no suffix, a changed suffix, no or non-digit version, a
    /// version with a space, another name, text around the signature, and no output.
    #[test]
    fn anything_else_is_unknown() {
        assert_eq!(generation_of(None), "unknown");
        for line in [
            "",
            "moai-cli",
            "moai-cli 2026.11.0-rc.1",
            "moai-cli (rust)",
            "moai-cli  1.0 (rust)",
            "moai-cli v1.0 (rust)",
            "moai-cli 1.0 beta (rust)",
            "moai-cli 1.0 (RUST)",
            "moai-cli 1.0 (rust",
            "moai-cli 1.0(rust)",
            "moai-cli 1.0 (rust) ",
            " moai-cli 1.0 (rust)",
            "xmoai-cli 1.0 (rust)",
            "moai-cliX 1.0 (rust)",
            "other 1.0 (rust)",
            "(rust)",
            "Segmentation fault",
        ] {
            assert_eq!(generation_of(Some(line)), "unknown", "{line:?}");
        }
    }

    /// The probe caps as literals: the integration tests probe at their edges, this pins the
    /// numbers they are written around (`tests/binary_state_cli.rs`).
    #[test]
    fn the_probe_output_caps_are_pinned() {
        assert_eq!(super::PROBE_LINE_CAP, 200);
        assert_eq!(super::PROBE_STDOUT_CAP, 4096);
    }
}

#[cfg(test)]
mod plain_windows_path_tests {
    use super::plain_windows_path;

    /// REQ-1 (SPEC-20261209-install-verbatim-path): the verbatim prefixes a Windows
    /// `fs::canonicalize` returns strip exactly once, at the start only — the device
    /// form loses the prefix, the UNC form keeps a leading double backslash — and a
    /// path without the prefix returns unchanged.
    #[test]
    fn verbatim_prefixes_strip_once_at_the_start() {
        assert_eq!(plain_windows_path(r"\\?\C:\x\moai.exe"), r"C:\x\moai.exe");
        assert_eq!(
            plain_windows_path(r"\\?\UNC\srv\share\moai.exe"),
            r"\\srv\share\moai.exe"
        );
        assert_eq!(plain_windows_path(r"C:\x\moai.exe"), r"C:\x\moai.exe");
        assert_eq!(plain_windows_path(r"/home/u/moai"), r"/home/u/moai");
    }

    /// REQ-1: a prefix-shaped sequence that is not at the start is content, not a
    /// prefix, and stays exactly as it is.
    #[test]
    fn a_prefix_shape_past_the_start_is_content() {
        assert_eq!(
            plain_windows_path(r"C:\dir\\?\weird.exe"),
            r"C:\dir\\?\weird.exe"
        );
        assert_eq!(
            plain_windows_path(r"\\?\UNC\a\b\\?\UNC\c\d"),
            r"\\a\b\\?\UNC\c\d"
        );
    }

    /// REQ-2 (SPEC-20261209-install-verbatim-path): the verbatim and plain spellings
    /// of one location strip to one identical string, so the receipt's `binary_path`
    /// and the install id do not depend on the spelling — and the stripped forms pass
    /// the receipt's own rooted-path rule unchanged.
    #[test]
    fn one_location_strips_to_one_string_that_validates() {
        assert_eq!(
            plain_windows_path(r"\\?\C:\Users\me\AppData\Local\Temp\moai.exe"),
            plain_windows_path(r"C:\Users\me\AppData\Local\Temp\moai.exe")
        );
        assert!(super::valid_binary_path(
            plain_windows_path(r"\\?\C:\Users\me\AppData\Local\Temp\moai.exe").as_ref()
        ));
        assert!(super::valid_binary_path(
            plain_windows_path(r"\\?\UNC\srv\share\moai.exe").as_ref()
        ));
    }
}

#[cfg(test)]
mod plain_path_tests {
    use super::{canonical_plain, plain_path};
    use std::path::{Path, PathBuf};

    /// C-986: the verbatim prefixes go once at the start; every other path, relative or
    /// absolute, comes back with the same bytes.
    #[test]
    fn plain_path_strips_the_verbatim_prefixes_and_leaves_the_rest() {
        assert_eq!(
            plain_path(Path::new(r"\\?\C:\w\a.txt")),
            PathBuf::from(r"C:\w\a.txt")
        );
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\host\share\w")),
            PathBuf::from(r"\\host\share\w")
        );
        assert_eq!(
            plain_path(Path::new("/tmp/w/a.txt")),
            PathBuf::from("/tmp/w/a.txt")
        );
        assert_eq!(plain_path(Path::new("rel/a")), PathBuf::from("rel/a"));
    }

    /// C-986: on a real folder `canonical_plain` is the canonical path without the prefix, and
    /// it is the same location; an absent folder is an error as `canonicalize` is.
    #[test]
    fn canonical_plain_is_the_canonical_path_without_a_verbatim_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let plain = canonical_plain(dir.path()).unwrap();
        assert!(
            !plain.to_string_lossy().starts_with(r"\\?\"),
            "verbatim prefix kept: {plain:?}"
        );
        assert_eq!(
            plain.canonicalize().unwrap(),
            dir.path().canonicalize().unwrap()
        );
        #[cfg(unix)]
        assert_eq!(plain, dir.path().canonicalize().unwrap());
        assert!(canonical_plain(&dir.path().join("absent")).is_err());
    }

    /// C-986: a path with non-UTF-8 bytes has no verbatim prefix and keeps its bytes.
    #[cfg(unix)]
    #[test]
    fn plain_path_keeps_a_non_utf8_path_exactly_as_it_was() {
        use std::os::unix::ffi::OsStrExt;
        let raw = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/w/\xff\xfe.txt"));
        assert_eq!(plain_path(raw), raw.to_path_buf());
    }
}

#[cfg(test)]
mod home_state_root_text_tests {
    use super::home_state_root_value;
    use std::path::Path;

    fn text_of(home: &str) -> String {
        home_state_root_value(Path::new(home))
            .as_str()
            .expect("the state root is text")
            .to_string()
    }

    /// SPEC-20261221-install-ps51-menu-verbatim REQ-4: the answer names the state folder
    /// without the Windows verbatim prefix, for a drive form, a UNC form and a Unix path.
    #[test]
    fn home_state_root_text_has_no_verbatim_prefix() {
        let drive = text_of(r"\\?\C:\Users\me");
        assert!(
            !drive.starts_with(r"\\?\"),
            "drive form kept the prefix: {drive}"
        );
        assert!(
            drive.starts_with(r"C:\Users\me"),
            "drive form changed: {drive}"
        );

        let unc = text_of(r"\\?\UNC\srv\share\me");
        assert!(!unc.starts_with(r"\\?\"), "UNC form kept the prefix: {unc}");
        assert!(
            unc.starts_with(r"\\srv\share\me"),
            "UNC form changed: {unc}"
        );

        let plain = text_of("/home/me");
        assert!(plain.starts_with("/home/me"), "plain path changed: {plain}");
        assert!(
            !plain.contains(r"\\?\"),
            "plain path gained a prefix: {plain}"
        );
    }
}
