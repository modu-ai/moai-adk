//! API key vault (Issue #2393): encrypted files under `~/.moai/vault/`, and
//! `key-status | key-set | key-remove` (user decisions, Issue #2393 comments 6777274025 and
//! 6778671862: no OS key store; one encrypted file format on every OS).
//!
//! Layout:
//! - `~/.moai/vault/.master.key`: 32 random bytes made by the first `key-set`, the key
//!   that encrypts every entry (choice A of 6777331104);
//! - `~/.moai/vault/<folder>/<provider>.key`: one entry, where `<folder>` is
//!   `<name>-<first 8 hex of clone_id>` for a project (see [`folder_name`]) or `_shared`;
//! - an entry is `MOAIKV1\n`, a 24-byte random nonce, then the XChaCha20-Poly1305 ciphertext
//!   and tag of the value. The associated data names the folder and the provider, so an entry
//!   copied to another folder or provider name does not decrypt.
//!
//! Named glm keys (SPEC-20261201-glm-key-modes):
//! - `<vault>/_name-<name>/glm.key`: a named key, an entry of the same format sealed to the
//!   folder `_name-<name>`; no project folder name starts with `_`;
//! - `<vault>/<project folder>/glm.use`: the binding of a project, one line of comma-separated
//!   key names (SPEC-20261209-glm-key-rotation); a launch of a bound bundle picks the next
//!   name after the last one, which `glm.turn` records in the same folder under the lock file
//!   `.glm.turn.lock`.
//!
//! The vault read picks the binding of the project, then the project's entry, then the shared
//! one. A binding that cannot be used stops the read. The named reads and writes also refuse a
//! state folder under HOME that is a link, is not owned by the owner of HOME or is writable by
//! group or other users; it may be readable by them.
//!
//! What this protects and what it does not: an entry copied, synced, pasted or backed up
//! without `.master.key` cannot be read. A program running as the same user can read both
//! files, so it is not kept out (the decision records this limit).
//!
//! Safety rules, checked on the opened handle so a path swapped between check and read is
//! not followed: no symlink, a regular file; on Unix the owner is the owner of `HOME` and no
//! group or other permission bits on the vault's files and folders; bounded sizes. A write goes
//! to a new `0600` file in the same folder, then is renamed over the entry.
//!
//! No value, length or fingerprint ever appears in an answer, error or log. A value comes in
//! on stdin (never argv), and an interactive terminal is refused, since the value would be
//! shown while typed; only `key-set --prompt` reads a terminal, with echo off
//! ([`crate::key_prompt`], card C-54 S1).

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde_json::{json, Value};
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// Folder of the vault under the home state directory.
pub const VAULT_DIR: &str = "vault";
/// The machine key file inside the vault folder.
pub const MASTER_KEY_FILE: &str = ".master.key";
/// The folder for keys shared by every project.
pub const SHARED_DIR: &str = "_shared";
/// The start of a named key's folder. [`folder_name`] never starts a name with `_`, so no
/// project can take such a folder.
const NAMED_PREFIX: &str = "_name-";
/// The binding record in a project's vault folder.
const BINDING_FILE: &str = "glm.use";
/// Largest binding record read: 15 names of at most 32 bytes each, 14 separators and the line
/// end (495 bytes), with room to spare (SPEC-20261209-glm-key-rotation D-6).
const BINDING_MAX: u64 = 512;
/// The turn record in a project's vault folder: the last name the bound bundle picked, one
/// line (D-1). Absent means no pick yet.
const TURN_FILE: &str = "glm.turn";
/// Largest turn record read: one name of at most 32 bytes and its line end, with room to spare.
const TURN_MAX: u64 = 64;
/// The lock file a pick of a bound bundle is taken under, in the project's vault folder: held
/// by a `create_new` private file, never flock (decision 137B: flock is unix-only).
const TURN_LOCK_FILE: &str = ".glm.turn.lock";
/// Pause between two attempts to take the turn lock.
const TURN_LOCK_RETRY_MS: u64 = 10;
/// Longest a launch waits for the turn lock before refusing with `key_turn_busy`.
const TURN_LOCK_WINDOW_MS: u64 = 2_000;
/// A turn lock older than this is stale: removed once and the take retried once.
const TURN_LOCK_STALE_MS: u64 = 10_000;
/// The machine-wide folder of the per-session live records (D-1 of
/// SPEC-20261226-glm-key-random-share): `<HOME state>/glm-key-live/<key>/<unique>.live`, one
/// record per launch of a named key, its exclusive flock the liveness.
const LIVE_DIR: &str = "glm-key-live";
/// The machine-wide pick lock over one pick critical section (REQ-7 of the same SPEC):
/// `<HOME state>/glm-key-pick.lock`, the turn lock's own rules at a machine-wide path.
const PICK_LOCK_FILE: &str = "glm-key-pick.lock";
/// The test seam of the pick's seed (REQ-2): `MOAI_TEST_PICK_SEED=<u64>` fixes the seeded
/// draw so a test can drive it. Release builds ignore the variable and draw from the
/// standard library's per-process hash keys (the `MOAI_TEST_FAULT` seam of
/// `src/project_update/claude_md.rs`; D-3).
const PICK_SEED_VAR: &str = "MOAI_TEST_PICK_SEED";
/// The sentence every surface shows for how the pick works (REQ-16 of the same SPEC).
const PICK_SCHEME: &str =
    "the launch picks at random one of the names with the fewest live sessions on this machine";
/// The environment variable the launcher pins the picked key's name to its host process with
/// (REQ-10 of SPEC-20261209-glm-key-rotation): the name only, never a value. [`helper_value`]
/// prefers it (REQ-11, D-4), so a running session keeps its key for its whole life.
pub const GLM_KEY_NAME_VAR: &str = "MOAI_GLM_KEY_NAME";
/// The refusal of a project command run outside a git work tree.
const OUTSIDE_PROJECT: &str = "not inside a git work tree: run it in the project, or use --shared for a key every project uses";
/// Largest stdin value read (and the legacy key file bound of #2359).
pub const VALUE_FILE_MAX: u64 = 65_536;
/// Largest value `key-set` stores (pre-audit B1: whatever is stored reads back).
pub const VALUE_MAX: usize = 65_535;
const MAGIC: &[u8] = b"MOAIKV1\n";
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
const MASTER_LEN: usize = 32;
/// Largest entry file read: the header, the nonce, the largest value and the tag
/// (8 + 24 + 65,535 + 16 = 65,583 bytes).
pub const ENTRY_FILE_MAX: u64 = (MAGIC.len() + NONCE_LEN + VALUE_MAX + TAG_LEN) as u64;

/// A refusal with a fixed, machine-readable code (design §3.3) and the next action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocked {
    pub code: &'static str,
    pub reason: String,
    pub next: String,
}

impl Blocked {
    /// No vault entry, but a legacy key file exists (`file` relative to HOME). Its content is
    /// not read (user decision, Issue #2393 comment 6778150969).
    pub fn legacy_key_only(file: &str) -> Self {
        Blocked::new(
            "legacy_key_only",
            format!(
                "the vault holds no glm key; ~/{file} exists but is no longer read"
            ),
            "preview the move with `moai key-import-plan glm` (then `key-import-apply`), or store a key with `moai key-set glm` (value on stdin); the old file is left as it is",
        )
    }

    fn new(code: &'static str, reason: impl Into<String>, next: impl Into<String>) -> Self {
        Self {
            code,
            reason: reason.into(),
            next: next.into(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({"code": self.code, "reason": self.reason, "next": self.next})
    }
}

/// Where an entry lives: a project's folder, the shared one or a named key's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Project(String),
    Shared,
    /// A named glm key, held by its folder `_name-<name>`. [`named_scope`] makes it and holds
    /// the name rule.
    Named(String),
}

impl Scope {
    pub fn folder(&self) -> &str {
        match self {
            Scope::Project(f) | Scope::Named(f) => f,
            Scope::Shared => SHARED_DIR,
        }
    }

    /// The `key-set` flag that selects this scope, for the next-action hints.
    fn flag(&self) -> String {
        match self {
            Scope::Project(_) => String::new(),
            Scope::Shared => " --shared".into(),
            Scope::Named(_) => format!(" --name {}", self.key_name().unwrap_or_default()),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Scope::Project(_) => "project",
            Scope::Shared => "shared",
            Scope::Named(_) => "named",
        }
    }

    /// The name of a named key; `None` for the other scopes.
    pub fn key_name(&self) -> Option<&str> {
        match self {
            Scope::Named(f) => Some(f.strip_prefix(NAMED_PREFIX).unwrap_or(f)),
            Scope::Project(_) | Scope::Shared => None,
        }
    }
}

/// A provider name: 1–32 of `a-z`, `0-9`, `-`, starting with a letter. It becomes a file
/// name, so nothing else is accepted.
pub fn check_provider(provider: &str) -> Result<()> {
    let ok = (1..=32).contains(&provider.len())
        && provider.as_bytes()[0].is_ascii_lowercase()
        && provider
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok {
        Ok(())
    } else {
        Err("provider must be 1-32 characters of a-z, 0-9 and '-', starting with a letter".into())
    }
}

/// Named keys exist for the provider `glm` alone. The refusal does not repeat the argument.
pub fn check_named_provider(provider: &str) -> Result<()> {
    if provider == crate::glm_settings::PROVIDER {
        Ok(())
    } else {
        Err("named keys are for the provider glm only".into())
    }
}

/// A key name: the characters of a provider name, and without the shape of a secret. The
/// refusal never repeats the name, which may be a key typed in the wrong place.
fn check_key_name(name: &str) -> Result<()> {
    if check_provider(name).is_err() || crate::secret_shaped(name) {
        return Err(
            "a key name is 1-32 characters of a-z, 0-9 and '-', starting with a letter, and \
             must not look like a secret; the name given is not repeated here"
                .into(),
        );
    }
    Ok(())
}

/// The scope of the named key `name`, refused for another provider than glm or for a name that
/// breaks the rule.
pub fn named_scope(provider: &str, name: &str) -> Result<Scope> {
    check_named_provider(provider)?;
    check_key_name(name)?;
    Ok(Scope::Named(format!("{NAMED_PREFIX}{name}")))
}

/// The home directory: `HOME`, or `USERPROFILE` on Windows when `HOME` is unset.
pub fn home() -> Result<PathBuf> {
    home_from(
        std::env::var_os("HOME"),
        std::env::var_os("USERPROFILE"),
        cfg!(windows),
    )
}

/// [`home`] from given values, so the rule is tested on every OS and shared (the build folder
/// of `lane-env` and `heavy-slot-acquire` reads the home this way too): `HOME`, or on Windows
/// `USERPROFILE` when `HOME` is unset. An empty value counts as unset.
pub fn home_from(
    home: Option<std::ffi::OsString>,
    userprofile: Option<std::ffi::OsString>,
    windows: bool,
) -> Result<PathBuf> {
    home.filter(|h| !h.is_empty())
        .or_else(|| {
            windows
                .then_some(userprofile)
                .flatten()
                .filter(|u| !u.is_empty())
        })
        .map(PathBuf::from)
        .ok_or_else(|| "HOME is not set".to_string())
}

/// The project folder name (decision 2 of 6778671862, choice 4 of 6777331104):
/// `<name>-<first 8 hex of clone_id>`. `<name>` is the profile's `project_id` when there is
/// one, else the primary worktree's folder name; it is lowercased, every character other than
/// `a-z`, `0-9` and `-` becomes `-`, runs of `-` collapse, `-` is trimmed at both ends, it is
/// cut to 40 characters, and an empty result becomes `project`. The result can never be
/// empty, start with `.`, hold `/`, or be `..` or `_shared`.
pub fn folder_name(project_id: Option<&str>, primary_dir: &str, clone_hex: &str) -> String {
    let raw = project_id
        .filter(|p| !p.trim().is_empty())
        .unwrap_or(primary_dir);
    let mut name = String::new();
    for ch in raw.chars().flat_map(char::to_lowercase) {
        let c = if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            ch
        } else {
            '-'
        };
        if c == '-' && (name.is_empty() || name.ends_with('-')) {
            continue;
        }
        name.push(c);
    }
    let mut name: String = name.trim_end_matches('-').chars().take(40).collect();
    while name.ends_with('-') {
        name.pop();
    }
    if name.is_empty() {
        name = "project".into();
    }
    let hex: String = clone_hex
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    format!("{name}-{hex}")
}

/// The project scope of `dir` from the workspace identity resolved against the HOME given
/// (`identity_in`), or `None` outside a git work tree. A HOME whose home state root is a symlink
/// is refused. `None` resolves no home state, as `identity_in` does. No git command is started
/// here beyond the identity's own.
pub fn project_scope_in(dir: &Path, home: Option<&Path>) -> Result<Option<Scope>> {
    project_scope_in_from(dir, home, None)
}

/// [`project_scope_in`] with the process's own HOME as the command edge read it, which decides the
/// environment of the git children (SPEC-20261124-identity-home-arg REQ-36).
pub fn project_scope_in_from(
    dir: &Path,
    home: Option<&Path>,
    process_home: Option<&Path>,
) -> Result<Option<Scope>> {
    scope_of_identity(&crate::identity::identity_in_from(dir, home, process_home)?)
}

fn scope_of_identity(id: &Value) -> Result<Option<Scope>> {
    if id["identity_status"] == "no_git" {
        return Ok(None);
    }
    if id["identity_status"] != "ok" {
        return Err("the workspace identity could not be resolved".into());
    }
    if id["work_tree"].is_null() {
        return Ok(None);
    }
    let clone = id["clone_id"].as_str().unwrap_or("");
    let clone_hex = clone.strip_prefix("sha256:").unwrap_or(clone);
    if clone_hex.len() < 8 {
        return Err("the workspace identity has no clone id".into());
    }
    // The primary worktree is the folder that holds the common git directory.
    let anchor = Path::new(id["clone_anchor"].as_str().unwrap_or(""));
    let primary = if anchor.file_name().is_some_and(|n| n == ".git") {
        anchor.parent().unwrap_or(anchor)
    } else {
        anchor
    };
    let primary_name = primary
        .file_name()
        .map(|n| n.to_string_lossy().trim_end_matches(".git").to_string())
        .unwrap_or_default();
    Ok(Some(Scope::Project(folder_name(
        id["project_id"].as_str(),
        &primary_name,
        clone_hex,
    ))))
}

/// The scope a `key-*` command works on: `--shared`, else the project of `dir` resolved against
/// `home`. Outside a git work tree only `--shared` is possible.
pub fn scope_for(dir: &Path, shared: bool, home: Option<&Path>) -> Result<Scope> {
    scope_for_from(dir, shared, home, None)
}

/// [`scope_for`] with the process's own HOME (see [`project_scope_in_from`]).
pub fn scope_for_from(
    dir: &Path,
    shared: bool,
    home: Option<&Path>,
    process_home: Option<&Path>,
) -> Result<Scope> {
    if shared {
        return Ok(Scope::Shared);
    }
    project_scope_in_from(dir, home, process_home)?.ok_or_else(|| OUTSIDE_PROJECT.to_string())
}

/// [`scope_for`] the current directory, with the HOME the vault itself uses ([`home`]); with
/// none, no HOME is given.
pub fn scope_here(shared: bool) -> Result<Scope> {
    let dir = std::env::current_dir().map_err(|_| "the current directory is unreadable")?;
    let process_home = crate::layout::environment_home();
    scope_for_from(
        &dir,
        shared,
        home().ok().as_deref(),
        process_home.as_deref(),
    )
}

/// The scope a `key-*` command works on: the named key of `--name`, else [`scope_here`].
pub fn command_scope(provider: &str, name: Option<&str>, shared: bool) -> Result<Scope> {
    match name {
        Some(name) => named_scope(provider, name),
        None => scope_here(shared),
    }
}

/// The project of the current directory, whose binding `key-use` writes or removes.
pub fn project_here() -> Result<Scope> {
    scope_here(false).map_err(|e| {
        if e == OUTSIDE_PROJECT {
            "not inside a git work tree: run it in the project whose key you are choosing".into()
        } else {
            e
        }
    })
}

fn state_dir(home: &Path) -> PathBuf {
    crate::home_root::path(home)
}

fn vault_dir(home: &Path) -> PathBuf {
    state_dir(home).join(VAULT_DIR)
}

fn master_path(home: &Path) -> PathBuf {
    vault_dir(home).join(MASTER_KEY_FILE)
}

fn scope_dir(home: &Path, scope: &Scope) -> PathBuf {
    vault_dir(home).join(scope.folder())
}

pub fn entry_path(home: &Path, scope: &Scope, provider: &str) -> PathBuf {
    scope_dir(home, scope).join(format!("{provider}.key"))
}

fn binding_path(home: &Path, folder: &str) -> PathBuf {
    vault_dir(home).join(folder).join(BINDING_FILE)
}

/// A refusal as one line of a command's error: code, reason and next action.
fn refusal(b: Blocked) -> String {
    format!("{}: {} (next: {})", b.code, b.reason, b.next)
}

/// Whether an error says nothing is there: the path is absent, or something on the way to it is
/// not a folder.
fn nothing_there(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    matches!(e.kind(), NotFound | NotADirectory)
}

/// The Unix permission and owner rule for one opened object.
#[cfg(unix)]
fn unix_unsafe(meta: &fs::Metadata, home: &Path, path: &Path, dir: bool) -> Option<Blocked> {
    use std::os::unix::fs::MetadataExt;
    let shown = path.display();
    let Ok(home_meta) = fs::metadata(home) else {
        // Without HOME's owner nothing can be checked: refuse rather than call it safe.
        return Some(Blocked::new(
            "key_file_unsafe",
            format!("cannot read HOME to check the owner of {shown}"),
            "check that HOME points at your home folder",
        ));
    };
    match owner_mode_problem(meta.uid(), meta.mode(), home_meta.uid()) {
        None => None,
        Some(OwnerModeProblem::Owner) => Some(Blocked::new(
            "key_file_unsafe",
            format!("{shown} is not owned by the owner of HOME"),
            format!(
                "chown the {} to your user",
                if dir { "folder" } else { "file" }
            ),
        )),
        Some(OwnerModeProblem::Mode) => {
            let fix = if dir { "700" } else { "600" };
            Some(Blocked::new(
                "key_file_unsafe",
                format!("{shown} is readable or writable by other users"),
                format!("chmod {fix} {shown}"),
            ))
        }
    }
}

/// What is wrong with an object's owner and mode, if anything (pure, so the owner rule can be
/// tested without a second user — pre-audit N1).
#[cfg_attr(not(unix), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
enum OwnerModeProblem {
    Owner,
    Mode,
}

#[cfg_attr(not(unix), allow(dead_code))]
fn owner_mode_problem(uid: u32, mode: u32, home_uid: u32) -> Option<OwnerModeProblem> {
    if uid != home_uid {
        return Some(OwnerModeProblem::Owner);
    }
    (mode & 0o077 != 0).then_some(OwnerModeProblem::Mode)
}

#[cfg(not(unix))]
fn unix_unsafe(_: &fs::Metadata, _: &Path, _: &Path, _: bool) -> Option<Blocked> {
    // Windows: the profile folder's ACL is inherited (design §3.2); no mode bits to check.
    None
}

/// A vault folder's state: absent is fine (nothing stored there yet), anything but a private
/// real directory is unsafe.
fn check_dir(home: &Path, dir: &Path) -> std::result::Result<bool, Blocked> {
    match fs::symlink_metadata(dir) {
        Err(_) => Ok(false),
        Ok(m) if !m.is_dir() => Err(Blocked::new(
            "key_file_unsafe",
            format!("{} is not a real folder", dir.display()),
            "move it away; the folder is created on the next key-set",
        )),
        Ok(m) => match unix_unsafe(&m, home, dir, true) {
            Some(b) => Err(b),
            None => Ok(true),
        },
    }
}

/// The Unix rule of the state folder: the owner rule of [`unix_unsafe`], and no write bit for
/// group or other users. They may read it.
#[cfg(unix)]
fn state_folder_unsafe(meta: &fs::Metadata, home: &Path, dir: &Path) -> Option<Blocked> {
    use std::os::unix::fs::MetadataExt;
    let Ok(home_meta) = fs::metadata(home) else {
        return unix_unsafe(meta, home, dir, true);
    };
    // Of the group and other bits, only the write bits are held against this folder.
    match owner_mode_problem(meta.uid(), meta.mode() & 0o022, home_meta.uid()) {
        None => None,
        Some(OwnerModeProblem::Owner) => unix_unsafe(meta, home, dir, true),
        Some(OwnerModeProblem::Mode) => Some(Blocked::new(
            "key_file_unsafe",
            format!("{} is writable by other users", dir.display()),
            format!("chmod go-w {}", dir.display()),
        )),
    }
}

#[cfg(not(unix))]
fn state_folder_unsafe(_: &fs::Metadata, _: &Path, _: &Path) -> Option<Blocked> {
    // As in `unix_unsafe`: there are no mode bits to check.
    None
}

/// The rule for the state folder under HOME, asked before an entry or a legacy key file is
/// looked at. Every scope refuses a link, so nothing behind it is read or reported (REQ-4 to
/// REQ-6 of SPEC-20261201-key-vault-leaks). The `named` reads and writes also ask that it is
/// absent, or a real folder owned by the owner of HOME that group and other users cannot write
/// to (REQ-13 of SPEC-20261201-glm-key-modes); the others ask nothing more.
fn check_state_folder(home: &Path, named: bool) -> std::result::Result<(), Blocked> {
    let dir = state_dir(home);
    let refuse = |why: &str, next: &str| {
        Blocked::new(
            "key_file_unsafe",
            format!("{} {why}", dir.display()),
            next.to_string(),
        )
    };
    let found = fs::symlink_metadata(&dir);
    if !named && !found.as_ref().is_ok_and(|m| m.file_type().is_symlink()) {
        return Ok(());
    }
    match found {
        Err(e) if nothing_there(&e) => Ok(()),
        Err(_) => Err(refuse(
            "cannot be checked",
            "check the permissions of your home folder",
        )),
        Ok(m) if !m.is_dir() => Err(refuse(
            "is not a real folder",
            "replace it with a real folder",
        )),
        // The permission rule of the state folder.
        Ok(m) => state_folder_unsafe(&m, home, &dir).map_or(Ok(()), Err),
    }
}

/// [`check_state_folder`], then the vault folder and `folder` inside it, before a named write.
fn check_named_folders(home: &Path, folder: &Path) -> std::result::Result<(), Blocked> {
    check_state_folder(home, true)?;
    check_dir(home, &vault_dir(home))?;
    check_dir(home, folder)?;
    Ok(())
}

/// Opens a file for reading without following a symlink (and without blocking on a FIFO).
fn open_nofollow(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    options.open(path)
}

/// The bytes of a private file of at most `max` bytes: `Ok(None)` when it does not exist,
/// `Err` when it breaks a safety rule. `hint` is the next action named in a refusal.
fn read_private(
    home: &Path,
    path: &Path,
    max: u64,
    hint: &str,
) -> std::result::Result<Option<Vec<u8>>, Blocked> {
    let unsafe_file = |why: &str| {
        Blocked::new(
            "key_file_unsafe",
            format!("{} {why}", path.display()),
            hint.to_string(),
        )
    };
    let file = match open_nofollow(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        // A symlink (O_NOFOLLOW) or an unopenable file.
        Err(_) => return Err(unsafe_file("is not a readable regular file")),
    };
    let meta = file
        .metadata()
        .map_err(|_| unsafe_file("metadata is unreadable"))?;
    if !meta.is_file() {
        return Err(unsafe_file("is not a regular file"));
    }
    if let Some(b) = unix_unsafe(&meta, home, path, false) {
        return Err(b);
    }
    if meta.len() > max {
        return Err(unsafe_file(&format!("is larger than {max} bytes")));
    }
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unsafe_file("is unreadable"))?;
    if bytes.len() as u64 > max {
        return Err(unsafe_file(&format!("is larger than {max} bytes")));
    }
    Ok(Some(bytes))
}

/// The one rule for a value (shared with the launcher, #2359 AC4): surrounding whitespace
/// is dropped; empty, whitespace-only or control-character values are no value.
pub fn usable_value(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && !value.chars().any(char::is_control)).then(|| value.to_string())
}

/// The associated data of an entry: the format, the folder and the provider.
fn aad(folder: &str, provider: &str) -> Vec<u8> {
    format!("moai-cli vault v1|{folder}|{provider}").into_bytes()
}

/// The machine key, when present and valid. A file of another length is unsafe.
fn load_master(home: &Path) -> std::result::Result<Option<[u8; MASTER_LEN]>, Blocked> {
    let path = master_path(home);
    let hint = "restore the vault's .master.key from your backup; without it the stored keys cannot be read";
    match read_private(home, &path, MASTER_LEN as u64, hint)? {
        None => Ok(None),
        Some(bytes) => bytes.try_into().map(Some).map_err(|_| {
            Blocked::new(
                "key_file_unsafe",
                format!("{} is not a {MASTER_LEN}-byte key", path.display()),
                hint,
            )
        }),
    }
}

/// Every `*.key` entry under the vault folder, one folder deep.
fn has_entries(home: &Path) -> bool {
    let Ok(dirs) = fs::read_dir(vault_dir(home)) else {
        return false;
    };
    dirs.flatten().any(|d| {
        fs::read_dir(d.path()).is_ok_and(|mut files| {
            files.any(|f| f.is_ok_and(|f| f.path().extension().is_some_and(|e| e == "key")))
        })
    })
}

/// The machine key for a write: the existing one, else a new random one made with
/// `create_new` (so two concurrent first writes never make two keys). When entries exist but
/// the key does not, nothing is made: a new key could never read those entries.
fn ensure_master(home: &Path) -> Result<[u8; MASTER_LEN]> {
    let to_text = |b: Blocked| format!("{}: {}", b.code, b.reason);
    if let Some(key) = load_master(home).map_err(to_text)? {
        return Ok(key);
    }
    if has_entries(home) {
        return Err(format!(
            "key_file_unsafe: the vault holds entries but {} is missing; restore it, or remove the entries before storing a new key",
            master_path(home).display()
        ));
    }
    let key = XChaCha20Poly1305::generate_key(&mut OsRng);
    let path = master_path(home);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    match options.open(&path) {
        Ok(mut f) => {
            let written = f.write_all(&key).and_then(|_| f.sync_all());
            if written.is_err() {
                let _ = fs::remove_file(&path);
                return Err(format!("cannot write {}", path.display()));
            }
        }
        // Another writer made it first: use that one.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(format!("cannot create {}", path.display())),
    }
    load_master(home)
        .map_err(to_text)?
        .ok_or_else(|| format!("{} vanished while it was made", path.display()))
}

/// Encrypts `value` for `folder`/`provider` with a fresh random nonce.
fn seal(key: &[u8; MASTER_LEN], folder: &str, provider: &str, value: &str) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| "bad machine key length")?;
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let aad = aad(folder, provider);
    let sealed = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: value.as_bytes(),
                aad: &aad,
            },
        )
        .map_err(|_| "encryption failed")?;
    let mut out = Vec::with_capacity(MAGIC.len() + NONCE_LEN + sealed.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Decrypts an entry. Anything without the header, too short, altered, moved to another
/// folder or provider, or encrypted with another key is refused without a value.
fn open_sealed(
    key: &[u8; MASTER_LEN],
    folder: &str,
    provider: &str,
    bytes: &[u8],
    path: &Path,
    hint: &str,
) -> std::result::Result<String, Blocked> {
    let refuse = |why: &str| {
        Blocked::new(
            "key_file_unsafe",
            format!("{} {why}", path.display()),
            hint.to_string(),
        )
    };
    let Some(rest) = bytes.strip_prefix(MAGIC) else {
        return Err(refuse("is not a moai vault entry (no MOAIKV1 header)"));
    };
    if rest.len() < NONCE_LEN + TAG_LEN {
        return Err(refuse("is too short to be a vault entry"));
    }
    let (nonce, sealed) = rest.split_at(NONCE_LEN);
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| refuse("cannot be read"))?;
    let aad = aad(folder, provider);
    let plain = cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: sealed,
                aad: &aad,
            },
        )
        .map_err(|_| {
            refuse("cannot be decrypted with this machine's key (altered, moved or made with another key)")
        })?;
    let text = String::from_utf8(plain).map_err(|_| refuse("does not hold text"))?;
    usable_value(&text).ok_or_else(|| {
        Blocked::new(
            "key_absent",
            format!("{} holds no usable value", path.display()),
            hint.to_string(),
        )
    })
}

/// The value of one scope's entry: `Ok(None)` when no entry exists, `Err` when the vault, the
/// entry or the machine key breaks a rule, or the entry does not decrypt.
pub fn read_entry(
    home: &Path,
    scope: &Scope,
    provider: &str,
) -> std::result::Result<Option<String>, Blocked> {
    check_provider(provider)
        .map_err(|e| Blocked::new("key_absent", e, "use a valid provider name"))?;
    check_state_folder(home, matches!(scope, Scope::Named(_)))?;
    if !check_dir(home, &vault_dir(home))? || !check_dir(home, &scope_dir(home, scope))? {
        return Ok(None);
    }
    let path = entry_path(home, scope, provider);
    let hint = format!(
        "remove it and run: moai key-set {provider}{} (value on stdin)",
        scope.flag()
    );
    let Some(bytes) = read_private(home, &path, ENTRY_FILE_MAX, &hint)? else {
        return Ok(None);
    };
    let Some(key) = load_master(home)? else {
        return Err(Blocked::new(
            "key_file_unsafe",
            format!(
                "{} exists but {} is missing",
                path.display(),
                master_path(home).display()
            ),
            "restore the vault's .master.key from your backup, or remove the entry and store the key again",
        ));
    };
    open_sealed(&key, scope.folder(), provider, &bytes, &path, &hint).map(Some)
}

/// The names in the binding record of the project folder `folder`, or `None` when there is no
/// record: a comma-separated name list on one line, where an earlier single-name record reads
/// as a list of one (REQ-3 of SPEC-20261209-glm-key-rotation). A record that exists and cannot
/// be used is a refusal that never quotes its content. Public for a caller outside this
/// module, such as `key-status`, which shows the bound names of a bundle.
pub fn binding_names(
    home: &Path,
    folder: &str,
) -> std::result::Result<Option<Vec<String>>, Blocked> {
    let record = binding_path(home, folder);
    match fs::symlink_metadata(&record) {
        Ok(_) => {}
        Err(e) if nothing_there(&e) => return Ok(None),
        Err(_) => {
            // Whether a record exists cannot be told. The project entry's own refusal comes
            // first, as it did before there were bindings.
            let project = Scope::Project(folder.to_string());
            read_entry(home, &project, crate::glm_settings::PROVIDER)?;
            return Err(Blocked::new(
                "key_file_unsafe",
                format!("{} cannot be checked", record.display()),
                "check the permissions of the folders above it",
            ));
        }
    }
    check_named_folders(home, &vault_dir(home).join(folder))?;
    let hint = "remove it with `moai key-use glm --clear`";
    let Some(bytes) = read_private(home, &record, BINDING_MAX, hint)? else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).unwrap_or_default();
    parse_binding_names(&record, &text).map(Some)
}

/// The one refusal of a record that cannot be used as a name list: one fixed sentence that
/// never quotes the record's content — an item may be a key typed in the wrong place.
fn parse_binding_names(record: &Path, text: &str) -> std::result::Result<Vec<String>, Blocked> {
    let unusable = || {
        Blocked::new(
            "key_binding_unusable",
            format!("{} does not hold key names", record.display()),
            "record the names again",
        )
    };
    // The record is split on `,` and nothing is trimmed: a space inside an item fails the name
    // rule, which is the refusal (REQ-1). Empty items and duplicate items refuse too.
    let mut names: Vec<String> = Vec::new();
    for item in text.strip_suffix('\n').unwrap_or(text).split(',') {
        if item.is_empty() || check_key_name(item).is_err() || names.iter().any(|n| n == item) {
            return Err(unusable());
        }
        names.push(item.to_string());
    }
    Ok(names)
}

/// The first name in the binding record of the project folder `folder` — the name a
/// single-name record has always held — or `None` when there is no record. A bundle's plain
/// read answers its first name; the rotation is the launcher's, through [`advance_turn`].
fn binding(home: &Path, folder: &str) -> std::result::Result<Option<String>, Blocked> {
    Ok(binding_names(home, folder)?.and_then(|names| names.into_iter().next()))
}

/// What the binding of the project folder `folder` picks: `None` when the project has no
/// binding, else the named key and its scope. A binding that cannot be read, or whose key is
/// absent or unusable, is a refusal naming the command that fixes it; the caller reads no later
/// source.
pub fn bound_key(
    home: &Path,
    folder: &str,
) -> std::result::Result<Option<(String, Scope)>, Blocked> {
    let name = match binding(home, folder) {
        Ok(None) => return Ok(None),
        Ok(Some(name)) => name,
        Err(b) => {
            return Err(Blocked::new(
                b.code,
                format!("the key binding of this project cannot be used: {}", b.reason),
                format!(
                    "{}; `moai key-use glm <name>` records a binding and `moai key-use glm --clear` removes it",
                    b.next
                ),
            ))
        }
    };
    let scope = Scope::Named(format!("{NAMED_PREFIX}{name}"));
    let choose = "choose another with `moai key-use glm <name>`, or remove the binding with `moai key-use glm --clear`";
    match read_entry(home, &scope, crate::glm_settings::PROVIDER) {
        Ok(Some(value)) => Ok(Some((value, scope))),
        Ok(None) => Err(Blocked::new(
            "key_absent",
            format!("this project is bound to the key `{name}`, and no key of that name is stored"),
            format!("store it with `moai key-set glm --name {name}` (value on stdin), {choose}"),
        )),
        Err(b) => Err(Blocked::new(
            b.code,
            format!(
                "this project is bound to the key `{name}`, which cannot be used: {}",
                b.reason
            ),
            format!("{}; or {choose}", b.next),
        )),
    }
}

/// The launcher's read (decision 4 of 6778671862): for glm the key bound to the project
/// ([`bound_key`]), then the project's entry, then the shared one. A binding or a project entry
/// that exists but breaks a rule stops here; only an absent one falls through to the next.
pub fn read(
    home: &Path,
    project: Option<&Scope>,
    provider: &str,
) -> std::result::Result<Option<(String, Scope)>, Blocked> {
    if let Some(scope) = project {
        if let Scope::Project(folder) = scope {
            if provider == crate::glm_settings::PROVIDER {
                if let Some(bound) = bound_key(home, folder)? {
                    return Ok(Some(bound));
                }
            }
        }
        if let Some(value) = read_entry(home, scope, provider)? {
            return Ok(Some((value, scope.clone())));
        }
    }
    Ok(read_entry(home, &Scope::Shared, provider)?.map(|v| (v, Scope::Shared)))
}

/// [`read`] for the project of the current directory (the launcher's entry point). A project
/// that cannot be resolved is a refusal, not a silent skip to the shared folder.
pub fn read_here(
    home: &Path,
    provider: &str,
) -> std::result::Result<Option<(String, Scope)>, Blocked> {
    read_here_from(home, provider, None)
}

/// [`read_here`] with the process's own HOME (see [`project_scope_in_from`]).
pub fn read_here_from(
    home: &Path,
    provider: &str,
    process_home: Option<&Path>,
) -> std::result::Result<Option<(String, Scope)>, Blocked> {
    let unresolved = |why: String| {
        Blocked::new(
            "key_absent",
            format!("cannot resolve the project for the vault: {why}"),
            format!("run it inside the project, or store the key with `moai key-set {provider} --shared`"),
        )
    };
    let dir = std::env::current_dir()
        .map_err(|_| unresolved("the current directory is unreadable".into()))?;
    let project = project_scope_in_from(&dir, Some(home), process_home).map_err(unresolved)?;
    read(home, project.as_ref(), provider)
}

/// The moved-folder warning (REQ-3 of SPEC-20261202-key-cli-usability): the project of the
/// current folder resolves the way the launcher's read does, to a vault folder that holds
/// neither a binding record nor an entry, while a sibling folder with the same `<name>-`
/// prefix and another hex holds one — the shape of a folder that was moved or renamed, or of
/// a second clone of the same project. The sentence is fixed (D-5): it names both
/// possibilities and both commands that re-record the key, never quotes the sibling folder's
/// name, and holds no key value, length or fingerprint anywhere. A present binding or entry,
/// no matching sibling, and every refused read answer `None` (REQ-4): nothing here changes
/// what a read answers.
pub fn moved_folder_warning(provider: &str) -> Option<String> {
    if provider != crate::glm_settings::PROVIDER {
        return None;
    }
    let home = home().ok()?;
    let process_home = crate::layout::environment_home();
    let dir = std::env::current_dir().ok()?;
    let folder = match project_scope_in_from(&dir, Some(&home), process_home.as_deref()) {
        Ok(Some(Scope::Project(folder))) => folder,
        _ => return None,
    };
    // The project's own record and entry must both be absent: one present answers as before,
    // and one that breaks a rule stops the read instead.
    if !matches!(binding(&home, &folder), Ok(None)) {
        return None;
    }
    let scope = Scope::Project(folder.clone());
    if !matches!(read_entry(&home, &scope, provider), Ok(None)) {
        return None;
    }
    // `<name>-<first 8 hex>` (see [`folder_name`]): the name part with its dash, and the hex.
    const HEX: usize = 8;
    if folder.len() < HEX + 2 {
        return None;
    }
    let split = folder.len() - HEX - 1;
    let hex = &folder[split + 1..];
    let prefix = &folder[..split + 1];
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let vault = vault_dir(&home);
    let entries = match fs::read_dir(&vault) {
        Ok(entries) => entries,
        Err(_) => return None,
    };
    // The siblings that hold an entry or a record, with the key name each binding record
    // names, sorted so one folder always answers the same sentence.
    let mut holding: Vec<(String, Option<String>)> = Vec::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        let Some(rest) = name.strip_prefix(prefix) else {
            continue;
        };
        if rest.len() != HEX || rest == hex || !rest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let dir = vault.join(name);
        let holds = fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir())
            && (fs::symlink_metadata(entry_path(
                &home,
                &Scope::Project(name.to_string()),
                provider,
            ))
            .is_ok()
                || fs::symlink_metadata(binding_path(&home, name)).is_ok());
        if holds {
            let bound = binding(&home, name).ok().flatten();
            holding.push((name.to_string(), bound));
        }
    }
    holding.sort();
    match holding.iter().find_map(|(_, bound)| bound.as_deref()) {
        Some(name) => Some(moved_folder_sentence(name)),
        None if holding.is_empty() => None,
        None => Some(moved_folder_sentence("<name>")),
    }
}

/// The one fixed sentence of the warning: a fixed shape whose only variable is the key name a
/// sibling's binding record names, else the placeholder the docs show.
fn moved_folder_sentence(name: &str) -> String {
    format!(
        "no key is stored for this folder's current name: the key may be stored under an \
         earlier name of this folder, or this folder may be another clone of the same \
         project; record the key again with `moai key-use glm {name}`, or set the shared \
         key again with `moai key-set glm --shared`"
    )
}

/// `key-helper` (SPEC-20261122-glm-profile REQ-8, REQ-9): the key Claude Code's `apiKeyHelper`
/// reads from stdout. It resolves the entry through [`read_here_from`], the read the launcher
/// makes, so the two cannot name different entries for one folder. With the rotation
/// (SPEC-20261209-glm-key-rotation) it prefers [`GLM_KEY_NAME_VAR`] first (REQ-11, D-4): the
/// launcher pins the name of the key it picked to the host process, so a running session keeps
/// its key for its whole life however the vault's turn record moves afterwards. A pinned name
/// that is no stored glm key falls through to the read below, which is the behavior before
/// this change; a stored entry that breaks a rule stops with that entry's refusal. The key
/// goes only to a stdout that is not a terminal. A refusal is one plain line that holds no
/// key, no length and no fingerprint, and never the provider argument as typed (a key typed
/// there stays unechoed).
pub fn helper_value(
    provider: &str,
    stdout_is_terminal: bool,
) -> std::result::Result<String, String> {
    if stdout_is_terminal {
        return Err(
            "key-helper: refusing to print a key to a terminal; Claude Code runs this command with a pipe"
                .into(),
        );
    }
    check_provider(provider)
        .map_err(|_| "key-helper: the provider name is not valid".to_string())?;
    let home = home().map_err(|e| format!("key-helper: {e}"))?;
    // REQ-11: the pinned name outranks the read below, for glm only, and only while it names a
    // stored entry. The name arrived validated from the launcher, so a name that breaks the
    // rule here is a stale or hand-set variable and reads as unset.
    if provider == crate::glm_settings::PROVIDER {
        if let Some(name) = std::env::var(GLM_KEY_NAME_VAR)
            .ok()
            .filter(|n| !n.is_empty())
        {
            if let Ok(scope) = named_scope(provider, &name) {
                match read_entry(&home, &scope, provider) {
                    Ok(Some(value)) => return Ok(value),
                    // A name with no stored entry falls through to the read below (REQ-11).
                    Ok(None) => {}
                    Err(b) => {
                        return Err(format!(
                            "key-helper: blocked: {}: {} (next: {})",
                            b.code, b.reason, b.next
                        ))
                    }
                }
            }
        }
    }
    let process_home = crate::layout::environment_home();
    match read_here_from(&home, provider, process_home.as_deref()) {
        Ok(Some((value, _))) => Ok(value),
        Ok(None) => Err(
            "key-helper: no usable key for this provider in the vault; store one with: moai key-set <provider> --shared"
                .into(),
        ),
        // The read's reason and advice name the provider as given. Only the provider the
        // launcher itself passes is repeated; any other argument gets the code alone.
        Err(b) if provider == crate::glm_settings::PROVIDER => Err(format!(
            "key-helper: blocked: {}: {} (next: {})",
            b.code, b.reason, b.next
        )),
        Err(b) => Err(format!(
            "key-helper: blocked: {} (next: moai key-status <provider>)",
            b.code
        )),
    }
}

/// `key-status`: whether the scope's entry exists, passes the safety rules and decrypts.
/// Never the value, its length or a fingerprint.
pub fn status(home: &Path, scope: &Scope, provider: &str) -> Result<Value> {
    check_provider(provider)?;
    let (entry, blocked) = match read_entry(home, scope, provider) {
        Ok(Some(_)) => ("present", None),
        Ok(None) => ("absent", None),
        Err(b) if b.code == "key_absent" => ("empty", Some(b)),
        Err(b) => ("unsafe", Some(b)),
    };
    Ok(with_name(
        json!({
            "provider": provider,
            "scope": scope.name(),
            "folder": scope.folder(),
            "entry": entry,
            "path": entry_path(home, scope, provider).to_string_lossy(),
            "blocked": blocked.map(|b| b.to_json()),
            "value_shown": false,
        }),
        scope,
    ))
}

/// Adds the key name to the answer of a command on a named key.
fn with_name(mut answer: Value, scope: &Scope) -> Value {
    if let Some(name) = scope.key_name() {
        answer["name"] = json!(name);
    }
    answer
}

/// `key-list` (REQ-10 of SPEC-20261202-key-cli-usability): every stored named glm key by name,
/// with its entry state and the project folders whose binding records name it. The enumeration
/// reads the vault's folder names only — no entry is opened to list them — and the state of
/// each name is the [`status`] answer. A binding record that cannot be read is reported in
/// `unread_records` and skips nothing (REQ-11). An absent vault answers an empty list.
// @cc:careful a record naming a key with no stored folder is listed through no entry of its
// own (SPEC-20261202-key-cli-usability D-4): only the bound-projects data of a listed name
// shows it, like `key-remove --name` and `key-which` already do.
pub fn list_names(home: &Path, provider: &str) -> Result<Value> {
    check_named_provider(provider)?;
    // The named grade of the state-folder rule, the one the other named reads run (REQ-11): a
    // state folder that is a link or writable by other users is refused before anything is
    // listed.
    check_state_folder(home, true).map_err(refusal)?;
    let vault = vault_dir(home);
    if !check_dir(home, &vault).map_err(refusal)? {
        // Absent vault: nothing is stored, so nothing is listed.
        return Ok(json!({
            "provider": provider,
            "keys": [],
            "unread_records": [],
            "value_shown": false,
        }));
    }
    let unlisted = || {
        refusal(Blocked::new(
            "key_file_unsafe",
            format!("{} cannot be listed", vault.display()),
            "check the permissions of the vault folder",
        ))
    };
    let mut names: Vec<String> = Vec::new();
    for item in fs::read_dir(&vault).map_err(|_| unlisted())? {
        let folder = item
            .map_err(|_| unlisted())?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if let Some(name) = folder.strip_prefix(NAMED_PREFIX) {
            names.push(name.to_string());
        }
    }
    names.sort();
    let mut keys = Vec::new();
    let mut unread_records = Vec::new();
    for name in &names {
        let mut entry = status(
            home,
            &Scope::Named(format!("{NAMED_PREFIX}{name}")),
            provider,
        )?;
        // A project folder that is a link or open to other users is refused here; a record
        // that cannot be read is reported, never skipped (REQ-11).
        let (projects, records) = bound_projects(home, name).map_err(refusal)?;
        entry["bound_projects"] = json!(projects);
        unread_records.extend(records);
        keys.push(entry);
    }
    // Two names report the same unread record's folder once each; one line in the answer.
    unread_records.sort();
    unread_records.dedup();
    // @cc:careful every entry keeps the `status` shape with `name` at its top level and its
    // bound folders in `bound_projects`: the key-list tests find an entry by a recursive search
    // for its `name` and read `entry` and the folder names from that one object.
    Ok(json!({
        "provider": provider,
        "keys": keys,
        "unread_records": unread_records,
        "value_shown": false,
    }))
}

/// Reads the value for `key-set` from `input`: at most [`VALUE_FILE_MAX`] bytes, one usable
/// value of at most [`VALUE_MAX`] bytes. The caller refuses an interactive terminal first.
pub fn read_value(mut input: impl Read) -> Result<String> {
    let mut bytes = Vec::new();
    input
        .by_ref()
        .take(VALUE_FILE_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "stdin read failed")?;
    if bytes.len() as u64 > VALUE_FILE_MAX {
        return Err("the value exceeds 64 KiB".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "the value is not UTF-8 text")?;
    let value = usable_value(&text).ok_or_else(|| {
        "no usable value on stdin (empty, whitespace only, or a control character)".to_string()
    })?;
    if value.len() > VALUE_MAX {
        return Err("the value exceeds 65,535 bytes".into());
    }
    Ok(value)
}

/// Creates a vault folder `0700` when absent (its parents too), and checks an existing one.
fn ensure_dir(home: &Path, dir: &Path) -> Result<()> {
    let to_text = |b: Blocked| format!("{}: {}", b.code, b.reason);
    if check_dir(home, dir).map_err(to_text)? {
        return Ok(());
    }
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(dir)
        .map_err(|_| format!("cannot create {}", dir.display()))?;
    check_dir(home, dir).map_err(to_text)?;
    Ok(())
}

/// `key-set`: encrypts `value` and writes it to a new `0600` file in the scope's folder, then
/// renames it over the entry. Makes the machine key on the first write. Answers without the
/// value.
pub fn set(home: &Path, scope: &Scope, provider: &str, value: &str) -> Result<Value> {
    write_entry(home, scope, provider, value, false)
}

/// [`set`] that never replaces an entry (#2871 I2 S3, the `update` keys layer): the new file is
/// published with a hard link, which fails when the entry exists.
pub(crate) fn set_new(home: &Path, scope: &Scope, provider: &str, value: &str) -> Result<Value> {
    write_entry(home, scope, provider, value, true)
}

fn write_entry(
    home: &Path,
    scope: &Scope,
    provider: &str,
    value: &str,
    exclusive: bool,
) -> Result<Value> {
    check_provider(provider)?;
    let value = usable_value(value).ok_or("no usable value")?;
    if value.len() > VALUE_MAX {
        return Err("the value exceeds 65,535 bytes".into());
    }
    if matches!(scope, Scope::Named(_)) {
        // Every folder of a named entry is checked before the machine key or a folder is made.
        check_named_folders(home, &scope_dir(home, scope)).map_err(refusal)?;
    }
    let vault = vault_dir(home);
    ensure_dir(home, &vault)?;
    let key = ensure_master(home)?;
    let dir = scope_dir(home, scope);
    ensure_dir(home, &dir)?;
    let entry = entry_path(home, scope, provider);
    // Refuse to replace something that is not a regular file (a symlink is not followed by
    // rename, but replacing a folder or a device would hide it).
    if let Ok(m) = fs::symlink_metadata(&entry) {
        if !m.is_file() && !m.file_type().is_symlink() {
            return Err(format!(
                "{} is not a regular file; move it away first",
                entry.display()
            ));
        }
    }
    let sealed = seal(&key, scope.folder(), provider, &value)?;
    if let Err(e) = publish(&dir, &entry, &sealed, exclusive) {
        if exclusive && e.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(format!(
                "{} already exists; nothing replaced",
                entry.display()
            ));
        }
        return Err(format!("cannot write {}", entry.display()));
    }
    Ok(with_name(
        json!({
            "provider": provider,
            "scope": scope.name(),
            "folder": scope.folder(),
            "path": entry.to_string_lossy(),
            "written": true,
            "encrypted": true,
            "value_shown": false,
        }),
        scope,
    ))
}

/// Writes `bytes` to a new `0600` file in `dir`, then renames it over `target`; with
/// `exclusive` it is hard-linked instead, which fails when `target` exists. The temporary file
/// is removed on every failure.
fn publish(dir: &Path, target: &Path, bytes: &[u8], exclusive: bool) -> std::io::Result<()> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    let tmp = dir.join(format!(".{name}.tmp-{}-{nanos}", std::process::id()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let written = (|| -> std::io::Result<()> {
        let mut f = options.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        if exclusive {
            let linked = fs::hard_link(&tmp, target);
            let _ = fs::remove_file(&tmp);
            linked
        } else {
            fs::rename(&tmp, target)
        }
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// `key-use glm <name[,name...]>` (SPEC-20261209-glm-key-rotation REQ-1): records `names` as
/// the project's binding, one line of comma-separated names. Nothing is written until every
/// name has passed the name rule and named a stored, readable entry (REQ-2), the list holds no
/// duplicate, and the record they join to stays within [`BINDING_MAX`] bytes (D-6). This is
/// the one binding entry: `src/ops/key_use.rs` parses the argument and every name binds
/// through here.
pub fn bind_names(home: &Path, project: &Scope, names: &[&str]) -> Result<Value> {
    let Scope::Project(folder) = project else {
        return Err("a binding needs a project".into());
    };
    if names.is_empty() {
        return Err("a binding needs at least one key name".into());
    }
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        named_scope(crate::glm_settings::PROVIDER, name)?;
        if seen.contains(name) {
            return Err("a binding list holds no duplicate name".into());
        }
        seen.push(name);
    }
    let record_text = format!("{}\n", names.join(","));
    if record_text.len() > BINDING_MAX as usize {
        return Err(format!(
            "the binding record of {} names exceeds {BINDING_MAX} bytes",
            names.len(),
        ));
    }
    // The single-bind rule per name: the key is stored and readable, else nothing is written.
    for name in names {
        let scope = named_scope(crate::glm_settings::PROVIDER, name)?;
        match read_entry(home, &scope, crate::glm_settings::PROVIDER) {
            Ok(Some(_)) => {}
            Ok(None) => {
                return Err(format!(
                    "key_absent: no key named `{name}` is stored (next: store it with `moai key-set glm --name {name}`, value on stdin)"
                ))
            }
            Err(b) => return Err(refusal(b)),
        }
    }
    let dir = scope_dir(home, project);
    check_named_folders(home, &dir).map_err(refusal)?;
    let record = binding_path(home, folder);
    // What is there is replaced only when it is a private file of a record's size: a link, a
    // folder or an open file stays, and the refusal says so.
    let hint = "remove it with `moai key-use glm --clear` (move a folder away yourself)";
    read_private(home, &record, BINDING_MAX, hint).map_err(refusal)?;
    ensure_dir(home, &dir)?;
    publish(&dir, &record, record_text.as_bytes(), false)
        .map_err(|_| format!("cannot write {}", record.display()))?;
    // `name` stays the first name, so today's readers of the answer stay honest.
    Ok(json!({
        "provider": crate::glm_settings::PROVIDER,
        "name": names[0],
        "names": names,
        "folder": folder,
        "path": record.to_string_lossy(),
        "written": true,
        "value_shown": false,
    }))
}

/// `key-use glm --clear`: removes the binding record of `project`, the turn record with it
/// (REQ-14 of SPEC-20261209-glm-key-rotation) and a stale turn lock best-effort, and no key
/// entry. A record that is a link loses the link only.
pub fn unbind(home: &Path, project: &Scope) -> Result<Value> {
    let Scope::Project(folder) = project else {
        return Err("a binding needs a project".into());
    };
    check_named_folders(home, &scope_dir(home, project)).map_err(refusal)?;
    let record = binding_path(home, folder);
    let removed = match fs::symlink_metadata(&record) {
        Err(e) if nothing_there(&e) => false,
        Err(_) => return Err(format!("{} cannot be checked", record.display())),
        Ok(m) if m.is_dir() => {
            return Err(format!(
                "{} is a folder; move it away first",
                record.display()
            ))
        }
        Ok(_) => {
            fs::remove_file(&record).map_err(|_| format!("cannot remove {}", record.display()))?;
            true
        }
    };
    // The turn record goes with the binding (REQ-14): a bundle recorded again starts from its
    // first name instead of an older pick.
    let turn = turn_path(home, folder);
    let turn_removed = match fs::symlink_metadata(&turn) {
        Err(e) if nothing_there(&e) => false,
        Err(_) => return Err(format!("{} cannot be checked", turn.display())),
        Ok(m) if m.is_dir() => {
            return Err(format!(
                "{} is a folder; move it away first",
                turn.display()
            ))
        }
        Ok(_) => {
            fs::remove_file(&turn).map_err(|_| format!("cannot remove {}", turn.display()))?;
            true
        }
    };
    // A stale turn lock is removed best-effort: its holder is gone with the binding. A fresh
    // one may be the live lock of a launch and is left alone.
    let lock = turn_lock_path(home, folder);
    if turn_lock_is_stale(&lock) {
        let _ = fs::remove_file(&lock);
    }
    Ok(json!({
        "provider": crate::glm_settings::PROVIDER,
        "folder": folder,
        "path": record.to_string_lossy(),
        "removed": removed,
        "turn_removed": turn_removed,
        "value_shown": false,
    }))
}

// ---- the turn record and the lock of a bound bundle (SPEC-20261209-glm-key-rotation) ----

/// The turn record path of the project folder `folder`: the sibling of the binding record.
fn turn_path(home: &Path, folder: &str) -> PathBuf {
    vault_dir(home).join(folder).join(TURN_FILE)
}

/// The turn lock path of the project folder `folder`.
fn turn_lock_path(home: &Path, folder: &str) -> PathBuf {
    vault_dir(home).join(folder).join(TURN_LOCK_FILE)
}

/// The last picked name in the project's turn record, or `None` when there is none ("no pick
/// yet"). The same private-file rules as the binding record; a record that holds no key name
/// is refused — a launch stops rather than picks from a record it cannot trust.
fn read_turn(home: &Path, folder: &str) -> std::result::Result<Option<String>, Blocked> {
    let record = turn_path(home, folder);
    let hint = "remove it with `moai key-use glm --clear`";
    let Some(bytes) = read_private(home, &record, TURN_MAX, hint)? else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).unwrap_or_default();
    let name = text.strip_suffix('\n').unwrap_or(&text);
    if check_key_name(name).is_err() {
        return Err(Blocked::new(
            "key_turn_unusable",
            format!("{} does not hold one key name", record.display()),
            "remove it; the next launch picks the first name of the bundle",
        ));
    }
    Ok(Some(name.to_string()))
}

/// The name after the last picked one, wrapping past the end to the first. No usable pick yet
/// (`None`), or a pick that is no longer in `names` — the bundle was recorded again — starts
/// from the first name (D-1).
fn next_pick(names: &[&str], last: Option<&str>) -> String {
    match last.and_then(|picked| names.iter().position(|n| *n == picked)) {
        Some(i) => names[(i + 1) % names.len()].to_string(),
        None => names.first().copied().unwrap_or_default().to_string(),
    }
}

/// Creates `path` as a new private file and returns the handle: the turn lock is the
/// existence of this file, and a live record writes its body through the same handle. A link
/// is not followed and nothing that is there is replaced.
fn create_private_new(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    options.open(path)
}

/// Whether the lock file at `path` has sat there longer than the stale window. A lock whose
/// age cannot be read is never stale: nothing is removed that a live launch might hold.
fn turn_lock_is_stale(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    meta.modified()
        .ok()
        .and_then(|modified| std::time::SystemTime::now().duration_since(modified).ok())
        .map(|age| age.as_millis() as u64 >= TURN_LOCK_STALE_MS)
        .unwrap_or(false)
}

/// Takes the project's turn lock: the file is created only when absent (`create_new`, `0600`,
/// `O_NOFOLLOW`), never flock (decision 137B: flock is unix-only; D-2). While the lock file
/// exists, and on Windows while the create is denied, attempts wait [`TURN_LOCK_RETRY_MS`]
/// apart within one [`TURN_LOCK_WINDOW_MS`] window, which starts again whenever a different
/// lock file is found and ends at [`TURN_LOCK_STALE_MS`] at the latest; a lock file older than
/// [`TURN_LOCK_STALE_MS`] is removed once and the take retried once (REQ-7). Any other create
/// error, or a lock not taken when the window ends, refuses with `key_turn_busy` and the host
/// is not started (REQ-6, D-3). The refusal names the project folder, never a key name or a
/// value.
fn take_turn_lock(home: &Path, folder: &str) -> std::result::Result<(), Blocked> {
    take_turn_lock_with(home, folder, cfg!(windows), |path| {
        create_private_new(path).map(|_| ())
    })
}

/// [`take_turn_lock`] with the host and the create call given, so a test reaches the answers
/// of either host.
fn take_turn_lock_with(
    home: &Path,
    folder: &str,
    windows: bool,
    create: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::result::Result<(), Blocked> {
    take_turn_lock_timed(
        &turn_lock_path(home, folder),
        &format!("the turn lock of the project folder {folder}"),
        windows,
        std::time::Duration::from_millis(TURN_LOCK_WINDOW_MS),
        std::time::Duration::from_millis(TURN_LOCK_STALE_MS),
        create,
    )
}

/// Which lock file is at `path`: when it was made and when it was last changed. `None` when it
/// cannot be read, and then no two reads are told apart.
///
/// The creation time alone is not enough: NTFS file-name tunnelling hands the creation time of
/// a deleted file to a file of the same name created again within seconds, so a queue of
/// launches that each remove and create `.glm.turn.lock` would look like one file. The change
/// time of a new file is its own, so the pair tells the files apart.
fn turn_lock_identity(path: &Path) -> Option<(std::time::SystemTime, std::time::SystemTime)> {
    let meta = fs::symlink_metadata(path).ok()?;
    let modified = meta.modified().ok();
    let created = meta.created().ok();
    match (created, modified) {
        (Some(created), Some(modified)) => Some((created, modified)),
        (Some(only), None) | (None, Some(only)) => Some((only, only)),
        (None, None) => None,
    }
}

/// [`take_turn_lock_with`] with the lock path, the refusal's subject, the wait window and the
/// ceiling given, so a test reaches a window that restarts without waiting seconds and the
/// pick lock takes the same rules at its own path.
///
/// The window measures how long one lock file stays: when a create finds a different lock
/// file than the attempt before, the launches ahead are moving and the window starts again
/// (REQ-1). A lock file whose identity cannot be read keeps the window it has (REQ-2). Nothing
/// waits past `ceiling` since the first attempt (REQ-4). The refusal for a held lock says how
/// long it waited and how many lock files it saw (REQ-5), named with `subject`.
// @cc:careful the window must not restart on an unreadable identity: with no way to tell two
// files apart, a restart on every attempt would wait to the ceiling for a lock that is stuck.
fn take_turn_lock_timed(
    path: &Path,
    subject: &str,
    windows: bool,
    window: std::time::Duration,
    ceiling: std::time::Duration,
    mut create: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::result::Result<(), Blocked> {
    let busy = |why: &str| {
        Blocked::new(
            "key_turn_busy",
            format!("{subject} {why}"),
            "wait a moment and launch again",
        )
    };
    let cannot_be_taken = |e: &std::io::Error| match e.raw_os_error() {
        Some(number) => format!("cannot be taken (os error {number})"),
        None => "cannot be taken".to_string(),
    };
    let started = std::time::Instant::now();
    let mut deadline = started + window;
    let last_moment = started + ceiling;
    let mut stale_removed = false;
    let mut seen: Option<(std::time::SystemTime, std::time::SystemTime)> = None;
    let mut files_seen = 0u32;
    let mut held;
    loop {
        held = false;
        // The reason of the last create, said if the window has ended.
        let why = match create(path) {
            Ok(()) => return Ok(()),
            // Held by another launch, or left behind by one that died.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if !stale_removed && turn_lock_is_stale(path) {
                    let _ = fs::remove_file(path);
                    stale_removed = true;
                    continue;
                }
                if let Some(identity) = turn_lock_identity(path) {
                    if seen != Some(identity) {
                        // The first file starts the count; a different one later means the
                        // queue moved, so the window starts again.
                        if seen.is_some() {
                            deadline = std::time::Instant::now() + window;
                        }
                        seen = Some(identity);
                        files_seen += 1;
                    }
                }
                held = true;
                "is held by another launch".to_string()
            }
            // @cc:careful a denied create is waited for on Windows only: a lock that is being
            // removed can answer it there (the Windows runner gave `create_new` os error 5
            // under 16 contending launches), while elsewhere it is a real permission fault. It
            // never runs the stale removal: a denial does not show a lock left behind.
            Err(e) if windows && e.kind() == std::io::ErrorKind::PermissionDenied => {
                cannot_be_taken(&e)
            }
            // Any other create error, such as a folder that cannot be written: refused at once.
            // On unix a link or a folder in the lock's place answers `AlreadyExists` instead.
            Err(e) => return Err(busy(&cannot_be_taken(&e))),
        };
        let now = std::time::Instant::now();
        if now >= deadline || now >= last_moment {
            if held {
                return Err(busy(&format!(
                    "{why} (waited {} ms, lock files seen: {files_seen})",
                    started.elapsed().as_millis()
                )));
            }
            return Err(busy(&why));
        }
        std::thread::sleep(std::time::Duration::from_millis(TURN_LOCK_RETRY_MS));
    }
}

/// The next pick of the bundle `names` for the project folder `folder`, without recording
/// anything (REQ-13): the name after the last recorded pick, wrapping to the first, or the
/// first name when there is no usable turn record. A dry run, the compose display and
/// `key-which` read the pick through this.
pub fn peek_turn(
    home: &Path,
    folder: &str,
    names: &[&str],
) -> std::result::Result<String, Blocked> {
    // A one-name bundle has no turn state: the pick is the name itself, and neither the turn
    // record nor the lock is read or written (REQ-12, REQ-3).
    if let [only] = names {
        return Ok((*only).to_string());
    }
    check_named_folders(home, &vault_dir(home).join(folder))?;
    let last = read_turn(home, folder)?;
    Ok(next_pick(names, last.as_deref()))
}

/// The next pick of the bundle `names`, recorded: under the turn lock the turn record is read
/// again, the pick computed and the record written atomically ([`publish`]), so two concurrent
/// launches never hand consecutive launches the same name (REQ-5). The lock is removed after
/// the rename, whatever the rename did. A one-name list answers its name and touches no disk
/// (REQ-12).
// @cc:careful the turn record is read and the pick computed under the lock, never before it:
// picks computed outside the lock would name the same name once both launches got in, and
// REQ-5's "never the same name consecutively" would break.
pub fn advance_turn(
    home: &Path,
    folder: &str,
    names: &[&str],
) -> std::result::Result<String, Blocked> {
    advance_turn_with_remove(
        home,
        folder,
        names,
        cfg!(windows),
        std::time::Duration::from_millis(TURN_LOCK_WINDOW_MS),
        |path| fs::remove_file(path),
    )
}

/// Removes the launcher's own turn lock at `path`. On Windows a removal refused with
/// permission denied is tried again [`TURN_LOCK_RETRY_MS`] apart until `window` has passed
/// (REQ-6): the denial is a transient one there, and a lock left behind would hold every
/// waiting launch back until [`TURN_LOCK_STALE_MS`]. Any other failure, and a denial off
/// Windows, is tried once. A lock that cannot be removed is left and not reported: the pick
/// is already recorded (REQ-7) and the lock ages out.
// @cc:careful only a Windows permission denial is waited for: elsewhere it is a real
// permission fault that waiting does not clear.
fn remove_turn_lock_with(
    path: &Path,
    windows: bool,
    window: std::time::Duration,
    mut remove: impl FnMut(&Path) -> std::io::Result<()>,
) {
    let deadline = std::time::Instant::now() + window;
    loop {
        match remove(path) {
            Err(e)
                if windows
                    && e.kind() == std::io::ErrorKind::PermissionDenied
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(TURN_LOCK_RETRY_MS));
            }
            _ => return,
        }
    }
}

/// [`advance_turn`] with the host, the removal window and the removal call given, so a test
/// reaches a removal that is denied.
fn advance_turn_with_remove(
    home: &Path,
    folder: &str,
    names: &[&str],
    windows: bool,
    window: std::time::Duration,
    remove: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::result::Result<String, Blocked> {
    if let [only] = names {
        return Ok((*only).to_string());
    }
    let dir = vault_dir(home).join(folder);
    check_named_folders(home, &dir)?;
    ensure_dir(home, &dir).map_err(|e| {
        Blocked::new(
            "key_turn_unwritable",
            e,
            "check the permissions of the project's vault folder",
        )
    })?;
    take_turn_lock(home, folder)?;
    let picked = (|| -> std::result::Result<String, Blocked> {
        let last = read_turn(home, folder)?;
        let pick = next_pick(names, last.as_deref());
        let record = turn_path(home, folder);
        publish(&dir, &record, format!("{pick}\n").as_bytes(), false).map_err(|_| {
            Blocked::new(
                "key_turn_unwritable",
                format!("{} cannot be written", record.display()),
                "check the permissions of the project's vault folder",
            )
        })?;
        Ok(pick)
    })();
    // The lock is held only while the record is written: a failed write must not hold the
    // next launch back for the stale window.
    remove_turn_lock_with(&turn_lock_path(home, folder), windows, window, remove);
    picked
}

// The machine-wide live records and the pick (SPEC-20261226-glm-key-random-share). Every real
// launch of a named key records itself in `<HOME state>/glm-key-live/<key>/<unique>.live` and
// holds the record's exclusive flock while its host runs; a key's live count is the number of
// its records whose lock a shared probe finds held, read machine-wide so every project of this
// machine counts together. The pick keeps one machine-wide pick lock — the turn lock's own
// rules — over the whole critical section in which it sweeps the lockless leftovers, reads the
// counts, draws one of the fewest-count names at random and locks its own record in.

/// `<HOME state>/glm-key-live`, the machine-wide folder of the per-session live records (D-1).
fn live_dir(home: &Path) -> PathBuf {
    crate::home_workdir::root(home).join(LIVE_DIR)
}

/// One live record of `key`: `<live dir>/<key>/<unique>.live`, one file per session.
fn live_record_path(home: &Path, key: &str, name: &str) -> PathBuf {
    live_dir(home).join(key).join(format!("{name}.live"))
}

/// `<HOME state>/glm-key-pick.lock`, the machine-wide pick lock (REQ-7).
fn pick_lock_path(home: &Path) -> PathBuf {
    crate::home_workdir::root(home).join(PICK_LOCK_FILE)
}

/// One process-global counter, so two records one process makes never share a name even in
/// the same second (Q1 of the SPEC).
static LIVE_RECORD_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A per-session unique record name: the process id, the seconds the record is made at and a
/// random suffix drawn from the standard library's per-process hash keys (Q1, D-3). Unique
/// within one process: the suffix mixes a process-global counter into the hash.
fn new_record_name() -> String {
    use std::sync::atomic::Ordering;
    let seq = LIVE_RECORD_SEQ.fetch_add(1, Ordering::Relaxed);
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    h.write_u64(secs);
    h.write_u64(seq);
    format!("{}-{}-{:016x}", std::process::id(), secs, h.finish())
}

/// A live record this launch holds until the guard drops (REQ-3): the OS releases the lock
/// when the guard drops or the process ends however it ends, so the session stops counting
/// (REQ-5). The record file stays (R-5 of SPEC-20261127-launcher-session-names: lock files
/// stay, the lock decides).
#[derive(Debug)]
pub struct Claim {
    _file: fs::File,
}

/// The seed of the pick's draw (REQ-2, D-3): `MOAI_TEST_PICK_SEED` in a debug build (the
/// `MOAI_TEST_FAULT` seam), else one value of the standard library's per-process hash keys.
fn pick_seed() -> u64 {
    #[cfg(debug_assertions)]
    if let Ok(text) = std::env::var(PICK_SEED_VAR) {
        if let Ok(seed) = text.trim().parse::<u64>() {
            return seed;
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = PICK_SEED_VAR;
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// Takes the machine-wide pick lock (REQ-7): the turn lock's own rules — a new private file
/// (`0600`, a link is not followed), the retry window, the stale recovery — at
/// `glm-key-pick.lock`, one lock over the picks of every project of this HOME. The refusal
/// keeps the `key_turn_busy` shape (REQ-6).
fn take_pick_lock(home: &Path, folder: &str) -> std::result::Result<(), Blocked> {
    take_turn_lock_timed(
        &pick_lock_path(home),
        &format!("the pick lock of the project folder {folder}"),
        cfg!(windows),
        std::time::Duration::from_millis(TURN_LOCK_WINDOW_MS),
        std::time::Duration::from_millis(TURN_LOCK_STALE_MS),
        |path| create_private_new(path).map(|_| ()),
    )
}

/// Whether another session holds the exclusive lock of the live record at `path` (REQ-4): the
/// probe asks for a shared lock and lets go at once, so two probes never block each other
/// (the `live_lock_held` precedent of src/session.rs). A thing that is not a regular file — a
/// directory, a link, anything else — reads not-live and is left alone (REQ-9); so does a
/// record whose lock cannot be judged (REQ-6).
fn live_record_held(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let Ok(file) = open_nofollow(path) else {
        return false;
    };
    match file.try_lock_shared() {
        // Not held: the probe had the lock to itself and lets it go when the file drops.
        Ok(()) => false,
        Err(fs::TryLockError::WouldBlock) => true,
        Err(fs::TryLockError::Error(_)) => false,
    }
}

/// The live count of `key` (REQ-4): the records in the key's folder whose exclusive lock a
/// shared probe finds held, read from the shared HOME folder so every project on this machine
/// counts together. A key with no folder, an unreadable record or a record of a session
/// started before this change reads zero (REQ-6).
fn count_live(home: &Path, key: &str) -> u64 {
    let Ok(entries) = fs::read_dir(live_dir(home).join(key)) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| e.path().extension() == Some(std::ffi::OsStr::new("live")))
        .filter(|e| live_record_held(&e.path()))
        .count() as u64
}

/// Removes, inside the pick critical section, the leftover records of the bundle's keys whose
/// exclusive lock the sweep takes (D-2, REQ-9): a record whose lock is held belongs to a live
/// session and stays; a record that is not a regular file is neither counted nor removed; a
/// record that cannot be judged is left untouched.
fn sweep_live(home: &Path, keys: &[&str]) {
    for key in keys {
        let Ok(entries) = fs::read_dir(live_dir(home).join(key)) else {
            continue;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension() != Some(std::ffi::OsStr::new("live")) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let Ok(file) = open_nofollow(&path) else {
                continue;
            };
            if file.try_lock().is_ok() {
                // The lock is the sweep's: no session holds the record any more.
                let _ = fs::remove_file(&path);
            }
        }
    }
}

/// Makes a live-record folder, the way [`ensure_dir`] makes a vault folder — private
/// (`0700`, links never followed), checked after the create — but judged by the state
/// folder's rule: the owner of HOME and no write bit for group or other users, which may
/// read it.
// @cc:careful the check is the state-folder rule, not the vault's strict `0700`: the
// committed CLI tests plant record folders with plain `create_dir_all` (umask mode), and a
// launch must count a session whose folder another tool made at the default mode.
fn ensure_live_dir(home: &Path, dir: &Path) -> std::result::Result<(), Blocked> {
    let refuse = |code: &'static str, why: String| {
        Blocked::new(code, why, "check the permissions of your home state folder")
    };
    match fs::symlink_metadata(dir) {
        Err(e) if nothing_there(&e) => {}
        Err(_) => {
            return Err(refuse(
                "key_file_unsafe",
                format!("{} cannot be checked", dir.display()),
            ))
        }
        Ok(m) if !m.is_dir() => {
            return Err(refuse(
                "key_file_unsafe",
                format!("{} is not a real folder", dir.display()),
            ))
        }
        Ok(m) => return state_folder_unsafe(&m, home, dir).map_or(Ok(()), Err),
    }
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir).map_err(|_| {
        refuse(
            "key_live_unwritable",
            format!("{} cannot be created", dir.display()),
        )
    })?;
    // Read the folder back: the mode the create leaves is the one that counts.
    let m = fs::symlink_metadata(dir).map_err(|_| {
        refuse(
            "key_file_unsafe",
            format!("{} cannot be checked", dir.display()),
        )
    })?;
    state_folder_unsafe(&m, home, dir).map_or(Ok(()), Err)
}

/// Creates this launch's own live record of `name` and holds its exclusive lock in the
/// [`Claim`] (REQ-3): a new private file (`0600`, a link is not followed) at
/// `glm-key-live/<name>/<per-session unique>.live`, its body naming the key, the project
/// folder, the process id and the start time and never a value (REQ-19). The record is made
/// under the pick lock's critical section, so no launch reads the counts through the gap
/// between the record's creation and its lock (REQ-7, REQ-8).
pub fn record_live(home: &Path, folder: &str, name: &str) -> std::result::Result<Claim, Blocked> {
    crate::home_write::check(home).map_err(|refused| {
        Blocked::new(
            "key_file_unsafe",
            refused.to_string(),
            "follow the refusal's own next step",
        )
    })?;
    check_state_folder(home, true)?;
    let dir = live_dir(home).join(name);
    ensure_live_dir(home, &dir)?;
    let path = live_record_path(home, name, &new_record_name());
    let file = create_private_new(&path).map_err(|_| {
        Blocked::new(
            "key_live_unwritable",
            format!("{} cannot be created", path.display()),
            "check the permissions of your home state folder",
        )
    })?;
    // The body is information only (the lock decides): a failed write leaves the record held.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut record = &file;
    let _ = record.write_all(
        format!(
            "key={name}\nproject={folder}\npid={}\ntime={secs}\n",
            std::process::id()
        )
        .as_bytes(),
    );
    match file.try_lock() {
        Ok(()) => Ok(Claim { _file: file }),
        // The name is this process's own, so no other holder is expected; a lock that cannot
        // be judged refuses the launch rather than counting it as recorded.
        Err(_) => Err(Blocked::new(
            "key_live_unwritable",
            format!("{} cannot be locked", path.display()),
            "check the permissions of your home state folder",
        )),
    }
}

/// Picks one name of the bundle for a launch and holds its live record (REQ-7, REQ-8): under
/// the machine-wide pick lock the bundle's records are swept (D-2), the live counts are read
/// (REQ-4) and one of the fewest-count names is drawn at random (REQ-1, REQ-2); the drawn
/// name's own record is created and locked, and only then is the pick lock removed — on every
/// exit path, so a failed inner step never leaves the lock behind. A one-name list answers
/// its name without the pick lock (nothing to share out) and records like any launch (REQ-3).
pub fn pick_live(
    home: &Path,
    folder: &str,
    names: &[&str],
) -> std::result::Result<(String, Claim), Blocked> {
    if let [only] = names {
        let claim = record_live(home, folder, only)?;
        return Ok(((*only).to_string(), claim));
    }
    crate::home_write::check(home).map_err(|refused| {
        Blocked::new(
            "key_file_unsafe",
            refused.to_string(),
            "follow the refusal's own next step",
        )
    })?;
    check_state_folder(home, true)?;
    ensure_live_dir(home, &live_dir(home))?;
    let lock = pick_lock_path(home);
    take_pick_lock(home, folder)?;
    let picked = (|| -> std::result::Result<(String, Claim), Blocked> {
        sweep_live(home, names);
        let mut fewest: Vec<&str> = Vec::new();
        let mut best = u64::MAX;
        for name in names {
            let live = count_live(home, name);
            match live.cmp(&best) {
                std::cmp::Ordering::Less => {
                    best = live;
                    fewest.clear();
                    fewest.push(name);
                }
                std::cmp::Ordering::Equal => fewest.push(name),
                std::cmp::Ordering::Greater => {}
            }
        }
        let pick = draw(&fewest, pick_seed());
        let claim = record_live(home, folder, pick)?;
        Ok((pick.to_string(), claim))
    })();
    // The lock is held only while the pick and its record are made: a failed step must not
    // hold the next launch back for the stale window (`advance_turn_with_remove`'s discipline).
    remove_turn_lock_with(
        &lock,
        cfg!(windows),
        std::time::Duration::from_millis(TURN_LOCK_WINDOW_MS),
        |path| fs::remove_file(path),
    );
    picked
}

/// One of `fewest` at random, every name the same chance (REQ-2): the seed decides the index,
/// so one seed repeats its answer and a test drives the draw (D-3). `fewest` is never empty:
/// it holds at least one name of a bundle of two or more.
fn draw<'a>(fewest: &[&'a str], seed: u64) -> &'a str {
    fewest[(seed % fewest.len() as u64) as usize]
}

/// The candidates of the bundle with their live counts and the picking scheme (REQ-16):
/// read-only — creates nothing, removes nothing and touches no turn state (REQ-17). The
/// counts are the machine-wide ones (REQ-4), so the answer is the same from every project of
/// this machine. `_folder` rides along with [`pick_live`]'s signature; the counts and the
/// sentence are machine-wide, so neither names the project folder.
pub fn peek_live(
    home: &Path,
    _folder: &str,
    names: &[&str],
) -> std::result::Result<Value, Blocked> {
    // A state root that is a link is refused, so nothing behind it is read or reported.
    check_state_folder(home, false)?;
    let candidates: Vec<Value> = names
        .iter()
        .map(|name| {
            json!({
                "name": name,
                "live": count_live(home, name),
            })
        })
        .collect();
    Ok(json!({
        "candidates": candidates,
        "scheme": PICK_SCHEME,
    }))
}

/// The project folders whose binding record's name list holds `name`, and the folders whose
/// record cannot be read, both sorted. A folder that holds a record and is a link or open to
/// other users is refused.
fn bound_projects(
    home: &Path,
    name: &str,
) -> std::result::Result<(Vec<String>, Vec<String>), Blocked> {
    let (mut bound, mut unread) = (Vec::new(), Vec::new());
    let vault = vault_dir(home);
    if !check_dir(home, &vault)? {
        return Ok((bound, unread));
    }
    let unlisted = || {
        Blocked::new(
            "key_file_unsafe",
            format!("{} cannot be listed", vault.display()),
            "check the permissions of the vault folder",
        )
    };
    for item in fs::read_dir(&vault).map_err(|_| unlisted())? {
        let folder = item.map_err(|_| unlisted())?.file_name();
        let folder = folder.to_string_lossy().into_owned();
        // `_shared` and the named keys hold no binding; `.master.key` is no folder.
        if folder.starts_with('_') || folder.starts_with('.') {
            continue;
        }
        match fs::symlink_metadata(binding_path(home, &folder)) {
            Err(e) if nothing_there(&e) => continue,
            _ => {}
        }
        check_dir(home, &vault.join(&folder))?;
        // Inclusion: the name counts for every record whose list holds it (REQ-15), so a
        // bundle shows under each name it binds.
        match binding_names(home, &folder) {
            Ok(Some(found)) if found.iter().any(|n| n == name) => bound.push(folder),
            Ok(_) => {}
            Err(_) => unread.push(folder),
        }
    }
    bound.sort();
    unread.sort();
    Ok((bound, unread))
}

/// `key-remove`: removes the scope's entry file only, after the caller's confirmation
/// (`--yes`). The machine key and every other file stay (a legacy key file too).
pub fn remove(home: &Path, scope: &Scope, provider: &str, confirmed: bool) -> Result<Value> {
    check_provider(provider)?;
    // The same folder rule as read and set (pre-audit B1, Issue #2393): a vault or scope folder
    // that is a symlink or not private is refused, so a removal never follows a folder link
    // out of the vault. The entry itself is removed as a name (a symlink entry loses only the
    // link).
    let to_text = |b: Blocked| format!("{}: {}", b.code, b.reason);
    check_state_folder(home, matches!(scope, Scope::Named(_))).map_err(refusal)?;
    let dirs_present = check_dir(home, &vault_dir(home)).map_err(to_text)?
        && check_dir(home, &scope_dir(home, scope)).map_err(to_text)?;
    let entry = entry_path(home, scope, provider);
    let exists = dirs_present && fs::symlink_metadata(&entry).is_ok();
    // The projects bound to a named key are read before anything is removed; their records stay.
    let bound = match scope.key_name() {
        Some(name) => Some(bound_projects(home, name).map_err(refusal)?),
        None => None,
    };
    let report = |mut answer: Value| {
        if let Some((projects, unread)) = &bound {
            answer["bound_projects"] = json!(projects);
            if !unread.is_empty() {
                answer["unread_records"] = json!(unread);
            }
        }
        with_name(answer, scope)
    };
    if !confirmed {
        return Ok(report(json!({
            "provider": provider,
            "scope": scope.name(),
            "folder": scope.folder(),
            "path": entry.to_string_lossy(),
            "exists": exists,
            "removed": false,
            "next": format!("rerun with --yes to remove the {provider} entry"),
        })));
    }
    let removed = if exists {
        fs::remove_file(&entry).map_err(|_| format!("cannot remove {}", entry.display()))?;
        true
    } else {
        false
    };
    Ok(report(json!({
        "provider": provider,
        "scope": scope.name(),
        "folder": scope.folder(),
        "path": entry.to_string_lossy(),
        "exists": exists,
        "removed": removed,
    })))
}

// ---- stage 3: moving a legacy key file into the vault (design §4) ----

/// The legacy GLM key files under HOME, in the launcher's order (#2359). Read only; the
/// import never changes, renames or removes them (Q7: after the Go tool is gone, #2383). The
/// earlier HOME state folder holds none: it is never opened (SPEC-20261123-home-state-retire
/// REQ-18).
pub const LEGACY_GLM_FILES: [&str; 1] = [".moai/.env.glm"];
/// Names a legacy key file may use for the token.
pub const LEGACY_KEY_NAMES: [&str; 2] = ["ANTHROPIC_AUTH_TOKEN", "GLM_API_KEY"];

/// The token in a legacy key file's text: the first `NAME=value` line for an accepted name,
/// with an `export ` prefix and surrounding quotes removed. Shared by the launcher (#2359) and
/// the import, so both read a file the same way.
pub fn legacy_token_in(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let line = line.strip_prefix("export ").unwrap_or(line);
        let (key, value) = line.split_once('=')?;
        if !LEGACY_KEY_NAMES.contains(&key.trim()) {
            return None;
        }
        usable_value(value.trim().trim_matches(|c| c == '"' || c == '\''))
    })
}

/// One legacy source as the import sees it: its facts and, when readable, its token. The
/// token never leaves this module's import functions.
struct LegacySource {
    path: PathBuf,
    facts: Value,
    /// Metadata that changes when the file is replaced or rewritten; part of the digest.
    identity: Value,
    token: Option<String>,
}

fn legacy_source(home: &Path, rel: &str) -> LegacySource {
    let path = home.join(rel);
    let mut facts = json!({"path": path.to_string_lossy(), "exists": false});
    let mut identity = Value::Null;
    let mut token = None;
    if fs::symlink_metadata(&path).is_ok() {
        facts["exists"] = json!(true);
        if let Ok(file) = open_nofollow(&path) {
            if let Ok(meta) = file.metadata() {
                let regular = meta.is_file();
                let size_ok = meta.len() <= VALUE_FILE_MAX;
                facts["regular_file"] = json!(regular);
                facts["size_ok"] = json!(size_ok);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    facts["private"] = json!(meta.mode() & 0o077 == 0);
                    identity = json!([
                        meta.dev(),
                        meta.ino(),
                        meta.len(),
                        meta.mtime(),
                        meta.mtime_nsec()
                    ]);
                }
                #[cfg(not(unix))]
                {
                    identity = json!([meta.len(), format!("{:?}", meta.modified().ok())]);
                }
                if regular && size_ok {
                    let mut text = String::new();
                    if file.take(VALUE_FILE_MAX).read_to_string(&mut text).is_ok() {
                        token = legacy_token_in(&text);
                    }
                }
            }
        } else {
            // A symlink (not followed) or an unopenable path.
            facts["regular_file"] = json!(false);
        }
        facts["has_key"] = json!(token.is_some());
    }
    LegacySource {
        path,
        facts,
        identity,
        token,
    }
}

/// The import plan and the source it would read (internal: carries the token).
fn import_plan_inner(
    home: &Path,
    scope: &Scope,
    provider: &str,
) -> Result<(Value, Option<LegacySource>)> {
    check_provider(provider)?;
    if provider != "glm" {
        return Err("only the glm key has legacy files to import".into());
    }
    // Before any legacy file: one of them sits in the state folder.
    check_state_folder(home, false).map_err(refusal)?;
    let sources: Vec<LegacySource> = LEGACY_GLM_FILES
        .iter()
        .map(|rel| legacy_source(home, rel))
        .collect();
    let dest = entry_path(home, scope, provider);
    let entry = match read_entry(home, scope, provider) {
        Ok(Some(_)) => "present",
        Ok(None) => "absent",
        Err(b) if b.code == "key_absent" => "empty",
        Err(_) => "unsafe",
    };
    let chosen = sources.iter().position(|s| s.token.is_some());
    let (action, reason) = match (entry, chosen) {
        ("present", _) => (
            "already_in_vault",
            "the vault already holds a glm key; nothing is imported",
        ),
        ("unsafe" | "empty", _) => (
            "blocked",
            "key_file_unsafe: the vault entry exists but is unusable; fix or remove it first",
        ),
        (_, None) => ("nothing_to_import", "no legacy file holds a usable key"),
        _ => (
            "import",
            "copy the key from the chosen legacy file into the vault",
        ),
    };
    let chosen_path = chosen.map(|i| sources[i].path.to_string_lossy().into_owned());
    let digest_input = json!({
        "schema_version": 1,
        "provider": provider,
        "folder": scope.folder(),
        "action": action,
        "source": chosen_path,
        "source_identity": chosen.map(|i| sources[i].identity.clone()),
        "destination": dest.to_string_lossy(),
        "destination_entry": entry,
    });
    let digest = crate::digest(digest_input.to_string().as_bytes());
    let plan = json!({
        "provider": provider,
        "scope": scope.name(),
        "folder": scope.folder(),
        "action": action,
        "reason": reason,
        "sources": sources.iter().map(|s| s.facts.clone()).collect::<Vec<_>>(),
        "source": chosen_path,
        "destination": {"path": dest.to_string_lossy(), "entry": entry},
        "original_kept": true,
        "plan_digest": digest,
        "value_shown": false,
        "writes": false,
    });
    let source = chosen.map(|i| sources.into_iter().nth(i).unwrap());
    Ok((plan, source))
}

/// `key-import-plan`: what would be copied from where to where. Reads the legacy files to
/// know whether they hold a key, writes nothing, and never shows the value.
pub fn import_plan(home: &Path, scope: &Scope, provider: &str) -> Result<Value> {
    Ok(import_plan_inner(home, scope, provider)?.0)
}

/// `key-import-apply`: re-plans, refuses unless the digest matches (the files did not change
/// since the preview) and a permission reference is given, copies the key into the vault,
/// reads it back and compares, then records a receipt with paths, time, folder and the
/// comparison result only. The legacy file is left exactly as it was.
pub fn import_apply(
    home: &Path,
    scope: &Scope,
    provider: &str,
    plan_digest: &str,
    permission: &str,
) -> Result<Value> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    let (plan, source) = import_plan_inner(home, scope, provider)?;
    if plan["plan_digest"] != json!(plan_digest) {
        return Err(
            "plan digest mismatch: the files changed since the preview; run key-import-plan again"
                .into(),
        );
    }
    if plan["action"] != json!("import") {
        return Err(format!(
            "nothing to apply: {}",
            plan["reason"].as_str().unwrap_or("")
        ));
    }
    let source = source.ok_or("the chosen source vanished")?;
    let token = source
        .token
        .as_deref()
        .ok_or("the chosen source holds no key")?;
    set(home, scope, provider, token)?;
    let matched = matches!(read_entry(home, scope, provider), Ok(Some(v)) if v == token);
    let unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let receipt = json!({
        "schema_version": 1,
        "operation": "key.import_apply",
        "provider": provider,
        "folder": plan["folder"],
        "source": source.path.to_string_lossy(),
        "destination": plan["destination"]["path"],
        "matched": matched,
        "original_kept": true,
        "permission_reference": permission,
        "unix_ms": unix_ms,
    });
    let receipt_path = write_home_receipt(
        home,
        &format!("key-import-{unix_ms}-{}", std::process::id()),
        &receipt,
    )?;
    if !matched {
        return Err(format!(
            "the vault read-back did not match; receipt {}",
            receipt_path.display()
        ));
    }
    Ok(json!({
        "provider": provider,
        "folder": plan["folder"],
        "source": source.path.to_string_lossy(),
        "destination": plan["destination"]["path"],
        "matched": true,
        "original_kept": true,
        "receipt": receipt_path.to_string_lossy(),
        "value_shown": false,
    }))
}

/// Writes one receipt file under `~/.moai/receipts/` (folder `0700`, file `0600`, never
/// replaced). It holds no value.
pub(crate) fn write_home_receipt(home: &Path, name: &str, receipt: &Value) -> Result<PathBuf> {
    let dir = state_dir(home).join("receipts");
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&dir)
        .map_err(|_| format!("cannot create {}", dir.display()))?;
    let path = dir.join(format!("{name}.json"));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut f = options
        .open(&path)
        .map_err(|_| format!("cannot write {}", path.display()))?;
    f.write_all(receipt.to_string().as_bytes())
        .and_then(|_| f.write_all(b"\n"))
        .map_err(|_| format!("cannot write {}", path.display()))?;
    Ok(path)
}

/// A receipt [`write_home_receipt`] wrote: `Ok(None)` when absent, `Err` when it breaks the
/// private-file rules or is not JSON.
pub(crate) fn read_home_receipt(home: &Path, name: &str) -> Result<Option<Value>> {
    let path = state_dir(home)
        .join("receipts")
        .join(format!("{name}.json"));
    let to_text = |b: Blocked| format!("{}: {}", b.code, b.reason);
    let Some(bytes) =
        read_private(home, &path, VALUE_FILE_MAX, "move the receipt away").map_err(to_text)?
    else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| format!("{} is not a receipt", path.display()))
}

// ---- #2871 I2 S3: the keys layer of `moai update` ----

/// The digest of an entry's sealed bytes (never of the value: the nonce is random), or `None`
/// when it is absent. The state folder is not a link, and the vault and scope folders and the
/// file pass the safety rules first.
pub(crate) fn entry_digest(home: &Path, scope: &Scope, provider: &str) -> Result<Option<String>> {
    check_provider(provider)?;
    let to_text = |b: Blocked| format!("{}: {}", b.code, b.reason);
    check_state_folder(home, false).map_err(to_text)?;
    if !check_dir(home, &vault_dir(home)).map_err(to_text)?
        || !check_dir(home, &scope_dir(home, scope)).map_err(to_text)?
    {
        return Ok(None);
    }
    let path = entry_path(home, scope, provider);
    Ok(
        read_private(home, &path, ENTRY_FILE_MAX, "move the entry away")
            .map_err(to_text)?
            .map(|b| crate::digest(&b)),
    )
}

/// Removes the entry only while its sealed bytes have `digest`; says whether it removed it.
pub(crate) fn remove_if_digest(
    home: &Path,
    scope: &Scope,
    provider: &str,
    digest: &str,
) -> Result<bool> {
    if digest.is_empty() || entry_digest(home, scope, provider)?.as_deref() != Some(digest) {
        return Ok(false);
    }
    let entry = entry_path(home, scope, provider);
    fs::remove_file(&entry).map_err(|_| format!("cannot remove {}", entry.display()))?;
    Ok(true)
}

/// The metadata that changes when a file is replaced or rewritten.
fn identity_of(meta: &fs::Metadata) -> Value {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        json!([
            meta.dev(),
            meta.ino(),
            meta.len(),
            meta.mode(),
            meta.mtime(),
            meta.mtime_nsec()
        ])
    }
    #[cfg(not(unix))]
    {
        json!([meta.len(), format!("{:?}", meta.modified().ok())])
    }
}

/// Why a legacy source is kept unread under the keys layer's rules, if it is.
fn layer_unsafe(home: &Path, meta: &fs::Metadata) -> Option<&'static str> {
    let kind = meta.file_type();
    if kind.is_symlink() {
        return Some("a symlink is not followed");
    }
    if kind.is_dir() {
        return Some("a directory, not a key file");
    }
    if !kind.is_file() {
        return Some("not a regular file (a FIFO, socket or device)");
    }
    if meta.len() > VALUE_FILE_MAX {
        return Some("larger than 64 KiB");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let Ok(home_meta) = fs::metadata(home) else {
            return Some("HOME is unreadable, so the owner cannot be checked");
        };
        match owner_mode_problem(meta.uid(), meta.mode(), home_meta.uid()) {
            Some(OwnerModeProblem::Owner) => return Some("not owned by the owner of HOME"),
            Some(OwnerModeProblem::Mode) => {
                return Some("mode looser than 0600 (readable or writable by others)")
            }
            None => {}
        }
    }
    #[cfg(not(unix))]
    let _ = home;
    None
}

/// One legacy source for the `update` keys layer: `Err(reason)` when it is kept unread (checked
/// on the path without following it, then again on the opened handle), else the token it holds
/// (if any) and its metadata. The token never leaves the crate's keys layer.
pub(crate) fn layer_source(
    home: &Path,
    path: &Path,
) -> std::result::Result<(Option<String>, Value), &'static str> {
    let meta = fs::symlink_metadata(path).map_err(|_| "unreadable")?;
    if let Some(why) = layer_unsafe(home, &meta) {
        return Err(why);
    }
    let file = open_nofollow(path).map_err(|_| "unreadable")?;
    let opened = file.metadata().map_err(|_| "unreadable")?;
    if layer_unsafe(home, &opened).is_some() || identity_of(&opened) != identity_of(&meta) {
        return Err("changed while it was checked");
    }
    let mut bytes = Vec::new();
    file.take(VALUE_FILE_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "unreadable")?;
    if bytes.len() as u64 > VALUE_FILE_MAX {
        return Err("larger than 64 KiB");
    }
    let token = String::from_utf8(bytes)
        .ok()
        .and_then(|t| legacy_token_in(&t));
    Ok((token, identity_of(&opened)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_names_are_file_safe() {
        for ok in ["glm", "z-ai", "a1", &"a".repeat(32)] {
            assert!(check_provider(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "Glm",
            "1glm",
            "-glm",
            "glm.key",
            "../x",
            "a/b",
            "glm ",
            &"a".repeat(33),
        ] {
            assert!(check_provider(bad).is_err(), "{bad:?}");
        }
    }

    /// Decision 2 of 6778671862: `<name>-<8 hex>`. User text becomes a path component, so
    /// every unsafe shape is pinned by a literal.
    #[test]
    fn folder_names_are_safe_path_components() {
        let hex = "0123abcdef99";
        for (id, dir, want) in [
            (Some("moai-adk"), "x", "moai-adk-0123abcd"),
            (None, "MoAI ADK", "moai-adk-0123abcd"),
            (Some("  "), "repo", "repo-0123abcd"),
            (Some("../../etc"), "x", "etc-0123abcd"),
            (Some("a/b"), "x", "a-b-0123abcd"),
            (Some(".hidden"), "x", "hidden-0123abcd"),
            (Some(".."), "x", "project-0123abcd"),
            (Some("_shared"), "x", "shared-0123abcd"),
            (None, "", "project-0123abcd"),
            (Some("한글"), "x", "project-0123abcd"),
            (Some("A--B__C"), "x", "a-b-c-0123abcd"),
        ] {
            assert_eq!(folder_name(id, dir, hex), want, "{id:?} {dir:?}");
        }
        let long = "a".repeat(60);
        let got = folder_name(Some(&long), "x", hex);
        assert_eq!(got, format!("{}-0123abcd", "a".repeat(40)));
        // A name cut inside a run of '-' never ends with '-' before the hex.
        let edge = format!("{}-b", "a".repeat(39));
        assert_eq!(
            folder_name(Some(&edge), "x", hex),
            format!("{}-0123abcd", "a".repeat(39))
        );
        for (id, dir) in [(Some("x/../y"), ""), (None, "."), (None, "/")] {
            let f = folder_name(id, dir, hex);
            assert!(
                !f.contains('/') && !f.starts_with('.') && f != SHARED_DIR,
                "{f}"
            );
        }
    }

    /// SPEC-20261124-identity-home-arg AC-13 (REQ-11, REQ-12): `read_here` resolves the project
    /// scope with the HOME it is given, so a given HOME whose state root is a symlink is refused
    /// before an entry is read, whatever the environment HOME is.
    #[cfg(unix)]
    #[test]
    fn home_arg_rest_read_here_refuses_a_linked_home_state_root() {
        let dir = tempfile::tempdir().unwrap();
        let linked = crate::identity::linked_home_test::symlinked_home(dir.path());
        let refused = read_here(&linked, "glm").expect_err("a linked home state root");
        assert_eq!(refused.code, "key_absent");
        assert!(
            refused
                .reason
                .contains("home state root is a symlink; refused"),
            "{refused:?}"
        );
    }

    /// AC-13 (REQ-11, REQ-12): `scope_for` takes the HOME. A given HOME whose state root is a
    /// symlink is refused for the project scope; a sound HOME and no HOME both answer the scope,
    /// and the shared scope reads no HOME at all.
    #[cfg(unix)]
    #[test]
    fn home_arg_rest_scope_for_follows_the_home_it_is_given() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        fs::create_dir(&work).unwrap();
        crate::layout::home_arg_tests::init_repo(&work);
        let linked = crate::identity::linked_home_test::symlinked_home(dir.path());
        let refused = scope_for(&work, false, Some(&linked)).expect_err("a linked home state root");
        assert_eq!(refused, "home state root is a symlink; refused");
        assert_eq!(scope_for(&work, true, Some(&linked)), Ok(Scope::Shared));
        let sound = dir.path().join("sound");
        fs::create_dir(&sound).unwrap();
        let with_home = scope_for(&work, false, Some(&sound)).unwrap();
        assert!(matches!(with_home, Scope::Project(_)), "{with_home:?}");
        assert_eq!(scope_for(&work, false, None), Ok(with_home));
    }

    /// SPEC-20261124-glm-key-scope AC-1 (REQ-1): the project scope of a git work tree comes
    /// from the HOME that is passed; the folder is `<primary folder>-<8 hex of clone_id>`, the
    /// name `folder_name` makes from the same identity fields.
    #[cfg(unix)]
    #[test]
    fn project_scope_in_names_the_project_of_a_work_tree_from_the_given_home() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("Key Project");
        fs::create_dir(&work).unwrap();
        crate::layout::home_arg_tests::init_repo(&work);
        let home = tempfile::tempdir().unwrap();
        let scope = project_scope_in(&work, Some(home.path()))
            .unwrap()
            .expect("a work tree has a project scope");
        let id = crate::identity::identity_in(&work, Some(home.path())).unwrap();
        let clone = id["clone_id"].as_str().unwrap();
        let hex = clone.strip_prefix("sha256:").unwrap_or(clone);
        assert_eq!(
            scope,
            Scope::Project(folder_name(id["project_id"].as_str(), "Key Project", hex))
        );
        assert!(scope.folder().starts_with("key-project-"), "{scope:?}");
    }

    /// SPEC-20261124-glm-key-scope AC-1 (REQ-1): a folder that is no git work tree has no
    /// project scope, whatever HOME is given.
    #[test]
    fn project_scope_in_is_none_outside_a_work_tree() {
        let dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            project_scope_in(dir.path(), Some(home.path())).unwrap(),
            None
        );
        assert_eq!(project_scope_in(dir.path(), None).unwrap(), None);
    }

    #[test]
    fn a_value_is_trimmed_and_control_characters_refuse_it() {
        assert_eq!(usable_value("  k-1  \n").as_deref(), Some("k-1"));
        for bad in ["", "   ", "\n", "a\u{0}b", "a\tb", "a\u{1b}b"] {
            assert_eq!(usable_value(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn stdin_values_are_bounded() {
        // 65,535 bytes is the largest value; 65,536 is refused. Literal bounds.
        assert!(read_value(&vec![b'k'; 65_535][..]).is_ok());
        let mut with_newline = vec![b'k'; 65_535];
        with_newline.push(b'\n');
        assert!(read_value(&with_newline[..]).is_ok());
        assert!(read_value(&vec![b'k'; 65_536][..]).is_err());
        assert!(read_value(&vec![b'k'; 65_537][..]).is_err());
        assert!(read_value(&b"\xff\xfe"[..]).is_err());
        assert!(read_value(&b"   \n"[..]).is_err());
        assert_eq!(ENTRY_FILE_MAX, 65_583);
    }

    /// The owner rule without a second user (pre-audit N1).
    #[test]
    fn owner_and_mode_rule() {
        assert_eq!(owner_mode_problem(501, 0o600, 501), None);
        assert_eq!(owner_mode_problem(501, 0o400, 501), None);
        assert_eq!(
            owner_mode_problem(0, 0o600, 501),
            Some(OwnerModeProblem::Owner)
        );
        assert_eq!(
            owner_mode_problem(502, 0o600, 501),
            Some(OwnerModeProblem::Owner)
        );
        for bits in [0o640, 0o604, 0o610, 0o601] {
            assert_eq!(
                owner_mode_problem(501, bits, 501),
                Some(OwnerModeProblem::Mode),
                "{bits:o}"
            );
        }
    }

    /// A HOME that cannot be read makes every file unsafe instead of skipping the checks.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_home_blocks() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("f");
        fs::write(&file, "x").unwrap();
        let meta = fs::metadata(&file).unwrap();
        let b = unix_unsafe(&meta, &dir.path().join("missing-home"), &file, false).unwrap();
        assert_eq!(b.code, "key_file_unsafe");
    }

    fn sealed_entry(home: &Path, scope: &Scope, value: &str) -> PathBuf {
        set(home, scope, "glm", value).unwrap();
        entry_path(home, scope, "glm")
    }

    /// SPEC-20261201-key-vault-leaks REQ-4: the digest `keys-revert` compares before it
    /// removes an entry refuses a symlinked home state root and changes nothing behind it.
    #[cfg(unix)]
    #[test]
    fn entry_digest_refuses_a_linked_home_state_root() {
        fn tree(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
            let mut found = Vec::new();
            for item in fs::read_dir(dir).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    found.extend(tree(&path));
                    found.push((path, None));
                } else {
                    let bytes = fs::read(&path).unwrap();
                    found.push((path, Some(bytes)));
                }
            }
            found.sort();
            found
        }
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path();
        sealed_entry(home, &Scope::Shared, "moai-test-key-linked");
        let state = state_dir(home);
        let moved = home.join("state-fixture");
        fs::rename(&state, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &state).unwrap();
        let before = tree(&moved);

        let refused = entry_digest(home, &Scope::Shared, "glm").expect_err("a linked state root");
        assert!(refused.contains("key_file_unsafe"), "{refused}");
        assert_eq!(tree(&moved), before);
    }

    /// The format: header, fresh nonce per write, AAD bound to folder and provider, tag
    /// checked, and no value in any refusal.
    #[test]
    fn entries_are_sealed_and_bound_to_their_place() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path();
        let value = format!("moai-test-key-{}", std::process::id());
        let p = Scope::Project("demo-0123abcd".into());
        let path = sealed_entry(home, &p, &value);
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"MOAIKV1\n"));
        assert_eq!(bytes.len(), 8 + 24 + value.len() + 16);
        assert!(!bytes.windows(value.len()).any(|w| w == value.as_bytes()));
        assert_eq!(
            read_entry(home, &p, "glm").unwrap().as_deref(),
            Some(value.as_str())
        );
        // A second write of the same value uses a new nonce.
        set(home, &p, "glm", &value).unwrap();
        assert_ne!(fs::read(&path).unwrap(), bytes);
        let check = |b: Blocked| {
            assert_eq!(b.code, "key_file_unsafe");
            assert!(!b.reason.contains(&value) && !b.next.contains(&value));
        };
        // One flipped byte in the nonce, the ciphertext or the tag: refused.
        for at in [8, 8 + 24, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            fs::write(&path, &bad).unwrap();
            let b = read_entry(home, &p, "glm").unwrap_err();
            assert!(
                b.reason.contains("cannot be decrypted"),
                "{at}: {}",
                b.reason
            );
            check(b);
        }
        // No header (a plain-text file from before the format): refused, not used.
        fs::write(&path, format!("{value}\n")).unwrap();
        let b = read_entry(home, &p, "glm").unwrap_err();
        assert!(b.reason.contains("no MOAIKV1 header"), "{}", b.reason);
        assert!(
            b.reason.contains("is not a moai vault entry") && !b.reason.contains("moai-cli"),
            "{}",
            b.reason
        );
        check(b);
        // Copied to the shared folder or to another provider name: does not decrypt.
        fs::write(&path, &bytes).unwrap();
        // A private shared folder, so only the associated data can refuse the copy.
        ensure_dir(home, &scope_dir(home, &Scope::Shared)).unwrap();
        fs::copy(&path, entry_path(home, &Scope::Shared, "glm")).unwrap();
        let b = read_entry(home, &Scope::Shared, "glm").unwrap_err();
        assert!(b.reason.contains("cannot be decrypted"), "{}", b.reason);
        check(b);
        fs::copy(&path, entry_path(home, &p, "zai")).unwrap();
        let b = read_entry(home, &p, "zai").unwrap_err();
        assert!(b.reason.contains("cannot be decrypted"), "{}", b.reason);
        check(b);
        // Another machine key: does not decrypt.
        fs::write(master_path(home), [7u8; 32]).unwrap();
        let b = read_entry(home, &p, "glm").unwrap_err();
        assert!(b.reason.contains("cannot be decrypted"), "{}", b.reason);
        check(b);
    }

    /// The machine key: made once, 32 bytes, never replaced while entries exist.
    #[test]
    fn the_machine_key_is_made_once_and_never_silently_replaced() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path();
        sealed_entry(home, &Scope::Shared, "moai-test-a");
        let master = fs::read(master_path(home)).unwrap();
        assert_eq!(master.len(), 32);
        sealed_entry(home, &Scope::Shared, "moai-test-b");
        assert_eq!(fs::read(master_path(home)).unwrap(), master);
        // Lost key with entries left: no new key, the write is refused, the read too.
        fs::remove_file(master_path(home)).unwrap();
        let err = set(home, &Scope::Shared, "glm", "moai-test-c").unwrap_err();
        assert!(err.contains("missing"), "{err}");
        assert!(!master_path(home).exists());
        let b = read_entry(home, &Scope::Shared, "glm").unwrap_err();
        assert_eq!(b.code, "key_file_unsafe");
        // A private key file of another length: unsafe for its length (31 and 33 bytes; 32 is
        // the only length). Mode 0600 so only the length can refuse it.
        for (len, why) in [
            (31usize, "is not a 32-byte key"),
            (33, "is larger than 32 bytes"),
        ] {
            fs::write(master_path(home), vec![1u8; len]).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(master_path(home), fs::Permissions::from_mode(0o600)).unwrap();
            }
            let b = load_master(home).unwrap_err();
            assert_eq!(b.code, "key_file_unsafe", "{len}");
            assert!(b.reason.ends_with(why), "{len}: {}", b.reason);
        }
        fs::write(master_path(home), [1u8; 32]).unwrap();
        assert_eq!(load_master(home).unwrap(), Some([1u8; 32]));
    }

    /// Decision 4: the project's entry first, the shared one only when the project has none;
    /// a broken project entry does not fall through.
    #[test]
    fn the_project_comes_before_the_shared_folder() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path();
        let p = Scope::Project("demo-0123abcd".into());
        assert_eq!(read(home, Some(&p), "glm").unwrap(), None);
        sealed_entry(home, &Scope::Shared, "moai-test-shared");
        let (v, s) = read(home, Some(&p), "glm").unwrap().unwrap();
        assert_eq!((v.as_str(), s), ("moai-test-shared", Scope::Shared));
        assert_eq!(read(home, None, "glm").unwrap().unwrap().1, Scope::Shared);
        sealed_entry(home, &p, "moai-test-project");
        let (v, s) = read(home, Some(&p), "glm").unwrap().unwrap();
        assert_eq!((v.as_str(), s), ("moai-test-project", p.clone()));
        fs::write(entry_path(home, &p, "glm"), b"MOAIKV1\nbroken").unwrap();
        assert_eq!(
            read(home, Some(&p), "glm").unwrap_err().code,
            "key_file_unsafe"
        );
    }

    /// The entry bound: an entry of exactly the largest size is read; one byte more is not.
    #[test]
    fn the_entry_file_bound_is_65583_bytes() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path();
        let max = "k".repeat(65_535);
        let path = sealed_entry(home, &Scope::Shared, &max);
        assert_eq!(fs::metadata(&path).unwrap().len(), 65_583);
        assert_eq!(
            read_entry(home, &Scope::Shared, "glm")
                .unwrap()
                .unwrap()
                .len(),
            65_535
        );
        let mut bytes = fs::read(&path).unwrap();
        bytes.push(0);
        fs::write(&path, &bytes).unwrap();
        let b = read_entry(home, &Scope::Shared, "glm").unwrap_err();
        assert!(b.reason.contains("larger than 65583 bytes"), "{}", b.reason);
    }

    // ---- the binding record as a name list and the turn of a bundle ----

    /// A project folder with a `0700` vault, for the binding and turn tests.
    fn bundle_home() -> (tempfile::TempDir, String) {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path();
        let folder = "proj-0123abcd";
        ensure_dir(home, &vault_dir(home).join(folder)).unwrap();
        (dir, folder.to_string())
    }

    /// Stores a named glm key, so a binding list can name it.
    fn stored(home: &Path, name: &str) {
        set(
            home,
            &named_scope("glm", name).unwrap(),
            "glm",
            &format!("moai-test-value-for-{name}"),
        )
        .unwrap();
    }

    /// Writes a binding record directly, private, so the parse rules are tested without a
    /// stored key.
    fn write_record(home: &Path, folder: &str, text: &str) {
        fs::write(binding_path(home, folder), text).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(
                binding_path(home, folder),
                fs::Permissions::from_mode(0o600),
            )
            .unwrap();
        }
    }

    /// Writes a turn record directly, private, so the read rules and the re-bundle case are
    /// tested without a launch.
    fn write_turn(home: &Path, folder: &str, text: &str) {
        fs::write(turn_path(home, folder), text).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(turn_path(home, folder), fs::Permissions::from_mode(0o600))
                .unwrap();
        }
    }

    /// Whether a temporary file of a failed write is left in the folder.
    fn no_partial_file(dir: &Path) -> bool {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(|item| item.ok())
            .all(|item| !item.file_name().to_string_lossy().contains(".tmp-"))
    }

    /// Sets the mtime of `path` back, so a lock counts as stale without a 10-second wait.
    #[cfg(unix)]
    fn backdate(path: &Path, seconds_ago: i64) {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let stamp = libc::timeval {
            tv_sec: now - seconds_ago,
            tv_usec: 0,
        };
        let times = [stamp, stamp];
        assert_eq!(unsafe { libc::utimes(c.as_ptr(), times.as_ptr()) }, 0);
    }

    /// The refusal subject [`take_turn_lock_with`] passes for `folder`, what the timed take
    /// names the lock in the tests below.
    fn turn_subject(folder: &str) -> String {
        format!("the turn lock of the project folder {folder}")
    }

    /// REQ-1, REQ-3: the record is a comma-separated name list on one line; a single-name
    /// record reads as a list of one, and the plain read answers its first name.
    #[test]
    fn binding_record_parses_as_a_name_list() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        write_record(home, &folder, "alpha\n");
        assert_eq!(
            binding_names(home, &folder).unwrap().unwrap(),
            vec!["alpha".to_string()]
        );
        write_record(home, &folder, "alpha,beta\n");
        assert_eq!(
            binding_names(home, &folder).unwrap().unwrap(),
            vec!["alpha".to_string(), "beta".to_string()]
        );
        // No line end: the record still reads.
        write_record(home, &folder, "alpha,beta");
        assert_eq!(
            binding_names(home, &folder).unwrap().unwrap(),
            vec!["alpha".to_string(), "beta".to_string()]
        );
        assert_eq!(binding(home, &folder).unwrap().as_deref(), Some("alpha"));
    }

    /// REQ-1: an empty item, a duplicate and a space inside an item refuse with the one fixed
    /// sentence, which never quotes the record's content — an item may be a key typed in the
    /// wrong place.
    #[test]
    fn binding_record_refuses_empty_items_duplicates_and_spaces() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        for text in [
            ",alpha\n",
            "alpha,\n",
            "alpha,,beta\n",
            "\n",
            "",
            "alpha,alpha\n",
            "alpha beta,gamma\n",
            "alpha,beta \n",
        ] {
            write_record(home, &folder, text);
            let b = binding_names(home, &folder).unwrap_err();
            assert_eq!(b.code, "key_binding_unusable", "{text:?}");
            assert!(
                b.reason.contains("does not hold key names"),
                "{text:?}: {}",
                b.reason
            );
            for item in text.strip_suffix('\n').unwrap_or(text).split(',') {
                if !item.is_empty() {
                    assert!(!b.reason.contains(item), "{text:?}: {}", b.reason);
                }
            }
        }
        write_record(home, &folder, "alpha,alpha\n");
        assert_eq!(
            binding_names(home, &folder).unwrap_err().next,
            "record the names again"
        );
    }

    /// REQ-1, D-6: the bound is 512 bytes — a record of 15 names of 32 bytes (495) reads, one
    /// of 16 (528) is refused, and a binding that would write one is refused before anything
    /// is written.
    #[test]
    fn binding_record_is_bounded_at_512_bytes() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let names = |count: usize| -> Vec<String> {
            (0..count)
                .map(|i| format!("{}{}", "a".repeat(31), char::from(b'a' + i as u8)))
                .collect()
        };
        fn refs(list: &[String]) -> Vec<&str> {
            list.iter().map(String::as_str).collect()
        }
        // The write side: 15 names pass the bound (and reach the existence check), 16 refuse.
        let err = bind_names(home, &Scope::Project(folder.clone()), &refs(&names(15))).unwrap_err();
        assert!(err.contains("key_absent"), "{err}");
        let err = bind_names(home, &Scope::Project(folder.clone()), &refs(&names(16))).unwrap_err();
        assert!(err.contains("exceeds 512 bytes"), "{err}");
        assert!(!binding_path(home, &folder).exists(), "nothing is written");
        // The read side: a record of 528 bytes is over the bound, 495 is not.
        let over = format!("{}\n", names(16).join(","));
        assert_eq!(over.len(), 528);
        write_record(home, &folder, &over);
        let b = binding_names(home, &folder).unwrap_err();
        assert!(b.reason.contains("larger than 512 bytes"), "{}", b.reason);
        let fits = format!("{}\n", names(15).join(","));
        assert_eq!(fits.len(), 495);
        write_record(home, &folder, &fits);
        assert_eq!(binding_names(home, &folder).unwrap().unwrap().len(), 15);
    }

    /// REQ-1 to REQ-3 through the write path: the bundle record holds the names on one line,
    /// the answer keeps `name` as the first name and adds `names`, and a one-name binding
    /// writes the record of one.
    #[test]
    fn bind_names_writes_the_bundle_and_one_name_stays_compatible() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        stored(home, "alpha");
        stored(home, "beta");
        let project = Scope::Project(folder.clone());
        let answer = bind_names(home, &project, &["alpha", "beta"]).unwrap();
        assert_eq!(answer["name"].as_str(), Some("alpha"));
        assert_eq!(answer["names"][0].as_str(), Some("alpha"));
        assert_eq!(answer["names"][1].as_str(), Some("beta"));
        assert_eq!(answer["written"].as_bool(), Some(true));
        assert_eq!(
            fs::read(binding_path(home, &folder)).unwrap(),
            b"alpha,beta\n"
        );
        assert_eq!(
            binding_names(home, &folder).unwrap().unwrap(),
            vec!["alpha".to_string(), "beta".to_string()]
        );
        // One name: today's record, read as a list of one (REQ-3).
        stored(home, "gamma");
        let answer = bind_names(home, &project, &["gamma"]).unwrap();
        assert_eq!(answer["name"].as_str(), Some("gamma"));
        assert_eq!(answer["names"][0].as_str(), Some("gamma"));
        assert_eq!(answer["names"].as_array().unwrap().len(), 1);
        assert_eq!(fs::read(binding_path(home, &folder)).unwrap(), b"gamma\n");
        assert_eq!(
            binding_names(home, &folder).unwrap().unwrap(),
            vec!["gamma".to_string()]
        );
    }

    /// REQ-2: a list naming a key that is not stored refuses with the existing shape and
    /// writes nothing; a name that breaks the name rule is never quoted back.
    #[test]
    fn bind_names_refuses_an_absent_or_invalid_name_writing_nothing() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        stored(home, "alpha");
        let project = Scope::Project(folder.clone());
        let err = bind_names(home, &project, &["alpha", "beta"]).unwrap_err();
        assert!(err.contains("key_absent"), "{err}");
        assert!(err.contains("no key named `beta` is stored"), "{err}");
        assert!(!binding_path(home, &folder).exists(), "nothing is written");
        let err = bind_names(home, &project, &["alpha", "has space"]).unwrap_err();
        assert!(err.contains("a key name is 1-32 characters"), "{err}");
        assert!(!err.contains("has space"), "{err}");
        assert!(!binding_path(home, &folder).exists());
        let err = bind_names(home, &project, &["alpha", "alpha"]).unwrap_err();
        assert!(err.contains("duplicate"), "{err}");
        assert!(!binding_path(home, &folder).exists());
    }

    /// REQ-4, D-1: the pick walks the list, wraps past the end to the first, and starts from
    /// the first name when there is no pick or the recorded one left the list.
    #[test]
    fn next_pick_walks_wraps_and_starts_from_the_first_name() {
        let names = ["alpha", "beta", "gamma"];
        assert_eq!(next_pick(&names, None), "alpha");
        assert_eq!(next_pick(&names, Some("alpha")), "beta");
        assert_eq!(next_pick(&names, Some("beta")), "gamma");
        assert_eq!(next_pick(&names, Some("gamma")), "alpha");
        assert_eq!(next_pick(&names, Some("zeta")), "alpha");
        assert_eq!(next_pick(&["alpha"], Some("alpha")), "alpha");
    }

    /// REQ-4, REQ-13: three launches pick alpha, beta, gamma and wrap to alpha; peek answers
    /// the next pick and records nothing; an unknown turn name starts from the first.
    #[test]
    fn advance_turn_walks_the_bundle_and_peek_does_not_advance() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let names = ["alpha", "beta", "gamma"];
        assert_eq!(peek_turn(home, &folder, &names).unwrap(), "alpha");
        assert!(!turn_path(home, &folder).exists(), "peek writes nothing");
        assert!(
            !turn_lock_path(home, &folder).exists(),
            "peek takes no lock"
        );
        assert_eq!(advance_turn(home, &folder, &names).unwrap(), "alpha");
        assert_eq!(fs::read(turn_path(home, &folder)).unwrap(), b"alpha\n");
        assert_eq!(peek_turn(home, &folder, &names).unwrap(), "beta");
        assert_eq!(fs::read(turn_path(home, &folder)).unwrap(), b"alpha\n");
        assert_eq!(advance_turn(home, &folder, &names).unwrap(), "beta");
        assert_eq!(advance_turn(home, &folder, &names).unwrap(), "gamma");
        assert_eq!(advance_turn(home, &folder, &names).unwrap(), "alpha");
        write_turn(home, &folder, "zeta\n");
        assert_eq!(peek_turn(home, &folder, &names).unwrap(), "alpha");
        assert_eq!(fs::read(turn_path(home, &folder)).unwrap(), b"zeta\n");
    }

    /// A turn record that holds no key name refuses: a launch stops rather than picks from a
    /// record it cannot trust.
    #[test]
    fn a_turn_record_without_a_key_name_refuses() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        write_turn(home, &folder, "not a name\n");
        let b = peek_turn(home, &folder, &["alpha", "beta"]).unwrap_err();
        assert_eq!(b.code, "key_turn_unusable");
        assert!(
            b.reason.contains("does not hold one key name"),
            "{}",
            b.reason
        );
    }

    /// REQ-12, REQ-3: a one-name bundle picks its name and writes no turn record and no lock.
    #[test]
    fn a_one_name_bundle_touches_no_turn_state() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let names = ["alpha"];
        assert_eq!(peek_turn(home, &folder, &names).unwrap(), "alpha");
        assert_eq!(advance_turn(home, &folder, &names).unwrap(), "alpha");
        assert!(!turn_path(home, &folder).exists());
        assert!(!turn_lock_path(home, &folder).exists());
    }

    /// REQ-5: a failed turn write leaves no temporary file and no lock, so the next launch is
    /// not held back; the same holds for the atomic write itself.
    #[test]
    fn a_failed_turn_write_leaves_no_partial_file_and_no_lock() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let project_dir = vault_dir(home).join(&folder);
        // The record's place holds a folder: the write cannot go through it.
        fs::create_dir(turn_path(home, &folder)).unwrap();
        let b = advance_turn(home, &folder, &["alpha", "beta"]).unwrap_err();
        assert_eq!(b.code, "key_file_unsafe", "{}", b.reason);
        assert!(!turn_lock_path(home, &folder).exists(), "no lock is left");
        assert!(no_partial_file(&project_dir), "no partial file is left");
        // The atomic write: a rename that cannot go through leaves no temporary file.
        assert!(publish(&project_dir, &turn_path(home, &folder), b"alpha\n", false).is_err());
        assert!(no_partial_file(&project_dir));
    }

    /// REQ-5: launches contending for the lock serialize — four picks over two names are
    /// exactly two of each, so no two picks in a row can be the same name. The picks are
    /// compared as a multiset: the order the threads record them in is not the pick order.
    #[test]
    fn contending_launches_never_take_the_same_name_twice() {
        let (dir, folder) = bundle_home();
        let home = dir.path().to_path_buf();
        let picks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut handles = Vec::new();
        for _ in 0..4 {
            let picks = picks.clone();
            let home = home.clone();
            let folder = folder.clone();
            handles.push(std::thread::spawn(move || {
                let pick = advance_turn(&home, &folder, &["alpha", "beta"])
                    .expect("a contended pick succeeds");
                picks.lock().unwrap().push(pick);
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let mut picks = picks.lock().unwrap().clone();
        assert_eq!(picks.len(), 4, "{picks:?}");
        picks.sort();
        assert_eq!(picks, vec!["alpha", "alpha", "beta", "beta"], "{picks:?}");
        assert!(
            !turn_lock_path(&home, &folder).exists(),
            "the lock is removed"
        );
    }

    /// SPEC-20261213-key-turn-delete-pending AC-6: launches that start together, round after
    /// round, all get a pick — none is refused while another launch's lock is being removed.
    #[test]
    fn repeated_contention_never_refuses_a_launch() {
        const LAUNCHES: usize = 8;
        let (dir, folder) = bundle_home();
        let home = dir.path();
        for round in 0..25 {
            let start = std::sync::Barrier::new(LAUNCHES);
            let results: Vec<_> = std::thread::scope(|scope| {
                let handles: Vec<_> = (0..LAUNCHES)
                    .map(|_| {
                        scope.spawn(|| {
                            start.wait();
                            advance_turn(home, &folder, &["alpha", "beta"])
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| handle.join().unwrap())
                    .collect()
            });
            let mut picks: Vec<String> = results
                .into_iter()
                .map(|result| {
                    result.unwrap_or_else(|blocked| {
                        panic!("round {round}: a contended pick was refused: {blocked:?}")
                    })
                })
                .collect();
            picks.sort();
            let half = LAUNCHES / 2;
            assert_eq!(
                picks,
                [vec!["alpha"; half], vec!["beta"; half]].concat(),
                "round {round}"
            );
            assert!(
                !turn_lock_path(home, &folder).exists(),
                "round {round}: a lock is left"
            );
        }
    }

    /// The create error a host gives for permission denied: `ERROR_ACCESS_DENIED` on Windows,
    /// `EACCES` elsewhere.
    fn denied() -> std::io::Error {
        let error = std::io::Error::from_raw_os_error(if cfg!(windows) { 5 } else { 13 });
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        error
    }

    /// The refusal text that carries the OS error number of `error`.
    fn cannot_be_taken(error: &std::io::Error) -> String {
        format!(
            "cannot be taken (os error {})",
            error.raw_os_error().unwrap()
        )
    }

    /// SPEC-20261213-key-turn-delete-pending AC-1: on Windows a create that is denied twice is
    /// waited out, and the third one takes the lock.
    #[test]
    fn turn_lock_waits_out_a_denied_create_on_windows() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let mut calls = 0;
        let taken = take_turn_lock_with(home, &folder, true, |path| {
            calls += 1;
            if calls <= 2 {
                Err(denied())
            } else {
                create_private_new(path).map(|_| ())
            }
        });
        taken.expect("a denied create is waited out");
        assert_eq!(calls, 3);
        assert!(turn_lock_path(home, &folder).exists(), "the lock is taken");
    }

    /// SPEC-20261213-key-turn-delete-pending AC-2: a create denied for the whole retry window
    /// refuses with the OS error number, and even a stale file at the lock path stays.
    #[test]
    fn turn_lock_denied_to_the_window_end_refuses_and_removes_nothing() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let lock = turn_lock_path(home, &folder);
        create_private_new(&lock).unwrap();
        let aged = std::time::Duration::from_millis(TURN_LOCK_STALE_MS * 2);
        fs::OpenOptions::new()
            .write(true)
            .open(&lock)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - aged)
            .unwrap();
        assert!(turn_lock_is_stale(&lock), "the planted file is stale");
        let mut calls = 0;
        let start = std::time::Instant::now();
        let refused = take_turn_lock_with(home, &folder, true, |_| {
            calls += 1;
            Err(denied())
        })
        .expect_err("a create that stays denied refuses");
        let waited = start.elapsed();
        assert_eq!(refused.code, "key_turn_busy", "{}", refused.reason);
        assert!(
            refused.reason.contains(&cannot_be_taken(&denied())),
            "{}",
            refused.reason
        );
        assert!(lock.exists(), "the file at the lock path is left in place");
        assert!(calls > 1, "the create is retried, calls = {calls}");
        assert!(
            waited >= std::time::Duration::from_millis(TURN_LOCK_WINDOW_MS),
            "refused only when the window ends, waited {waited:?}"
        );
    }

    /// SPEC-20261213-key-turn-delete-pending AC-3: off Windows a denied create refuses after
    /// one call.
    #[test]
    fn turn_lock_refuses_a_denied_create_at_once_off_windows() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let mut calls = 0;
        let refused = take_turn_lock_with(home, &folder, false, |_| {
            calls += 1;
            Err(denied())
        })
        .expect_err("a denied create refuses off Windows");
        assert_eq!(calls, 1);
        assert_eq!(refused.code, "key_turn_busy", "{}", refused.reason);
        assert!(
            refused.reason.contains(&cannot_be_taken(&denied())),
            "{}",
            refused.reason
        );
    }

    /// SPEC-20261213-key-turn-delete-pending AC-4: an error that is neither "exists" nor
    /// "permission denied" refuses after one call, on the Windows branch too.
    #[test]
    fn turn_lock_refuses_any_other_error_at_once() {
        // "Path not found": `ERROR_PATH_NOT_FOUND` on Windows, `ENOENT` elsewhere.
        let other = || std::io::Error::from_raw_os_error(if cfg!(windows) { 3 } else { 2 });
        assert_eq!(other().kind(), std::io::ErrorKind::NotFound);
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let mut calls = 0;
        let refused = take_turn_lock_with(home, &folder, true, |_| {
            calls += 1;
            Err(other())
        })
        .expect_err("any other create error refuses");
        assert_eq!(calls, 1);
        assert_eq!(refused.code, "key_turn_busy", "{}", refused.reason);
        assert!(
            refused.reason.contains(&cannot_be_taken(&other())),
            "{}",
            refused.reason
        );
    }

    /// The "exists" create error, as `create_new` answers it.
    fn exists() -> std::io::Error {
        std::io::Error::from(std::io::ErrorKind::AlreadyExists)
    }

    /// Puts a different lock file in the lock's place, as the next launch in a moving queue
    /// does: the old one is removed and a new one created.
    fn replace_lock(path: &Path) {
        let _ = fs::remove_file(path);
        create_private_new(path).unwrap();
        // Two creates inside one clock tick of a coarse file system would look like one file;
        // the Windows file time ticks about every 16 ms.
        std::thread::sleep(std::time::Duration::from_millis(REPLACE_PAUSE_MS));
    }

    /// The pause `replace_lock` ends with: the least time one replacement takes.
    const REPLACE_PAUSE_MS: u64 = 20;

    /// AC-1 (REQ-1): a lock file that is replaced for longer than the wait window and then
    /// released is waited out, because every new file restarts the window.
    #[test]
    fn turn_lock_wait_restarts_when_the_lock_file_changes() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        // The test must not depend on how fast the runner replaces a file. A replacement takes
        // at least `REPLACE_PAUSE_MS`, so the replacements alone outlast the window on any
        // runner (without the restart the window would end first). Two slow-runner limits:
        // the first replacement runs before the first file is seen, so it must fit in the
        // window (500 ms, three times the slowest replacement seen, about 165 ms in the
        // release CI run 50033511508 on macOS); and all replacements must fit in the ceiling
        // (60 s over 30 replacements, 2 s each), so the ceiling is never what ends the wait.
        const REPLACEMENTS: u32 = 30;
        let window = std::time::Duration::from_millis(500);
        let ceiling = std::time::Duration::from_secs(60);
        assert!(
            std::time::Duration::from_millis(REPLACE_PAUSE_MS) * REPLACEMENTS > window,
            "the replacements outlast the window by themselves"
        );
        let mut calls = 0;
        let start = std::time::Instant::now();
        let taken = take_turn_lock_timed(
            &turn_lock_path(home, &folder),
            &turn_subject(&folder),
            false,
            window,
            ceiling,
            |path| {
                calls += 1;
                if calls <= REPLACEMENTS {
                    replace_lock(path);
                    Err(exists())
                } else {
                    let _ = fs::remove_file(path);
                    create_private_new(path).map(|_| ())
                }
            },
        );
        taken.expect("a queue that keeps moving is waited out");
        assert_eq!(calls, REPLACEMENTS + 1);
        assert!(
            start.elapsed() > window,
            "the wait outlasted one window, waited {:?}",
            start.elapsed()
        );
    }

    /// AC-2 (REQ-3): the same lock file for the whole window refuses only when the window
    /// ends, and the file stays.
    #[test]
    fn turn_lock_same_file_to_the_window_end_refuses() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let lock = turn_lock_path(home, &folder);
        create_private_new(&lock).unwrap();
        let window = std::time::Duration::from_millis(150);
        let ceiling = std::time::Duration::from_secs(5);
        let start = std::time::Instant::now();
        let refused = take_turn_lock_timed(
            &turn_lock_path(home, &folder),
            &turn_subject(&folder),
            false,
            window,
            ceiling,
            |_| Err(exists()),
        )
        .expect_err("a lock that never changes refuses");
        let waited = start.elapsed();
        assert_eq!(refused.code, "key_turn_busy", "{}", refused.reason);
        assert!(
            refused.reason.contains("is held by another launch"),
            "{}",
            refused.reason
        );
        assert!(
            waited >= window,
            "refused only at the window end, {waited:?}"
        );
        assert!(
            waited < ceiling,
            "refused at the window, not the ceiling, {waited:?}"
        );
        assert!(lock.exists(), "the lock file is left in place");
    }

    /// AC-3 (REQ-4): a lock file that keeps changing is refused at the ceiling.
    #[test]
    fn turn_lock_wait_ends_at_the_ceiling_whatever_changes() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        // The window is wider than one replacement on a slow runner (about 165 ms), because the
        // first replacement runs before the first file is seen and has no restart behind it.
        let window = std::time::Duration::from_millis(500);
        let ceiling = std::time::Duration::from_millis(1_000);
        let start = std::time::Instant::now();
        let refused = take_turn_lock_timed(
            &turn_lock_path(home, &folder),
            &turn_subject(&folder),
            false,
            window,
            ceiling,
            |path| {
                replace_lock(path);
                Err(exists())
            },
        )
        .expect_err("a queue that never ends refuses at the ceiling");
        let waited = start.elapsed();
        assert_eq!(refused.code, "key_turn_busy", "{}", refused.reason);
        assert!(
            refused.reason.contains("is held by another launch"),
            "{}",
            refused.reason
        );
        assert!(waited >= ceiling, "waited to the ceiling, {waited:?}");
        assert!(
            waited < ceiling * 5,
            "refused soon after the ceiling, {waited:?}"
        );
    }

    /// AC-4 (REQ-2): when the lock file cannot be read the window is the fixed one: it is not
    /// restarted, so the refusal comes at the window and not at the ceiling.
    #[test]
    fn turn_lock_unreadable_identity_keeps_the_fixed_window() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        assert!(!turn_lock_path(home, &folder).exists());
        let window = std::time::Duration::from_millis(150);
        let ceiling = std::time::Duration::from_secs(5);
        let start = std::time::Instant::now();
        let refused = take_turn_lock_timed(
            &turn_lock_path(home, &folder),
            &turn_subject(&folder),
            false,
            window,
            ceiling,
            |_| Err(exists()),
        )
        .expect_err("an unreadable lock refuses at the window");
        let waited = start.elapsed();
        assert!(
            refused.reason.contains("is held by another launch"),
            "{}",
            refused.reason
        );
        assert!(waited >= window, "waited the window, {waited:?}");
        assert!(waited < ceiling, "not restarted, {waited:?}");
    }

    /// AC-5 (REQ-5): the refusal says how long it waited and how many lock files it saw, and
    /// names no key.
    #[test]
    fn turn_lock_refusal_reports_the_wait_and_the_files_seen() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        create_private_new(&turn_lock_path(home, &folder)).unwrap();
        let window = std::time::Duration::from_millis(150);
        let ceiling = std::time::Duration::from_secs(5);
        let refused = take_turn_lock_timed(
            &turn_lock_path(home, &folder),
            &turn_subject(&folder),
            false,
            window,
            ceiling,
            |_| Err(exists()),
        )
        .expect_err("a lock that never changes refuses");
        let reason = refused.reason.as_str();
        let waited_ms: u128 = reason
            .split("waited ")
            .nth(1)
            .and_then(|rest| rest.split(" ms").next())
            .and_then(|number| number.parse().ok())
            .unwrap_or_else(|| panic!("the reason names the wait in ms: {reason}"));
        assert!(waited_ms >= window.as_millis(), "{reason}");
        assert!(reason.contains("lock files seen: 1"), "{reason}");
        assert!(!reason.contains("moai-test-value"), "{reason}");
    }

    /// AC-10 (REQ-6): on Windows a removal that is denied twice is retried and the third one
    /// removes the lock.
    #[test]
    fn turn_lock_removal_waits_out_a_denied_remove_on_windows() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let lock = turn_lock_path(home, &folder);
        create_private_new(&lock).unwrap();
        let mut calls = 0;
        remove_turn_lock_with(&lock, true, std::time::Duration::from_secs(5), |path| {
            calls += 1;
            if calls <= 2 {
                Err(denied())
            } else {
                fs::remove_file(path)
            }
        });
        assert_eq!(calls, 3);
        assert!(!lock.exists(), "the lock is gone");
    }

    /// AC-11 (REQ-7): a removal denied to the window end leaves the lock and the recorded
    /// pick is returned.
    #[test]
    fn turn_lock_removal_denied_to_the_window_end_keeps_the_pick() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let mut calls = 0;
        let picked = advance_turn_with_remove(
            home,
            &folder,
            &["alpha", "beta"],
            true,
            // Wide enough that a stalled runner still reaches the second call before the
            // window ends: the first denial is answered at once and the retry follows it.
            std::time::Duration::from_millis(1_000),
            |_| {
                calls += 1;
                Err(denied())
            },
        )
        .expect("a lock that cannot be removed does not fail the pick");
        assert!(calls > 1, "the removal is retried, calls = {calls}");
        assert!(turn_lock_path(home, &folder).exists(), "the lock stays");
        assert_eq!(
            read_turn(home, &folder).unwrap().as_deref(),
            Some(picked.as_str())
        );
    }

    /// AC-11 (REQ-7): off Windows, and for an error that is not "permission denied", the
    /// removal is tried once.
    #[test]
    fn turn_lock_removal_tries_once_off_windows_and_on_other_errors() {
        let (dir, folder) = bundle_home();
        let lock = turn_lock_path(dir.path(), &folder);
        let window = std::time::Duration::from_secs(5);
        let mut calls = 0;
        remove_turn_lock_with(&lock, false, window, |_| {
            calls += 1;
            Err(denied())
        });
        assert_eq!(calls, 1, "off Windows a denied removal is not retried");
        let mut calls = 0;
        remove_turn_lock_with(&lock, true, window, |_| {
            calls += 1;
            Err(std::io::Error::from(std::io::ErrorKind::NotFound))
        });
        assert_eq!(calls, 1, "another error is not retried");
    }

    /// REQ-6, REQ-7: a lock older than the stale window is removed once and the pick succeeds;
    /// a fresh lock held by another launch refuses with `key_turn_busy`, naming the folder and
    /// the next action, and no record is written.
    #[cfg(unix)]
    #[test]
    fn a_stale_lock_is_recovered_and_a_fresh_one_refuses_with_key_turn_busy() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let names = ["alpha", "beta"];
        create_private_new(&turn_lock_path(home, &folder)).unwrap();
        backdate(&turn_lock_path(home, &folder), 30);
        assert_eq!(advance_turn(home, &folder, &names).unwrap(), "alpha");
        assert!(
            !turn_lock_path(home, &folder).exists(),
            "the stale lock is gone"
        );
        create_private_new(&turn_lock_path(home, &folder)).unwrap();
        let b = advance_turn(home, &folder, &names).unwrap_err();
        assert_eq!(b.code, "key_turn_busy", "{}", b.reason);
        assert!(b.reason.contains("turn lock"), "{}", b.reason);
        assert!(b.reason.contains(folder.as_str()), "{}", b.reason);
        assert!(!b.reason.contains("alpha"), "no key name: {}", b.reason);
        assert_eq!(b.next, "wait a moment and launch again");
        assert_eq!(
            fs::read(turn_path(home, &folder)).unwrap(),
            b"alpha\n",
            "the refused launch wrote nothing"
        );
    }

    /// A link in the turn record's or the lock's place is refused, never followed or removed.
    #[cfg(unix)]
    #[test]
    fn a_link_in_the_turn_places_is_refused_not_followed() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        let names = ["alpha", "beta"];
        fs::write(home.join("elsewhere"), "x").unwrap();
        std::os::unix::fs::symlink(home.join("elsewhere"), turn_path(home, &folder)).unwrap();
        let b = peek_turn(home, &folder, &names).unwrap_err();
        assert_eq!(b.code, "key_file_unsafe", "{}", b.reason);
        std::os::unix::fs::symlink(home.join("elsewhere"), turn_lock_path(home, &folder)).unwrap();
        let b = advance_turn(home, &folder, &names).unwrap_err();
        assert_eq!(b.code, "key_turn_busy", "{}", b.reason);
    }

    /// REQ-14: `--clear` removes the turn record with the binding and a stale lock, and leaves
    /// a fresh lock alone — a launch may hold it.
    #[test]
    fn unbind_removes_the_turn_record_and_the_stale_lock() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        stored(home, "alpha");
        stored(home, "beta");
        let project = Scope::Project(folder.clone());
        bind_names(home, &project, &["alpha", "beta"]).unwrap();
        advance_turn(home, &folder, &["alpha", "beta"]).unwrap();
        assert!(turn_path(home, &folder).exists());
        let answer = unbind(home, &project).unwrap();
        assert_eq!(answer["removed"].as_bool(), Some(true));
        assert_eq!(answer["turn_removed"].as_bool(), Some(true));
        assert!(!binding_path(home, &folder).exists());
        assert!(!turn_path(home, &folder).exists());
        // A bundle recorded again starts from its first name (D-1).
        bind_names(home, &project, &["alpha", "beta"]).unwrap();
        assert_eq!(
            peek_turn(home, &folder, &["alpha", "beta"]).unwrap(),
            "alpha"
        );
        #[cfg(unix)]
        {
            // A stale lock goes with the clear, best-effort; a fresh one stays.
            create_private_new(&turn_lock_path(home, &folder)).unwrap();
            backdate(&turn_lock_path(home, &folder), 30);
            unbind(home, &project).unwrap();
            assert!(
                !turn_lock_path(home, &folder).exists(),
                "the stale lock goes"
            );
            create_private_new(&turn_lock_path(home, &folder)).unwrap();
            unbind(home, &project).unwrap();
            assert!(turn_lock_path(home, &folder).exists(), "a fresh lock stays");
        }
    }

    /// REQ-15's data: the project counts for every name its record holds, and for no other.
    #[test]
    fn bound_projects_matches_every_name_of_a_bundle() {
        let (dir, folder) = bundle_home();
        let home = dir.path();
        stored(home, "alpha");
        stored(home, "beta");
        bind_names(home, &Scope::Project(folder.clone()), &["alpha", "beta"]).unwrap();
        for name in ["alpha", "beta"] {
            let (bound, unread) = bound_projects(home, name).unwrap();
            assert_eq!(bound, vec![folder.clone()], "{name}");
            assert!(unread.is_empty(), "{unread:?}");
        }
        let (bound, unread) = bound_projects(home, "gamma").unwrap();
        assert!(bound.is_empty(), "{bound:?}");
        assert!(unread.is_empty(), "{unread:?}");
    }

    // The machine-wide live records and the pick (SPEC-20261226-glm-key-random-share).

    /// Holds the exclusive lock of a planted record until the file drops: a planted session a
    /// probe counts and a sweep must leave alone (the committed CLI tests' helper, in process).
    fn hold_record(home: &Path, key: &str, name: &str) -> fs::File {
        let path = live_record_path(home, key, name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            match file.try_lock() {
                Ok(()) => return file,
                Err(fs::TryLockError::WouldBlock) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(e) => panic!(
                    "{}: the test cannot take the exclusive lock: {e}",
                    path.display()
                ),
            }
        }
    }

    /// Q1: the record name carries the pid, the seconds and a random suffix, and two names
    /// one process makes never collide.
    #[test]
    fn record_names_are_unique_within_one_process() {
        let a = new_record_name();
        let b = new_record_name();
        assert_ne!(a, b, "two records of one process never share a name");
        assert_eq!(
            a.split('-').next(),
            Some(std::process::id().to_string()).as_deref()
        );
        for name in [&a, &b] {
            assert!(
                name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
                "a record name is a safe file name: {name}"
            );
        }
    }

    /// REQ-2: one seed repeats its answer, a thousand seeds split two tied names evenly, and
    /// every name of three comes up; a single-name set always answers its name.
    #[test]
    fn the_draw_repeats_one_seed_and_spreads_over_ties() {
        let ties = ["a", "b"];
        assert_eq!(draw(&ties, 1), draw(&ties, 1), "seed 1 repeats its answer");
        let mut a = 0;
        let mut b = 0;
        for seed in 0..=999u64 {
            match draw(&ties, seed) {
                "a" => a += 1,
                _ => b += 1,
            }
        }
        assert_eq!(a, 500, "a thousand seeds split two names evenly");
        assert_eq!(b, 500);
        let three = ["a", "b", "c"];
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..=299u64 {
            seen.insert(draw(&three, seed).to_string());
        }
        assert_eq!(seen.len(), 3, "every tied name comes up: {seen:?}");
        assert_eq!(draw(&["only"], 7), "only", "one name answers itself");
    }

    /// REQ-4: a locked record counts, an unlocked one does not, a key with no folder reads
    /// zero, and a record that is not a regular file counts nothing (REQ-9).
    #[cfg(unix)]
    #[test]
    fn the_count_reads_held_locks_and_skips_what_is_not_a_regular_file() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let _held = hold_record(home, "a", "session-1");
        let unlocked = live_record_path(home, "a", "leftover");
        fs::create_dir_all(unlocked.parent().unwrap()).unwrap();
        fs::write(&unlocked, "key=a\npid=999\n").unwrap();
        let not_a_file = live_record_path(home, "a", "not-a-file");
        fs::create_dir_all(&not_a_file).unwrap();
        assert_eq!(count_live(home, "a"), 1, "only the held record counts");
        assert_eq!(count_live(home, "b"), 0, "a key with no folder reads zero");
        drop(_held);
        assert_eq!(count_live(home, "a"), 0, "the dropped lock counts no more");
    }

    /// D-2, REQ-9: the sweep removes the records of the given keys whose exclusive lock it
    /// takes, and keeps a locked one and a record that is not a regular file.
    #[cfg(unix)]
    #[test]
    fn the_sweep_removes_only_the_records_it_can_lock() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let _held = hold_record(home, "a", "held-session");
        let leftover = live_record_path(home, "a", "leftover");
        fs::create_dir_all(leftover.parent().unwrap()).unwrap();
        fs::write(&leftover, "key=a\npid=999\n").unwrap();
        let other = live_record_path(home, "b", "other-leftover");
        fs::create_dir_all(other.parent().unwrap()).unwrap();
        fs::write(&other, "key=b\npid=999\n").unwrap();
        let not_a_file = live_record_path(home, "a", "not-a-file");
        fs::create_dir_all(&not_a_file).unwrap();
        sweep_live(home, &["a", "b"]);
        assert!(!leftover.exists(), "the lockless leftover goes");
        assert!(!other.exists(), "the given keys' leftovers go");
        assert!(
            live_record_path(home, "a", "held-session").exists(),
            "the locked record stays"
        );
        assert!(not_a_file.is_dir(), "the directory is not removed");
    }

    /// REQ-3, REQ-5: the record is private (0600), its body names the key, the project, the
    /// pid and the time and never a value; the count reads live only while the claim is
    /// held, and the file stays when the lock is gone.
    #[cfg(unix)]
    #[test]
    fn a_record_is_private_and_counts_while_its_claim_is_held() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let claim = record_live(home, "proj-fold", "alpha").unwrap();
        let records: Vec<_> = fs::read_dir(live_dir(home).join("alpha"))
            .unwrap()
            .collect();
        assert_eq!(records.len(), 1, "one record file: {records:?}");
        let path = records[0].as_ref().unwrap().path();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the record is private");
        let body = fs::read_to_string(&path).unwrap();
        assert!(body.contains("key=alpha\n"), "{body}");
        assert!(body.contains("project=proj-fold\n"), "{body}");
        assert!(
            body.contains(&format!("pid={}\n", std::process::id())),
            "{body}"
        );
        assert!(body.contains("time="), "{body}");
        assert!(!body.contains("moai-test-value"), "no value: {body}");
        assert_eq!(count_live(home, "alpha"), 1, "the held record counts");
        drop(claim);
        assert_eq!(count_live(home, "alpha"), 0, "the dropped lock reads zero");
        assert!(path.exists(), "the file stays without its lock");
    }

    /// REQ-7: the pick lock refuses a fresh holder within the window — naming the code, the
    /// lock and the folder, never a key — and a stale one is removed once and the take
    /// proceeds; the launcher's own removal takes the file away.
    #[cfg(unix)]
    #[test]
    fn the_pick_lock_refuses_a_fresh_holder_and_recovers_a_stale_one() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let lock = pick_lock_path(home);
        fs::create_dir_all(lock.parent().unwrap()).unwrap();
        create_private_new(&lock).unwrap();
        let refused = take_turn_lock_timed(
            &lock,
            "the pick lock of the project folder fold",
            false,
            std::time::Duration::from_millis(60),
            std::time::Duration::from_millis(120),
            |path| create_private_new(path).map(|_| ()),
        )
        .expect_err("a held pick lock refuses");
        assert_eq!(refused.code, "key_turn_busy", "{}", refused.reason);
        assert!(refused.reason.contains("pick lock"), "{}", refused.reason);
        assert!(refused.reason.contains("fold"), "{}", refused.reason);
        assert!(
            !refused.reason.contains("alpha"),
            "no key name: {}",
            refused.reason
        );
        assert!(lock.exists(), "the refusal removes nothing");
        backdate(&lock, 30);
        take_pick_lock(home, "fold").expect("a stale pick lock is recovered");
        assert!(lock.exists(), "the recovered lock is the take's own file");
        remove_turn_lock_with(&lock, false, std::time::Duration::from_secs(1), |path| {
            fs::remove_file(path)
        });
        assert!(!lock.exists(), "the pick lock is gone after the removal");
    }

    /// REQ-1, REQ-7, REQ-8: the pick answers the fewest-count name and locks its own record
    /// before the pick lock is removed; a locked record of another key bends the pick and
    /// survives the sweep.
    #[cfg(unix)]
    #[test]
    fn the_pick_answers_the_fewest_and_leaves_no_pick_lock_behind() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let _held = hold_record(home, "a", "busy-session");
        let (pick, claim) = pick_live(home, "fold", &["a", "b"]).unwrap();
        assert_eq!(pick, "b", "the only live key leaves b as the fewest");
        assert!(
            !pick_lock_path(home).exists(),
            "the pick lock is removed after the pick"
        );
        assert_eq!(
            count_live(home, "b"),
            1,
            "the pick's own record is locked when the pick returns"
        );
        drop(claim);
        assert_eq!(count_live(home, "b"), 0, "the dropped claim reads zero");
        assert!(
            live_record_path(home, "a", "busy-session").exists(),
            "the locked record survives the sweep"
        );
    }

    /// A one-name list answers its name without the pick lock and records like any launch.
    #[cfg(unix)]
    #[test]
    fn a_single_name_pick_answers_and_records_without_the_pick_lock() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let (pick, claim) = pick_live(home, "fold", &["only"]).unwrap();
        assert_eq!(pick, "only");
        assert!(!pick_lock_path(home).exists(), "no pick lock was taken");
        drop(claim);
        assert_eq!(count_live(home, "only"), 0, "the lock went with the claim");
    }

    /// REQ-7: a failed inner step refuses the pick and leaves no pick lock behind — a file
    /// at either key's folder makes the record fail under the lock.
    #[cfg(unix)]
    #[test]
    fn a_failed_pick_leaves_no_pick_lock_behind() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        fs::create_dir_all(live_dir(home)).unwrap();
        for key in ["a", "b"] {
            // A file where the key's record folder goes: whichever name the draw answers,
            // its record cannot be made inside the critical section.
            fs::write(live_dir(home).join(key), b"not a folder").unwrap();
        }
        let refused = pick_live(home, "fold", &["a", "b"]).unwrap_err();
        // The record folder cannot be made or judged: the safety refusal stops the pick.
        assert!(
            matches!(refused.code, "key_live_unwritable" | "key_file_unsafe"),
            "{}",
            refused.reason
        );
        assert!(
            !pick_lock_path(home).exists(),
            "the failed pick removed the pick lock"
        );
    }

    /// REQ-16: the peek answers the candidates with their machine-wide counts and the scheme
    /// sentence, and makes nothing — a key with no records reads zero, the files the peek
    /// finds are the ones the test planted, and no pick lock or record is created.
    #[cfg(unix)]
    #[test]
    fn the_peek_answers_candidates_and_the_scheme_and_makes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let _held = hold_record(home, "a", "session-1");
        let answer = peek_live(home, "fold", &["a", "b"]).unwrap();
        let candidates = answer["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 2, "{answer}");
        assert_eq!(candidates[0]["name"], "a", "{answer}");
        assert_eq!(candidates[0]["live"], 1, "{answer}");
        assert_eq!(candidates[1]["name"], "b", "{answer}");
        assert_eq!(candidates[1]["live"], 0, "{answer}");
        assert_eq!(answer["scheme"], json!(PICK_SCHEME), "{answer}");
        assert!(
            !live_dir(home).join("b").exists(),
            "the peek creates nothing"
        );
        assert!(!pick_lock_path(home).exists(), "the peek takes no lock");
    }

    /// REQ-2: the seed seam drives the draw in a debug build, trimmed; an unparsable value
    /// and no value fall through to the standard library's per-process keys.
    #[test]
    fn the_seed_seam_drives_the_draw_in_a_debug_build() {
        // cargo-nextest runs every test as its own process, so the variable does not leak.
        std::env::set_var(PICK_SEED_VAR, "1");
        assert_eq!(pick_seed(), 1);
        std::env::set_var(PICK_SEED_VAR, " 42 ");
        assert_eq!(
            pick_seed(),
            42,
            "the seam value is trimmed before the parse"
        );
        // Not a seed, and then no variable: the draw falls through to the per-process hash
        // keys and answers some u64 whatever they are.
        std::env::set_var(PICK_SEED_VAR, "not a number");
        let _ = pick_seed();
        std::env::remove_var(PICK_SEED_VAR);
        let _ = pick_seed();
    }
}
