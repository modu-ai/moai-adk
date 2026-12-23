//! Lane name registry (#2592 S-C, leader decision 6856973444 = option (가), design 6850553121).
//!
//! Claim ownership is judged by the session name alone, so two lanes started under one name
//! cannot be told apart, and under decision D1 the second lane's claim line silently renews the
//! first lane's card. The launcher never hands out an `agent-<n>` that is alive (#2971; it
//! reads this folder with [`live_agent_numbers`]), but a session started without it can pick
//! any name. `session-register` closes that gap on one machine and one
//! clone: it keeps one entry file per session under `<clone common dir>/.moai-cli/sessions/`
//! with a random `instance` and a lease, and refuses a name that another instance holds under a
//! live lease. A lane registers once at start and renews with the same instance at every wake;
//! the MODE-AGENT `session-id` step calls it before claiming and stops the round on a refusal.
//!
//! The entry file is named by the registering session's host session id (`<id>.json`,
//! SPEC-20261125-session-registry-session-key), so one session never owns two entries and a
//! session of another name never replaces a live entry; the lane name stays inside the entry.
//! A session without a usable id (none, not well formed, or one that is no file name) keeps the
//! old form, `<name>.json`. An entry is valid when its file name is its `name` or its own
//! `session`; both forms are read, and every lookup by name scans both ([`scan_by_name`]).
//!
//! The folder is the one the named-session locks use (`session::agent_seq_dir`), so every
//! worktree of the clone shares it and git never lists it. Writes go through a temporary file
//! and a rename under an exclusive `File::lock` on `registry.lock`, so two registrations of one
//! name cannot both succeed. Symlinks, non-regular files and oversized or malformed entries are
//! refused, never followed or overwritten. The `.live` locks stay keyed by name and belong to
//! the launcher.
//!
//! An entry may also carry `mode` (`leader` or `agent`, #2928 decision D1 = (A)), written by
//! `session-register --mode`. The statusline reads it with [`mode_of`] to tag the session.
//!
//! `lane_sessions` holds the host session ids the lane name has had, for the auditor's author
//! check and the signals of `card orchestrate plan`, never as a proof
//! (SPEC-20261222-auditor-live-lanes). A release of any entry but a `leader`'s leaves them in
//! `<name>.sessions`, which the next registration of the name moves back into its entry; no
//! reader of entries opens that file.

use std::fs::{self, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// Lease length when the caller gives none: four hours (#3015 C3; it was one hour). No hook
/// renews a lane's entry, so a lane that sits idle through a long CI or audit wait must not
/// lose its name; a dead lane's name is freed by the leader (`--release --by leader`), and the
/// fallback wake of 1,800 seconds (decision D6) renews it well inside this.
pub const DEFAULT_LEASE_SECS: u64 = 14_400;
/// Shortest accepted lease.
pub const MIN_LEASE_SECS: u64 = 60;
/// Longest accepted lease (one day).
pub const MAX_LEASE_SECS: u64 = 86_400;
/// Longest accepted session name.
pub const MAX_NAME_LEN: usize = 64;
/// Largest entry file read; a real entry is about 150 bytes.
const MAX_ENTRY_BYTES: u64 = 4_096;
/// Test-only: milliseconds to hold the registry lock between reading and writing.
pub const TEST_HOLD_VAR: &str = "MOAI_TEST_SESSION_REGISTRY_HOLD_MS";

/// A session name that is safe as a file name: 1 to 64 of `A-Z a-z 0-9 . _ -`, starting with
/// a letter or digit (so never `.`, `..` or a hidden file).
pub fn valid_name(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty()
        && b.len() <= MAX_NAME_LEN
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// An instance id: exactly 32 lowercase hex digits.
pub fn valid_instance(instance: &str) -> bool {
    instance.len() == 32
        && instance
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// A fresh instance id. Uniqueness, not secrecy: the standard library's per-process random
/// hasher keys, the clock and the process id, hashed together.
pub fn new_instance() -> String {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    h.write_u128(nanos);
    h.write_u32(std::process::id());
    let mut d = Sha256::new();
    d.update(h.finish().to_le_bytes());
    d.update(nanos.to_le_bytes());
    d.update(std::process::id().to_le_bytes());
    d.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `<clone common dir>/.moai-cli/sessions/`, shared by every worktree of the clone.
pub fn registry_dir(project: &Path) -> Result<PathBuf, String> {
    Ok(registry_paths(project)?.1)
}

/// The clone's git common dir and its registry folder.
fn registry_paths(project: &Path) -> Result<(PathBuf, PathBuf), String> {
    let id = crate::identity::identity_in(project, None)
        .map_err(|e| format!("session registry: {e}"))?;
    if id["identity_status"].as_str() != Some("ok") {
        return Err(format!(
            "session registry requires a git repository (identity_status {})",
            id["identity_status"].as_str().unwrap_or("unknown")
        ));
    }
    let common = PathBuf::from(
        id["clone_anchor"]
            .as_str()
            .ok_or("session registry requires a git repository")?,
    );
    let dir = crate::clone_root::path(&common).join("sessions");
    Ok((common, dir))
}

/// [`registry_dir`] for a reader that must not be misled through a link (C-80 audit N1): every
/// path component below the git common dir — the clone state folder and `sessions` — is read
/// with `lstat`, and a symbolic link on any of them is an error. Without this, a linked state
/// folder pointing at an empty registry reads as "no session".
pub fn registry_dir_unlinked(project: &Path) -> Result<PathBuf, String> {
    let (common, dir) = registry_paths(project)?;
    unlinked_below(&common, dir)
}

/// The link walk of [`registry_dir_unlinked`] for a registry folder already found below `common`.
fn unlinked_below(common: &Path, dir: PathBuf) -> Result<PathBuf, String> {
    let below = dir
        .strip_prefix(common)
        .map_err(|_| format!("session registry {} is not below its clone", dir.display()))?;
    let mut at = common.to_path_buf();
    for part in below.components() {
        at.push(part);
        refuse_symlink(&at)?;
    }
    Ok(dir)
}

/// Whether `name` has a live entry in the registry folder `dir`: the entry exists and its lease
/// runs past `now` (`lease_until > now`; an entry that ends exactly at `now` is over). A
/// missing entry is `false`; an unreadable, malformed or oversized one is an error (#3015 C2).
pub(crate) fn is_live(dir: &Path, name: &str, now: i64) -> Result<bool, String> {
    if !valid_name(name) {
        return Ok(false);
    }
    Ok(scan_by_name(dir, name)?
        .iter()
        .any(|f| f.entry.lease_until > now))
}

/// Whether `name` holds a live lease in the session registry of the clone `project` belongs
/// to, read without a lock or a write; `None` when the registry cannot be read (not a clone, a
/// link, an unreadable entry) — never "no" (#3015 C3b).
pub fn session_live(project: &Path, name: &str, now: i64) -> Option<bool> {
    let dir = registry_dir(project).ok()?;
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => is_live(&dir, name, now).ok(),
        Ok(_) => None,
        // No registry folder yet: no session has ever registered in this clone.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
        Err(_) => None,
    }
}

/// Takes the registry's exclusive lock (the one `register` holds) in the existing folder `dir`;
/// the lock is held until the returned file is dropped. The folder is not created (#3015 C2).
pub(crate) fn lock_existing(dir: &Path) -> Result<fs::File, String> {
    refuse_symlink(dir)?;
    let lock_path = dir.join("registry.lock");
    refuse_symlink(&lock_path)?;
    if !dir.is_dir() {
        return Err("session registry folder is missing".into());
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .and_then(|f| f.lock().map(|()| f))
        .map_err(|_| "session registry lock unavailable".to_string())
}

pub(crate) fn refuse_symlink(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err(format!(
            "session registry path {} is a symlink; refused",
            path.display()
        )),
        _ => Ok(()),
    }
}

/// The current entry — `instance`, `lease_until` and the `mode` text as written (#2928, read
/// through [`accepted_mode`] only) — or `None` when there is none. A non-regular file, an
/// oversized file or one that is not a well-formed entry for `name` is an error, never treated
/// as absent. Unknown keys are ignored, so an entry with `mode` is still schema 1.
type Entry = (String, i64, Option<String>);

fn read_entry(file: &Path, name: &str) -> Result<Option<Entry>, String> {
    Ok(read_full(file, name)?.map(|e| (e.instance, e.lease_until, e.mode)))
}

/// Most previous host session ids an entry keeps, newest first
/// (SPEC-20261123-lane-continues-card D-5: eight ids of 36 characters stay far under
/// [`MAX_ENTRY_BYTES`]).
pub const MAX_PREVIOUS_SESSIONS: usize = 8;

/// Most past host session ids `lane_sessions` and the record of a released lane keep, newest
/// first (SPEC-20261222-auditor-live-lanes REQ-5, REQ-21). An entry over [`MAX_ENTRY_BYTES`]
/// keeps fewer.
pub const MAX_LANE_SESSIONS: usize = 32;

/// One entry of the registry as written, with the keys `session-register --continue`,
/// `card adopt` and the auditor candidate rule read. The optional keys are read leniently: a key
/// of the wrong type reads as absent, so an entry an older build wrote and one a person edited
/// both read as "no proof".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEntry {
    pub name: String,
    pub instance: String,
    pub lease_until: i64,
    pub mode: Option<String>,
    /// The host session id of the registration (`session`).
    pub session: Option<String>,
    /// The canonical path of the git worktree the session registered from (`worktree`).
    pub worktree: Option<String>,
    /// The host session ids this lane name had before, newest first (`previous_sessions`).
    pub previous_sessions: Vec<String>,
    /// The host configuration folder the registering session resolved (`config_dir`).
    pub config_dir: Option<String>,
    /// The host session ids the lane name has had, newest first (`lane_sessions`).
    // @cc:careful only the author check of the auditor rule and the read-only signals of
    // `card orchestrate plan` read this list; `card adopt` and `--continue` take
    // `previous_sessions` as proof, and reading this one would widen it.
    pub lane_sessions: Vec<String>,
}

/// The strings of a JSON list; none for any other value.
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Every session `entry` knows its lane name by, newest first.
fn sessions_of(entry: &SessionEntry) -> impl Iterator<Item = String> + '_ {
    entry
        .session
        .iter()
        .chain(&entry.previous_sessions)
        .chain(&entry.lane_sessions)
        .cloned()
}

/// `ids` in the order given, once each and without `named`, cut to the newest
/// [`MAX_LANE_SESSIONS`].
fn newest_lane_sessions(ids: impl Iterator<Item = String>, named: Option<&str>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    ids.filter(|s| named != Some(s.as_str()) && seen.insert(s.clone()))
        .take(MAX_LANE_SESSIONS)
        .collect()
}

/// Drops the oldest ids of `lane_sessions` until the line of `object` fits the size a reader
/// accepts; the key goes with its last id.
fn fit_lane_sessions(object: &mut Value) {
    while format!("{object}\n").len() as u64 > MAX_ENTRY_BYTES {
        let Some(map) = object.as_object_mut() else {
            return;
        };
        let Some(ids) = map.get_mut("lane_sessions").and_then(Value::as_array_mut) else {
            return;
        };
        ids.pop();
        if ids.is_empty() {
            map.remove("lane_sessions");
        }
    }
}

/// Where the record of a released lane `name` is, beside the entries.
fn record_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.sessions"))
}

/// What is at the record path of a lane name.
enum Record {
    Missing,
    /// A record that was read and parsed.
    Ids(Vec<String>),
    /// A link, a special or oversized file, or a file that cannot be read or parsed. It is never
    /// followed, rewritten or removed (REQ-24).
    Unread,
    /// A folder is at the path, so no record can be written there.
    Folder,
}

fn read_record(dir: &Path, name: &str) -> Record {
    let path = record_path(dir, name);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Record::Missing,
        Err(_) => return Record::Unread,
        Ok(m) if m.is_dir() => return Record::Folder,
        Ok(m) if !m.file_type().is_file() || m.len() > MAX_ENTRY_BYTES => return Record::Unread,
        Ok(_) => {}
    }
    let parsed = fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    match parsed {
        Some(v)
            if v["schema_version"].as_u64() == Some(1)
                && v["name"].as_str() == Some(name)
                && v["lane_sessions"]
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_string)) =>
        {
            Record::Ids(strings(&v["lane_sessions"]))
        }
        _ => Record::Unread,
    }
}

/// The past sessions the record of `name` in the registry folder `dir` holds: none when there is
/// no record, `None` when what is there cannot be read or parsed (REQ-25). Reads only.
pub(crate) fn recorded_lane_sessions(dir: &Path, name: &str) -> Option<Vec<String>> {
    match read_record(dir, name) {
        Record::Missing => Some(Vec::new()),
        Record::Ids(ids) => Some(ids),
        Record::Unread | Record::Folder => None,
    }
}

/// Writes the sessions `entry` knows its lane by, the released one included, into the record of
/// `name`, ahead of what a record already holds (REQ-21). A record that cannot be read or parsed
/// stays as it is (REQ-24). `Err` when the record cannot be written (REQ-22).
// @cc:careful the text goes to a temporary file that is renamed onto the path, so nothing is ever
// written through a link; `release` calls this before it removes the entry.
fn keep_released_sessions(dir: &Path, name: &str, entry: &SessionEntry) -> Result<(), String> {
    if sessions_of(entry).next().is_none() {
        return Ok(());
    }
    let path = record_path(dir, name);
    let failed = |why: String| {
        format!(
            "session registry record {} write failed: {why}; the entry of `{name}` is left as it was",
            path.display()
        )
    };
    let older = match read_record(dir, name) {
        Record::Missing => Vec::new(),
        Record::Ids(ids) => ids,
        Record::Unread => return Ok(()),
        Record::Folder => return Err(failed("the path is a folder".into())),
    };
    let ids = newest_lane_sessions(sessions_of(entry).chain(older), None);
    let mut record = json!({"schema_version": 1, "name": name, "lane_sessions": ids});
    fit_lane_sessions(&mut record);
    let tmp = dir.join(format!("{name}.sessions.tmp-{}", std::process::id()));
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(format!("{record}\n").as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, &path));
    written.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        failed(e.to_string())
    })
}

/// The error of an entry file that cannot be trusted.
fn broken(file: &Path) -> String {
    format!(
        "session registry entry {} is invalid; remove it after checking that no session uses that name",
        file.display()
    )
}

/// The entry at `file` — see [`SessionEntry`] — or `None` when there is no such file. A
/// non-regular file, an oversized file or one that is not a well-formed entry is an error, never
/// treated as absent; the file name is not judged here. Unknown keys are ignored, so an entry with
/// `mode` is still schema 1.
fn parse_entry(file: &Path) -> Result<Option<SessionEntry>, String> {
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(broken(file)),
        Ok(m) if !m.file_type().is_file() || m.len() > MAX_ENTRY_BYTES => return Err(broken(file)),
        Ok(_) => {}
    }
    let text = fs::read_to_string(file).map_err(|_| broken(file))?;
    let v: Value = serde_json::from_str(&text).map_err(|_| broken(file))?;
    let instance = v["instance"].as_str().filter(|i| valid_instance(i));
    let lease = v["lease_until"].as_i64();
    match (
        v["schema_version"].as_u64(),
        v["name"].as_str(),
        instance,
        lease,
    ) {
        (Some(1), Some(n), Some(i), Some(l)) if valid_name(n) => Ok(Some(SessionEntry {
            name: n.to_string(),
            instance: i.to_string(),
            lease_until: l,
            mode: v["mode"].as_str().map(str::to_string),
            session: v["session"].as_str().map(str::to_string),
            worktree: v["worktree"].as_str().map(str::to_string),
            previous_sessions: strings(&v["previous_sessions"]),
            config_dir: v["config_dir"].as_str().map(str::to_string),
            lane_sessions: strings(&v["lane_sessions"]),
        })),
        _ => Err(broken(file)),
    }
}

/// The current entry of the file `name.json` — see [`SessionEntry`] — or `None` when there is
/// none. A non-regular file, an oversized file or one that is not a well-formed entry for `name`
/// is an error, never treated as absent.
fn read_full(file: &Path, name: &str) -> Result<Option<SessionEntry>, String> {
    match parse_entry(file)? {
        Some(e) if e.name != name => Err(broken(file)),
        other => Ok(other),
    }
}

/// The entry at `file` when the file name is one an entry may have: its `name` (the old form) or
/// its own `session` (the form keyed by the host session id). Any other pairing is an error, as
/// is anything [`parse_entry`] refuses; no file is `None`.
fn read_any(file: &Path) -> Result<Option<SessionEntry>, String> {
    let Some(entry) = parse_entry(file)? else {
        return Ok(None);
    };
    let stem = file.file_stem().and_then(|s| s.to_str());
    if stem == Some(entry.name.as_str()) || (stem.is_some() && entry.session.as_deref() == stem) {
        Ok(Some(entry))
    } else {
        Err(broken(file))
    }
}

/// An entry and the file it was read from.
struct Found {
    entry: SessionEntry,
    file: PathBuf,
}

/// Every entry that holds `name` in the registry folder `dir`, whatever its file form
/// (SPEC-20261125-session-registry-session-key REQ-5), in the order of the file names. The
/// candidates are `<name>.json` and every `*.json` whose file name is a well-formed host session
/// id; the files of other lanes are not read. Each candidate is read strictly: a symlink, a
/// non-regular, oversized or malformed file, or an entry whose file name is neither its name nor
/// its session fails the lookup with the file named, so a name never reads as free because of an
/// entry that could not be read. A missing folder has none; nothing is created.
fn scan_by_name(dir: &Path, name: &str) -> Result<Vec<Found>, String> {
    let mut out = Vec::new();
    let own = dir.join(format!("{name}.json"));
    refuse_symlink(&own)?;
    if let Some(entry) = read_any(&own)? {
        if entry.name == name {
            out.push(Found { entry, file: own });
        }
    }
    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    };
    let mut files: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|x| x.to_str()) == Some("json")
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s != name && crate::session_current::well_formed(s))
        })
        .collect();
    files.sort();
    for file in files {
        refuse_symlink(&file)?;
        if let Some(entry) = read_any(&file)? {
            if entry.name == name {
                out.push(Found { entry, file });
            }
        }
    }
    Ok(out)
}

/// The entry of `found` that holds the name at `now`: a live one carrying `instance` when it is
/// given, else the one with the longest lease (a live one when any is live).
fn holder<'a>(found: &'a [Found], now: i64, instance: Option<&str>) -> Option<&'a Found> {
    instance
        .and_then(|i| {
            found
                .iter()
                .find(|f| f.entry.lease_until > now && f.entry.instance == i)
        })
        .or_else(|| found.iter().max_by_key(|f| f.entry.lease_until))
}

/// The files of `dir` whose entry, in either file form, has the host session id `session`. Lenient
/// on purpose: what cannot be read as an entry (a link, an oversized or malformed file, a file
/// name that is not its entry's) is skipped, so the caller never removes a file it could not read.
fn files_of_session(dir: &Path, session: &str) -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().and_then(|x| x.to_str()) == Some("json")
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(valid_name)
        })
        .filter(|p| matches!(read_any(p), Ok(Some(e)) if e.session.as_deref() == Some(session)))
        .collect();
    out.sort();
    out
}

/// The path of the entry file that holds `name` in the registry folder `dir`, whichever form it
/// is in; `None` when no entry names it. With several entries for one name (made by hand) the
/// one with the longest lease. Read only; an entry that cannot be read is an error. A fixture
/// that must reach the file of an entry through the lane name uses this.
pub fn entry_file(dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    if !valid_name(name) {
        return Ok(None);
    }
    let found = scan_by_name(dir, name)?;
    Ok(holder(&found, 0, None).map(|f| f.file.clone()))
}

/// Every entry of the clone `project` belongs to, read without a lock or a write. Unlike the
/// lenient scans above, anything that cannot be read is an error that names it — a symlinked
/// folder or entry, a non-regular or oversized file, a malformed entry — because the caller
/// (`card adopt`, REQ-10) must tell "no entry names this session" from "an entry could not be
/// read". A folder that does not exist yet holds no entry. Entries of both file forms are read
/// (a file named by its entry's `name` or by its own `session`) and listed by name; two entries
/// that name one lane are both listed.
pub fn session_entries(project: &Path) -> Result<Vec<SessionEntry>, String> {
    let dir = registry_dir_unlinked(project)?;
    session_entries_in(&dir)
}

/// [`session_entries`] for a registry folder already found and link-checked.
fn session_entries_in(dir: &Path) -> Result<Vec<SessionEntry>, String> {
    match fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return Err(format!(
                "session registry {} is not a folder",
                dir.display()
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    }
    let read = fs::read_dir(dir)
        .map_err(|e| format!("session registry {} cannot be read: {e}", dir.display()))?;
    let mut files = Vec::new();
    for item in read {
        let item =
            item.map_err(|e| format!("session registry {} cannot be read: {e}", dir.display()))?;
        files.push(item.path());
    }
    // File order first, so two entries of one name always come out in the same order.
    files.sort();
    let mut out = Vec::new();
    for path in files {
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        if !path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(valid_name)
        {
            continue;
        }
        if let Some(entry) = read_any(&path)? {
            out.push(entry);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The lane name whose registry entry names the host session id `session` — the entry whose
/// `session` (or one of its `previous_sessions`) records it (SPEC-20261210-lane-start-many-ended-holders
/// REQ-2). `Ok(None)` when no entry names it; `Err` when the registry cannot be read, so the
/// caller keeps today's refusal instead of guessing a name. Reads only.
pub fn name_of_session(project: &Path, session: &str) -> Result<Option<String>, String> {
    Ok(session_entries(project)?.into_iter().find_map(|entry| {
        let names_it = entry.session.as_deref() == Some(session)
            || entry.previous_sessions.iter().any(|s| s == session);
        names_it.then_some(entry.name)
    }))
}

/// What a reader of the whole registry folder finds
/// (SPEC-20261125-wip-limit-live-lock-lanes REQ-1, REQ-5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RegistryScan {
    /// Every entry that could be read, its lease running or ended.
    pub entries: Vec<SessionEntry>,
    /// The names whose `.live` lock is held by a launcher.
    pub locked: std::collections::BTreeSet<String>,
    /// The names whose entry or lock could not be read; each is left out, never an error.
    pub unreadable: std::collections::BTreeSet<String>,
}

/// Scans the registry folder of the clone `project` belongs to without a lock or a write. Unlike
/// [`session_entries`], one entry or lock that cannot be read leaves only its name out
/// (`unreadable`). `Ok(None)` when no registry exists to read: the folder is not a git clone, or
/// the clone has no sessions folder yet. An error when the folder is there and cannot be read as a
/// whole (a link anywhere below the common dir, a file instead of a folder, no permission): the
/// caller must tell that from "no session".
pub fn scan_registry(project: &Path) -> Result<Option<RegistryScan>, String> {
    let identity = crate::identity::identity_in(project, None)
        .map_err(|e| format!("session registry: {e}"))?;
    if identity["identity_status"].as_str() != Some("ok") {
        return Ok(None);
    }
    let dir = registry_dir_unlinked(project)?;
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return Err(format!(
                "session registry {} is not a folder",
                dir.display()
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    }
    let read = fs::read_dir(&dir)
        .map_err(|e| format!("session registry {} cannot be read: {e}", dir.display()))?;
    let mut scan = RegistryScan::default();
    for item in read {
        // A file name the folder listing cannot give is one broken file, not a broken folder.
        let Ok(item) = item else { continue };
        let path = item.path();
        let Some(stem) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| valid_name(s))
        else {
            continue;
        };
        match path.extension().and_then(|x| x.to_str()) {
            Some("json") => match read_any(&path) {
                Ok(Some(entry)) => scan.entries.push(entry),
                Ok(None) => {}
                Err(_) => {
                    scan.unreadable.insert(stem.to_string());
                }
            },
            Some("live") => match crate::session::live_lock_held(&path) {
                Ok(true) => {
                    scan.locked.insert(stem.to_string());
                }
                Ok(false) => {}
                Err(_) => {
                    scan.unreadable.insert(stem.to_string());
                }
            },
            _ => {}
        }
    }
    scan.entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Some(scan))
}

/// The canonical path of the git worktree that holds the running folder (`git rev-parse
/// --show-toplevel`, resolved), or `None` outside a git worktree or when git cannot answer. This
/// is the "running worktree" of `session-register` and `card adopt`; nothing is written.
pub fn running_worktree() -> Option<String> {
    let cwd = std::env::current_dir().ok()?;
    worktree_of(&cwd)
}

/// [`running_worktree`] for the folder `dir`.
pub fn worktree_of(dir: &Path) -> Option<String> {
    let id = crate::identity::identity_in(dir, None).ok()?;
    if id["identity_status"].as_str() != Some("ok") {
        return None;
    }
    id["work_tree"].as_str().map(str::to_string)
}

/// This session's own host session id, as `session-current` resolves it from the environment.
pub fn running_session() -> Option<String> {
    own_session_id()
}

/// The session modes an entry may carry (#2928, decision D1 = (A)).
pub const MODES: &[&str] = &["leader", "agent"];

/// BOARD 03 (가), SPEC-20261120-launcher-liveness REQ-2: the three answers of the liveness
/// lookup.
#[derive(Debug, PartialEq, Eq)]
pub enum Liveness {
    Alive,
    LauncherExited,
    Unknown,
}

/// This session's own host id, as `session-current` resolves it (the environment only);
/// `None` when the host gives none.
fn own_session_id() -> Option<String> {
    crate::session_current::resolve(|name| std::env::var(name).ok())["source_session_id"]
        .as_str()
        .map(str::to_string)
}

/// REQ-2·REQ-3: the liveness of a session id — the name whose entry registers the id, then
/// that name's `.live` lock in the sessions folder. Reads only: no file is created, changed
/// or removed (a missing `.live` file answers `LauncherExited` without being created); an
/// entry the scan cannot read is skipped, never an error. Several names may carry one session
/// id: the longest lease answers. The answer leans on the lock, not on the registry lease
/// (design 5.2, 6.2).
pub fn liveness_of_session(project: &Path, session: &str) -> (Liveness, Value) {
    if !crate::session_current::well_formed(session) {
        return (
            Liveness::Unknown,
            json!({"reason": "the session id is not well formed"}),
        );
    }
    let Some(name) = registered_name_of(project, session) else {
        return (
            Liveness::Unknown,
            json!({"reason": "no registry entry names this session id (a symlinked or unreadable sessions folder reads as this too, R-N4)"}),
        );
    };
    let Ok(dir) = registry_dir(project) else {
        return (
            Liveness::Unknown,
            json!({"name": name, "reason": "the sessions folder cannot be resolved (a symlinked folder reads as unknown, never alive)"}),
        );
    };
    let lock = dir.join(format!("{name}.live"));
    match crate::session::live_lock_held(&lock) {
        Ok(true) => (
            Liveness::Alive,
            json!({"name": name, "lock": lock.to_string_lossy()}),
        ),
        Ok(false) => (
            Liveness::LauncherExited,
            json!({"name": name, "lock": lock.to_string_lossy()}),
        ),
        Err(reason) => (Liveness::Unknown, json!({"name": name, "reason": reason})),
    }
}

/// The name of the entry that carries `session`, longest lease first; `None` when no readable
/// entry names it (the name's entry now names another session id, so the old id is gone).
/// The scan is read-only and refuses every unsafe shape it meets: a symlinked folder (N5 of
/// the audit — the link must not leave the clone), a symlinked or non-regular entry, an entry
/// over the size bound, a path the clone does not own.
fn registered_name_of(project: &Path, session: &str) -> Option<String> {
    registered_entry_of(project, session).map(|(_, name)| name)
}

/// What the early reclaim needs on top of [`liveness_of_session`]: a missing `.live` file
/// answers `LauncherExited` there (a session registered with `session-register` alone never had
/// one), so a proof that a session is gone also needs the file and the end of the registry
/// lease (SPEC-20261120-reclaim-dead-holder REQ-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherTrace {
    /// The name whose entry registers the session id.
    pub name: String,
    /// The `lease_until` of that entry, as stored.
    pub lease_until: i64,
    /// Whether `<name>.live` exists as a regular file in the sessions folder.
    pub live_file: bool,
}

/// The entry that registers `session` and whether its `.live` file exists. Reads only; `Err`
/// names what could not be read, and no entry for the session is an `Err` too, never a trace.
pub fn launcher_trace_of_session(project: &Path, session: &str) -> Result<LauncherTrace, String> {
    let Some((lease_until, name)) = registered_entry_of(project, session) else {
        return Err("no registry entry names this session id".to_string());
    };
    let dir = registry_dir(project)?;
    let live_file = match fs::symlink_metadata(dir.join(format!("{name}.live"))) {
        Ok(meta) => meta.file_type().is_file(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => {
            return Err(format!(
                "the launcher lock file of {name} cannot be read: {e}"
            ))
        }
    };
    Ok(LauncherTrace {
        name,
        lease_until,
        live_file,
    })
}

/// Whether a registry entry that names `session` as its own session id still runs at ledger-clock
/// second `now`: its registry lease has not ended, or the lock of its launcher is held. The text
/// says which. An entry of another session that only lists `session` as a previous one is not an
/// entry of it, and neither is no entry at all: both answer `None`. Reads only.
pub fn running_entry_of_session(project: &Path, session: &str, now: i64) -> Option<String> {
    let trace = launcher_trace_of_session(project, session).ok()?;
    if trace.lease_until > now {
        return Some(format!(
            "the registry lease of the holder session {} has not ended ({} s left)",
            trace.name,
            trace.lease_until - now
        ));
    }
    match liveness_of_session(project, session).0 {
        Liveness::LauncherExited => None,
        // A lock that is held, or one that cannot be read, never lets the entry pass as ended.
        Liveness::Alive | Liveness::Unknown => Some(format!(
            "the launcher of the holder session {} is running or cannot be read",
            trace.name
        )),
    }
}

/// [`registered_name_of`] with the lease of the entry it picked.
fn registered_entry_of(project: &Path, session: &str) -> Option<(i64, String)> {
    // N5: the unlinked check walks the path below the clone and refuses a link at any step,
    // so a symlinked sessions folder can never send the scan outside the clone.
    let dir = registry_dir_unlinked(project).ok()?;
    if fs::symlink_metadata(&dir)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(true)
    {
        return None;
    }
    let mut best: Option<(i64, String)> = None;
    for e in fs::read_dir(&dir).ok()?.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_ENTRY_BYTES {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if v["session"].as_str() != Some(session) {
            continue;
        }
        let Some(name) = v["name"].as_str().map(str::to_string) else {
            continue;
        };
        // R-N3 of the audit: the name in the entry is what the lock lookup will join with, so
        // it must pass the registry's own name rules and match the file it was read from —
        // an entry written under another name (or one that spells a path, `../../outside`)
        // is skipped, never trusted. The file is named by the entry's name (old form) or by
        // the session id the lookup asks for (the form keyed by the host session id).
        if !valid_name(&name) {
            continue;
        }
        let file_stem = path.file_stem().and_then(|s| s.to_str());
        if file_stem != Some(name.as_str()) && file_stem != Some(session) {
            continue;
        }
        let lease = v["lease_until"].as_i64().unwrap_or(0);
        if best.as_ref().is_none_or(|(l, _)| lease >= *l) {
            best = Some((lease, name));
        }
    }
    best
}

/// An entry's `mode` when it is exactly `leader` or `agent`; any other text — a made-up word,
/// another case, escape bytes — is no mode at all, so it is never shown or trusted.
fn accepted_mode(raw: Option<&str>) -> Option<&'static str> {
    match raw {
        Some("leader") => Some("leader"),
        Some("agent") => Some("agent"),
        _ => None,
    }
}

/// The name text is not echoed: a refused name could carry words that change the error kind.
fn check_name(name: &str) -> Result<(), String> {
    if valid_name(name) {
        Ok(())
    } else {
        Err(format!(
            "session name is invalid: use 1 to {MAX_NAME_LEN} of A-Z a-z 0-9 . _ -, starting with a letter or digit"
        ))
    }
}

/// The registry folder and the held exclusive lock.
fn open_locked(project: &Path) -> Result<(PathBuf, fs::File), String> {
    open_locked_in(registry_dir(project)?)
}

/// [`open_locked`] for a registry folder already found.
fn open_locked_in(dir: PathBuf) -> Result<(PathBuf, fs::File), String> {
    refuse_symlink(&dir)?;
    fs::create_dir_all(&dir)
        .map_err(|e| format!("session registry {} write failed: {e}", dir.display()))?;
    let lock_path = dir.join("registry.lock");
    refuse_symlink(&lock_path)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .and_then(|f| f.lock().map(|()| f))
        .map_err(|_| format!("session registry lock {} unavailable", lock_path.display()))?;
    Ok((dir, lock))
}

/// The mode a live entry records for `name` in the clone whose git common dir is `common`
/// (#2928, decision D1 = (A)): `Some("leader")` or `Some("agent")` only when the entry is for
/// exactly this name (in either file form), its lease runs past `now`, and its `mode` is exactly
/// one of the two. Read-only for the statusline: no lock, no folder created; an unsafe name, a
/// symlinked folder or entry, an oversized or malformed entry — anything unreadable — is `None`.
pub fn mode_of(common: &Path, name: &str, now: i64) -> Option<&'static str> {
    if !valid_name(name) {
        return None;
    }
    let dir = crate::clone_root::path(common).join("sessions");
    refuse_symlink(&dir).ok()?;
    let found = scan_by_name(&dir, name).ok()?;
    let held = holder(&found, now, None)?;
    if held.entry.lease_until > now {
        accepted_mode(held.entry.mode.as_deref())
    } else {
        None
    }
}

/// The numbers `n` of the `agent-<n>.json` entries in the registry folder `dir` whose lease
/// still runs past `now` (`lease_until > now`; an entry that ends exactly at `now` is over).
/// The launcher's `agent-N` numbering (#2971) that read it retired with `-l|-a`. Read only: no
/// lock, no write and no folder created; a missing folder has no entries. Files that are not
/// `agent-<n>.json` are ignored,
/// but an entry that is one and is a symlink, not a regular file, oversized or malformed is an
/// error, never "absent" (see [`read_entry`]). The caller has refused a symlinked `dir`.
pub fn live_agent_numbers(dir: &Path, now: i64) -> Result<Vec<u64>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    };
    let mut live = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("session registry {} cannot be read: {e}", dir.display()))?;
        let file_name = entry.file_name();
        let Some(n) = file_name
            .to_str()
            .and_then(|f| crate::session::agent_number_of(f, ".json"))
        else {
            continue;
        };
        let name = format!("agent-{n}");
        if let Some((_, lease, _)) = read_entry(&entry.path(), &name)? {
            if lease > now {
                live.push(n);
            }
        }
    }
    Ok(live)
}

/// How many sessions of this clone are alive at `now` in the registry folder `dir` (#2871 U3c,
/// leader decision 6886405676): every entry file, of either form, whose lease runs past `now`
/// (counted by the name inside the entry), and every
/// `agent-<n>` whose launcher holds the `.live` lock, each session counted once. This is the
/// liveness [`live_agent_numbers`] and the launcher already use, for every name instead of the
/// `agent-<n>` ones. Read only: no lock is kept, nothing is created, and a missing folder has no
/// session. A symlinked folder, an entry that is a link, not a regular file, oversized or
/// malformed, and a `.live` file that cannot be probed are errors, never "absent": the caller
/// that must not move state under a running session fails closed on them.
pub fn live_session_count(dir: &Path, now: i64) -> Result<usize, String> {
    refuse_symlink(dir)?;
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    };
    let mut live = std::collections::BTreeSet::new();
    for entry in entries {
        let entry =
            entry.map_err(|e| format!("session registry {} cannot be read: {e}", dir.display()))?;
        let file_name = entry.file_name();
        let Some(file) = file_name.to_str() else {
            continue;
        };
        if let Some(n) = crate::session::agent_number_of(file, ".live") {
            if crate::session::live_lock_held(&entry.path())? {
                live.insert(format!("agent-{n}"));
            }
        } else if file.strip_suffix(".json").is_some_and(valid_name) {
            // Either file form; the lane is counted by the name inside the entry, so a lane
            // with two entry files is one session.
            if let Some(held) = read_any(&entry.path())? {
                if held.lease_until > now {
                    live.insert(held.name);
                }
            }
        }
    }
    Ok(live.len())
}

/// Who may release on a lane's behalf (#2902 O3a): only the leader, which passes the instance
/// it read with `show`.
pub const RELEASED_BY: &[&str] = &["leader"];

/// The live holder of `name`, read without writing anything (#2902 O3a): `held` with its
/// `instance` and `lease_until`, or `free` when there is no entry or its lease has ended. No
/// lock is taken and no folder is created; a leader passes the instance to `release` with
/// `by = Some("leader")`, which compares it again under the lock.
pub fn show(project: &Path, name: &str, now: i64) -> Result<Value, String> {
    check_name(name)?;
    let dir = registry_dir(project)?;
    refuse_symlink(&dir)?;
    let found = scan_by_name(&dir, name)?;
    Ok(match holder(&found, now, None).map(|f| &f.entry) {
        Some(held) if held.lease_until > now => {
            let mut out = json!({
                "status": "held",
                "name": name,
                "instance": held.instance,
                "lease_until": crate::forge::policy::format_utc(held.lease_until),
            });
            // #2928: only an accepted mode is shown; an entry without one keeps the output.
            if let Some(m) = accepted_mode(held.mode.as_deref()) {
                out["mode"] = json!(m);
            }
            // SPEC-20261123-leader-registration-lease REQ-5: the host session id a lane reads to
            // reach the window; shown only in the shape a host id has, like `mode` above.
            if let Some(s) = held
                .session
                .as_deref()
                .filter(|s| crate::session_current::well_formed(s))
            {
                out["session"] = json!(s);
            }
            out
        }
        _ => json!({"status": "free", "name": name}),
    })
}

/// The whole registry of this clone, read without writing anything (C-314): every entry that could
/// be read, by name, with `held` (its lease runs) or `ended`, its mode and host session id as
/// `show` gives them, and whether a launcher holds the name's `.live` lock; the names whose entry or
/// lock could not be read come under `unreadable`. The `instance` is never printed: it is the key
/// that releases a name, and only `show` hands it out, for one name. No folder is made and no lock
/// is taken; a clone with no registry lists no entry.
pub fn list(project: &Path, now: i64) -> Result<Value, String> {
    let scan = scan_registry(project)?.unwrap_or_default();
    let entries: Vec<Value> = scan
        .entries
        .iter()
        .map(|e| {
            let mut row = json!({
                "name": e.name,
                "status": if e.lease_until > now { "held" } else { "ended" },
                "lease_until": crate::forge::policy::format_utc(e.lease_until),
                "live_lock": scan.locked.contains(&e.name),
            });
            if let Some(m) = accepted_mode(e.mode.as_deref()) {
                row["mode"] = json!(m);
            }
            if let Some(s) = e
                .session
                .as_deref()
                .filter(|s| crate::session_current::well_formed(s))
            {
                row["session"] = json!(s);
            }
            row
        })
        .collect();
    Ok(json!({
        "action": "session.list",
        "count": entries.len(),
        "entries": entries,
        "unreadable": scan.unreadable,
        "writes": false,
    }))
}

/// SPEC-20261125-session-names-project-prefix REQ-7, REQ-8: whether the session name `name` is a
/// lane of this clone's registry, answered before the leader sends it a message. `lane` only when
/// the name's `.live` lock is held (`basis` `live_lock`) or its registry entry has a running lease
/// (`registry_lease`); every other case, an unreadable entry and a linked sessions folder
/// included, is `not_lane` with the reason, never `lane`. Reads only: no folder, lock or entry is
/// made or changed.
pub fn lane_check(project: &Path, name: &str, now: i64) -> Value {
    let not_lane = |reason: String| json!({"status": "not_lane", "name": name, "reason": reason});
    if !valid_name(name) {
        return not_lane("the name is not a session name (1 to 64 of A-Z a-z 0-9 . _ -)".into());
    }
    let dir = match registry_dir_unlinked(project) {
        Ok(dir) => dir,
        Err(e) => return not_lane(e),
    };
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return not_lane(format!("{} is not a folder", dir.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return not_lane(
                "this clone has no session registry folder: no session was ever started with a name or registered here".into(),
            )
        }
        Err(e) => return not_lane(format!("session registry folder cannot be read: {e}")),
    }
    // SPEC-20261209-lane-name-resume REQ-8: a lane whose entry was written from another
    // configuration folder than the caller's cannot be reached by cross-session messages, so
    // the answer names the mismatch and one line says so — on the `live_lock` lanes as much
    // as on the `registry_lease` ones. An entry recorded without a folder (written before
    // REQ-7), an unreadable one and an unresolvable caller warn nothing.
    let attach_mismatch = |mut answer: Value| -> Value {
        if answer["status"] == "lane" {
            match (entry_config_dir_of(&dir, name), caller_config_dir()) {
                (Some(recorded), Some(caller)) if recorded != caller => {
                    eprintln!(
                        "moai: {name} is registered from another config folder ({recorded}); 메시지가 닿지 않아요"
                    );
                    answer["config_dir_mismatch"] =
                        json!({ "recorded": recorded, "caller": caller });
                }
                _ => {}
            }
        }
        answer
    };
    // SPEC-20261214-lane-evict-detect REQ-1 to REQ-7: a lane carries `host_session`, whether the
    // host's own session folder lists a running process of the session its entry records. The
    // folder is the one the entry recorded, else the caller's. `absent` also carries `hint` and
    // prints it; the status and basis of the answer are not touched.
    let attach_host = |mut answer: Value| -> Value {
        if answer["status"] == "lane" {
            let state = entry_session_of(&dir, name).map_or(
                crate::host_wake::HostSession::Unknown,
                |(session, recorded)| host_state_of(&session, recorded),
            );
            answer["host_session"] = json!(state.word());
            if state == crate::host_wake::HostSession::Absent {
                // The hint follows the project's `language.user_chat` (SPEC-20261221-host-procstart-forms
                // REQ-11, REQ-12): a code other than `ko` reads as English, no profile as Korean.
                let home = std::env::var_os("HOME").map(PathBuf::from);
                let english = crate::ui_text::profile_chat(project, home.as_deref())
                    .is_some_and(|code| code != "ko");
                let hint = if english {
                    format!(
                        "the registry lease of {name} is alive, but the host has no process for its session. Give that lane's window any input and it wakes up"
                    )
                } else {
                    format!(
                        "{name}의 레지스트리 임대는 살아 있지만 호스트에 그 세션의 프로세스가 없어요. 그 레인의 창에 아무 입력이나 주면 깨어나요"
                    )
                };
                eprintln!("moai: {hint}");
                answer["hint"] = json!(hint);
            }
        }
        answer
    };
    let lock_error = match crate::session::live_lock_held(&dir.join(format!("{name}.live"))) {
        Ok(true) => {
            return attach_host(attach_mismatch(
                json!({"status": "lane", "name": name, "basis": "live_lock"}),
            ))
        }
        Ok(false) => None,
        Err(e) => Some(e),
    };
    match is_live(&dir, name, now) {
        Ok(true) => attach_host(attach_mismatch(
            json!({"status": "lane", "name": name, "basis": "registry_lease"}),
        )),
        Ok(false) => not_lane(lock_error.unwrap_or_else(|| {
            "no live lock of this name is held and no registry entry of it has a running lease"
                .into()
        })),
        Err(e) => not_lane(e),
    }
}

/// The host session id and the recorded configuration folder of the entry of `name`, longest
/// lease first (the tie-break [`entry_config_dir_of`] uses). `None` when no readable entry of
/// the name records a session id (SPEC-20261214-lane-evict-detect REQ-2, REQ-5).
fn entry_session_of(dir: &Path, name: &str) -> Option<(String, Option<String>)> {
    let found = scan_by_name(dir, name).ok()?;
    let best = found
        .into_iter()
        .filter(|item| item.entry.session.is_some())
        .max_by_key(|item| item.entry.lease_until)?;
    let session = best.entry.session.clone()?;
    let recorded = recorded_config_dir(&best.file);
    Some((session, recorded))
}

/// The `config_dir` the entry file records (SPEC-20261209-lane-name-resume REQ-7), if any.
fn recorded_config_dir(file: &Path) -> Option<String> {
    fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v["config_dir"].as_str().map(str::to_string))
}

/// The caller's resolved configuration folder (`CLAUDE_CONFIG_DIR`, absolute), when this
/// process's environment resolves one (SPEC-20261209-lane-name-resume REQ-8).
fn caller_config_dir() -> Option<String> {
    let home = crate::home_workdir::home().ok()?;
    crate::host_home::resolve(crate::host_home::Host::Claude, &home)
        .ok()
        .map(|dir| dir.display().to_string())
}

/// What the host session folder says about `session`: the folder the entry recorded
/// (`recorded`), else the caller's own. `--lane-check` prints it as `host_session`, and
/// `--continue` reads it as the proof that a lane's window is gone
/// (SPEC-20261218-continue-keeps-mode REQ-4, REQ-5).
fn host_state_of(session: &str, recorded: Option<String>) -> crate::host_wake::HostSession {
    recorded
        .or_else(caller_config_dir)
        .map(std::path::PathBuf::from)
        .map_or(crate::host_wake::HostSession::Unknown, |folder| {
            crate::host_wake::host_session_state(&folder, session)
        })
}

/// The `config_dir` recorded in the entry of `name` (SPEC-20261209-lane-name-resume REQ-7),
/// longest lease first, the tie-break [`registered_entry_of`] uses. `None` when no readable
/// entry of the name carries a folder — an entry written before REQ-7 warns nothing (REQ-8).
fn entry_config_dir_of(dir: &Path, name: &str) -> Option<String> {
    let found = scan_by_name(dir, name).ok()?;
    let mut best: Option<(i64, String)> = None;
    for item in found {
        let Ok(text) = fs::read_to_string(&item.file) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let Some(recorded) = v["config_dir"].as_str() else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|(lease, _)| item.entry.lease_until > *lease)
        {
            best = Some((item.entry.lease_until, recorded.to_string()));
        }
    }
    best.map(|(_, recorded)| recorded)
}

/// Release `name` held by `instance` (before a lane's session is cleared), so the next
/// session may register it at once. Only the holding instance releases a live entry; an
/// entry whose lease has ended, or none, is `already_free`. `by` (`leader`, #2902 O3a) is
/// recorded as `released_by` on a release; the compare-and-delete is the same.
pub fn release(
    project: &Path,
    name: &str,
    instance: &str,
    by: Option<&str>,
    now: i64,
) -> Result<Value, String> {
    if let Some(b) = by {
        if !RELEASED_BY.contains(&b) {
            return Err("release --by is invalid: only `leader` is accepted".into());
        }
    }
    check_name(name)?;
    if !valid_instance(instance) {
        return Err(
            "instance must be 32 lowercase hex digits (as returned by a previous registration)"
                .into(),
        );
    }
    let (dir, lock) = open_locked(project)?;
    let found = scan_by_name(&dir, name)?;
    // Only an entry whose lease runs is held; the compare is against the live entry that carries
    // the instance, in whichever file it is.
    let live: Vec<&Found> = found.iter().filter(|f| f.entry.lease_until > now).collect();
    let status = if live.is_empty() {
        "already_free"
    } else if let Some(f) = live.iter().find(|f| f.entry.instance == instance) {
        // REQ-21, REQ-22: the past sessions are written before the entry goes, so a record that
        // cannot be written leaves the entry as it was.
        // @cc:careful every entry but a leader's: a renewal with `--instance` and no `--mode`
        // stores no mode, and that lane's history must outlive its release too.
        if accepted_mode(f.entry.mode.as_deref()) != Some("leader") {
            keep_released_sessions(&dir, name, &f.entry)?;
        }
        fs::remove_file(&f.file).map_err(|e| {
            format!(
                "session registry entry {} write failed: {e}",
                f.file.display()
            )
        })?;
        "released"
    } else {
        let lease = live
            .iter()
            .map(|f| f.entry.lease_until)
            .max()
            .unwrap_or(now);
        return Err(format!(
            "conflict in session registry: name `{name}` is held by another instance until {}; only that instance releases it",
            crate::forge::policy::format_utc(lease)
        ));
    };
    drop(lock);
    let mut out = json!({"status": status, "name": name});
    if let (Some(b), "released") = (by, status) {
        out["released_by"] = json!(b);
    }
    Ok(out)
}

/// Register `name` for `instance` (a fresh one when `None`) until `now + lease_secs`.
///
/// - No entry, or an entry whose lease has ended (`lease_until <= now`): `registered`, with
///   `previous` `none` or `expired`.
/// - A live entry with the same instance: `renewed` (`previous` `same_instance`).
/// - A live entry with another instance: refused as a conflict naming the lease end; the
///   other instance's id is not shown. The entry is found in either file form.
///
/// A renewal rewrites the entry in the file it is in; any other registration writes the file
/// named by the registering session's host session id (or by the name when it has none) and
/// removes the files it replaces: the other entries of the name and the session's other entries.
///
/// `mode` (#2928, `leader` or `agent`) is written into the entry and the result only when it is
/// given; every write replaces the whole entry, so a renew records the mode it is given.
pub fn register(
    project: &Path,
    name: &str,
    instance: Option<&str>,
    lease_secs: u64,
    mode: Option<&str>,
    now: i64,
) -> Result<Value, String> {
    register_with(project, name, instance, lease_secs, mode, now, false)
}

/// The file a leader registration leaves in the project's ledger folder under HOME, shared by
/// every clone of one profile id. A release does not remove it: `spec approve` reads it as
/// proof that the project has used a leader.
pub(crate) const LEADER_MARK_FILE: &str = "leader-registered";

/// Leaves [`LEADER_MARK_FILE`] for the project at `project`; a project with no profile id has
/// no folder to mark, and a mark that is already there is fine. A HOME the ledger does not
/// write into is not written into here either.
fn mark_leader_registered(project: &Path) -> Result<(), String> {
    let root = worktree_of(project).map_or_else(|| project.to_path_buf(), PathBuf::from);
    let Some(id) = crate::project_id::read(&root)? else {
        return Ok(());
    };
    let home = crate::ledger::command::resolve_home(None)?;
    crate::ledger::open::check_ready(&home, &id)?;
    crate::ledger::folders::create_chain(&home, &id)?;
    let mark = crate::ledger::location::project_dir(&home, &id)?.join(LEADER_MARK_FILE);
    match crate::apply::publish_exclusive(&mark, b"") {
        Err(e) if fs::symlink_metadata(&mark).is_err() => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// The worktrees that the `held` reservations of `sessions` record in the card ledger of the
/// project at `project`; none when the project has no ledger. `Err` when that cannot be told: a
/// profile that gives no project id, no HOME, or a ledger that is there and cannot be read.
/// Reads only.
fn held_worktrees(project: &Path, sessions: &[String]) -> Result<Vec<String>, String> {
    // The profile is at the top of the checkout, also when `project` is a folder inside it.
    let root = worktree_of(project).map_or_else(|| project.to_path_buf(), PathBuf::from);
    let Some(id) = crate::project_id::read(&root)? else {
        return Ok(Vec::new());
    };
    let home = crate::ledger::command::resolve_home(None)?;
    match crate::ledger::open_read_only(&home, &id) {
        Ok(ledger) => {
            crate::ledger::adopt::held_worktrees(ledger.conn(), sessions).map_err(|e| e.to_string())
        }
        Err(crate::ledger::LedgerError::Absent) => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// The names of the registry entries of the project at `project` whose session, or a listed
/// previous session, is the holder of a `held` reservation in the card ledger
/// (SPEC-20261206-lane-restart-takeover REQ-11). The launcher leaves these names out of its
/// random pick. `Err` names what could not be read, the session registry or the card ledger
/// (REQ-12). A registry with no entry needs no ledger, and a project without a ledger holds no
/// name; a folder outside a git repository has no registry, so it holds none. Reads only.
pub fn held_lane_names(project: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    if crate::session::agent_seq_dir(project).is_err() {
        return Ok(Default::default());
    }
    let entries = session_entries(project)?;
    if entries.is_empty() {
        return Ok(Default::default());
    }
    let root = worktree_of(project).map_or_else(|| project.to_path_buf(), PathBuf::from);
    let ledger = |why: String| format!("card ledger cannot be read: {why}");
    let Some(id) = crate::project_id::read(&root).map_err(ledger)? else {
        return Ok(Default::default());
    };
    let home = crate::ledger::command::resolve_home(None).map_err(ledger)?;
    let holders = match crate::ledger::open_read_only(&home, &id) {
        Ok(opened) => {
            crate::ledger::adopt::held_holders(opened.conn()).map_err(|e| ledger(e.to_string()))?
        }
        Err(crate::ledger::LedgerError::Absent) => return Ok(Default::default()),
        Err(e) => return Err(ledger(e.to_string())),
    };
    Ok(entries
        .into_iter()
        .filter(|e| {
            e.session
                .iter()
                .chain(&e.previous_sessions)
                .any(|s| holders.contains(s))
        })
        .map(|e| e.name)
        .collect())
}

/// The renewal of the `card land-batch` gate (C-739, SPEC-20261208-leader-lease-renew-same-session
/// REQ-1, REQ-2): the caller's session owns a leader entry whose lease may have quietly ended, and
/// this extends that entry's lease in place under the registry lock, so a coordination window
/// that sits past its lease keeps landing. The entry names the caller's session already, so this
/// is the registry's own maintenance write and no session proof is read again. Returns the name
/// of the entry that is live afterwards, or `None` when the session owns no leader entry (the
/// gate then refuses and names the register command). A live leader entry of another name is an
/// error: one coordination window is in charge at a time, and the ended entry stays ended.
pub fn renew_leader_lease(
    project: &Path,
    session: &str,
    now: i64,
) -> Result<Option<String>, String> {
    renew_leader_lease_in(registry_dir_unlinked(project)?, session, now)
}

/// [`renew_leader_lease`] for a reader that runs once per status line render
/// (SPEC-20261217-session-registry-cleanup REQ-4, REQ-5): the registry folder comes from the
/// files git keeps ([`common_dir_without_git`]), so the render starts no `git` of its own. A
/// folder that is not plainly the top of one clone, or any problem finding the registry,
/// renews nothing and says so with `Ok(None)`: the status line never waits on it.
pub fn renew_leader_lease_without_git(
    project: &Path,
    session: &str,
    now: i64,
) -> Result<Option<String>, String> {
    let Some(common) = common_dir_without_git(project) else {
        return Ok(None);
    };
    let dir = crate::clone_root::path(&common).join("sessions");
    renew_leader_lease_in(unlinked_below(&common, dir)?, session, now)
}

/// The git common dir of the clone whose work tree top is `top`, read from the files git itself
/// keeps (`.git` as a folder, or as a `gitdir:` file, and the `commondir` file of a linked
/// work tree) with no process started. `None` for anything that is not plainly one clone's work
/// tree top (a link, no `.git`, a `.git` folder with no `HEAD`, an unreadable or odd file): the
/// caller then does nothing or asks git.
fn common_dir_without_git(top: &Path) -> Option<PathBuf> {
    if !fs::symlink_metadata(top).ok()?.is_dir() {
        return None;
    }
    let dot_git = top.join(".git");
    let meta = fs::symlink_metadata(&dot_git).ok()?;
    let git_dir = if meta.is_dir() {
        dot_git
    } else if meta.is_file() && meta.len() <= 4096 {
        let text = fs::read_to_string(&dot_git).ok()?;
        let named = text.lines().next()?.strip_prefix("gitdir:")?.trim();
        if named.is_empty() {
            return None;
        }
        let named = Path::new(named);
        if named.is_absolute() {
            named.to_path_buf()
        } else {
            top.join(named)
        }
    } else {
        return None;
    };
    if !git_dir.join("HEAD").is_file() {
        return None;
    }
    let common = match fs::read_to_string(git_dir.join("commondir")) {
        Ok(text) => {
            let named = text.trim();
            if named.is_empty() {
                return None;
            }
            let named = Path::new(named);
            if named.is_absolute() {
                named.to_path_buf()
            } else {
                git_dir.join(named)
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => git_dir,
        Err(_) => return None,
    };
    crate::install::canonical_plain(&common).ok()
}

/// The renewal in the registry folder `dir`, already found and link-checked.
fn renew_leader_lease_in(dir: PathBuf, session: &str, now: i64) -> Result<Option<String>, String> {
    let owns = |e: &SessionEntry| {
        e.session.as_deref() == Some(session) && e.mode.as_deref() == Some("leader")
    };
    if !session_entries_in(&dir)?.iter().any(owns) {
        return Ok(None);
    }
    let (dir, lock) = open_locked_in(dir)?;
    let _held = lock;
    let entries = session_entries_in(&dir)?;
    let Some(own) = entries.iter().find(|e| owns(e)) else {
        return Ok(None);
    };
    if own.lease_until > now {
        return Ok(Some(own.name.clone()));
    }
    if let Some(other) = entries
        .iter()
        .find(|e| e.name != own.name && e.mode.as_deref() == Some("leader") && e.lease_until > now)
    {
        return Err(format!(
            "conflict in session registry: the leader entry `{}` is live until {}; one \
             coordination window registers as leader at a time",
            other.name,
            crate::forge::policy::format_utc(other.lease_until)
        ));
    }
    let found = scan_by_name(&dir, &own.name)?;
    let Some(item) = found.iter().find(|f| owns(&f.entry)) else {
        return Ok(None);
    };
    let mut renewed = json!({
        "schema_version": 1,
        "name": item.entry.name,
        "instance": item.entry.instance,
        "lease_until": now + DEFAULT_LEASE_SECS as i64,
        "registered_at": now,
        "mode": item.entry.mode,
        "session": item.entry.session,
    });
    if let Some(w) = &item.entry.worktree {
        renewed["worktree"] = json!(w);
    }
    if !item.entry.previous_sessions.is_empty() {
        renewed["previous_sessions"] = json!(item.entry.previous_sessions);
    }
    if !item.entry.lane_sessions.is_empty() {
        renewed["lane_sessions"] = json!(item.entry.lane_sessions);
    }
    refuse_symlink(&item.file)?;
    let mut tmp_name = item.file.clone().into_os_string();
    tmp_name.push(format!(".tmp-{}", std::process::id()));
    let tmp = PathBuf::from(tmp_name);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(format!("{renewed}\n").as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, &item.file));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "session registry entry {} write failed: {e}",
            item.file.display()
        ));
    }
    Ok(Some(own.name.clone()))
}

/// Every entry of the registry folder `dir` with the file it was read from, in the order of
/// the file names, both file forms. The strict reader [`session_entries`] walks the same
/// files and refuses the same shapes; this one keeps each path, so a writer that judges one
/// entry ([`rename_session`]) can name and replace the file it judged. A missing folder
/// holds no entry; an entry that cannot be read is an error that names the file, never a
/// silent skip.
fn session_files(dir: &Path) -> Result<Vec<Found>, String> {
    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    };
    let mut files = Vec::new();
    for item in read {
        let item =
            item.map_err(|e| format!("session registry {} cannot be read: {e}", dir.display()))?;
        files.push(item.path());
    }
    // File order first, so the pick below reads the same on every walk of one folder.
    files.sort();
    let mut out = Vec::new();
    for path in files {
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        if !path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(valid_name)
        {
            continue;
        }
        if let Some(entry) = read_any(&path)? {
            out.push(Found { entry, file: path });
        }
    }
    Ok(out)
}

/// The entry a rename of the conversation `session` writes, judged against `new_name`: the
/// entry whose `session` is the id — the pick the liveness lookup reads, the longest lease
/// when several carry it — or a refusal when none does, or when another entry of the folder,
/// live or ended in either file form, already holds `new_name`: a rename onto it would merge
/// two lanes. An entry that already records `new_name` is the answer too; the caller answers
/// `unchanged` for it.
fn pick_entry_to_rename<'a>(
    found: &'a [Found],
    session: &str,
    new_name: &str,
) -> Result<&'a Found, String> {
    let Some(picked) = found
        .iter()
        .filter(|f| f.entry.session.as_deref() == Some(session))
        .max_by_key(|f| f.entry.lease_until)
    else {
        return Err(format!("no registry entry names this session id {session}"));
    };
    if picked.entry.name != new_name {
        if let Some(other) = found.iter().find(|f| f.entry.name == new_name) {
            return Err(format!(
                "conflict in session registry: name `{new_name}` is already the name of another \
                 entry in this clone ({}); pick another name",
                other.file.display()
            ));
        }
    }
    Ok(picked)
}

/// Renames the registry entry that carries the host session id `session` to the valid name
/// `new_name` (SPEC-20261210-launcher-name-ownership REQ-10): the launcher's resume path
/// calls it when a resumed conversation is named with a `--name` different from the one its
/// entry records, so the lane keeps one entry, under the name it now runs under, for the
/// leader, the statusline and `--lane-check` to reach. Everything but the `name` value stays
/// as it was — the session id, the instance, the lease, the mode, the worktree, the previous
/// sessions and every key the schema does not name — and the card ledger is not read: the
/// reservation is the ownership, not the name (D-5 of the SPEC).
///
/// Refuses, with every entry left as it was, when `new_name` is not a valid session name,
/// when no entry carries `session`, or when another entry of this clone already holds
/// `new_name` (REQ-11). Renaming to the name the entry already records is a no-op that
/// answers `unchanged`. The same exclusive `registry.lock` discipline as the other writers:
/// the judgement is made before the lock is opened, so a refusal creates nothing, and made
/// again under it, so a state that moved in between refuses; the write goes through a
/// temporary file and a rename, and the file moves with the name when the entry is in the
/// old name-keyed form (`<name>.json`) — `read_any` accepts a file only under its entry's
/// name or its own session id, so a name-keyed file left behind would read as broken.
pub fn rename_session(project: &Path, session: &str, new_name: &str) -> Result<Value, String> {
    check_name(new_name)?;
    if !crate::session_current::well_formed(session) {
        return Err("the session id is not well formed".into());
    }
    // @cc:careful judged before the lock is opened, so a refusal leaves the registry exactly
    // as it was: open_locked creates the sessions folder and the lock file, and a rename of
    // nothing must not leave them behind.
    let dir = registry_dir_unlinked(project)?;
    let present = match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => true,
        Ok(_) => {
            return Err(format!(
                "session registry {} is not a folder",
                dir.display()
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => {
            return Err(format!(
                "session registry {} cannot be read: {e}",
                dir.display()
            ))
        }
    };
    let found = if present {
        session_files(&dir)?
    } else {
        Vec::new()
    };
    let picked = pick_entry_to_rename(&found, session, new_name)?;
    if picked.entry.name == new_name {
        return Ok(json!({
            "status": "unchanged",
            "name": new_name,
            "entry": picked.file.to_string_lossy(),
        }));
    }
    let (locked_dir, lock) = open_locked(project)?;
    // The same judgement again under the lock (the read-then-write discipline of the other
    // writers): the entry, its name and the new name may all have moved in between.
    let found = session_files(&locked_dir)?;
    let picked = pick_entry_to_rename(&found, session, new_name)?;
    if picked.entry.name == new_name {
        drop(lock);
        return Ok(json!({
            "status": "unchanged",
            "name": new_name,
            "entry": picked.file.to_string_lossy(),
        }));
    }
    // The renamed entry is the same object with only the name changed, so every key the
    // schema does not name (`config_dir`, `registered_at`) rides along unchanged.
    let mut raw: Value = {
        let text = fs::read_to_string(&picked.file).map_err(|_| broken(&picked.file))?;
        serde_json::from_str(&text).map_err(|_| broken(&picked.file))?
    };
    let old_name = picked.entry.name.clone();
    raw["name"] = json!(new_name);
    // A reader refuses an entry over the size bound, so one that would not be read back is
    // never written (the rule a registration keeps): the oldest past sessions go first.
    fit_lane_sessions(&mut raw);
    if format!("{raw}\n").len() as u64 > MAX_ENTRY_BYTES {
        return Err(format!(
            "session rename refused: the renamed entry of `{old_name}` would be over the registry's size limit"
        ));
    }
    // The file follows the name in the old name-keyed form; an entry keyed by its session id
    // (`<session>.json`, the form every registration writes today) keeps its file.
    let stem = picked.file.file_stem().and_then(|s| s.to_str());
    let target = if stem == Some(session) {
        picked.file.clone()
    } else {
        locked_dir.join(format!("{new_name}.json"))
    };
    refuse_symlink(&target)?;
    let mut tmp_name = target.clone().into_os_string();
    tmp_name.push(format!(".tmp-{}", std::process::id()));
    let tmp = PathBuf::from(tmp_name);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(format!("{raw}\n").as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, &target));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "session registry entry {} write failed: {e}",
            target.display()
        ));
    }
    // Written first, removed second (the order every registry write keeps): a failure here
    // leaves the renamed entry in place, and the error names the file that stayed.
    if target != picked.file {
        match fs::remove_file(&picked.file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "session registry entry {} removal failed: {e}",
                    picked.file.display()
                ))
            }
        }
    }
    drop(lock);
    Ok(json!({
        "status": "renamed",
        "from": old_name,
        "to": new_name,
        "entry": target.to_string_lossy(),
    }))
}

/// Whether `running` is a worktree that a `held` reservation of the entry's session or of a
/// listed previous session records (SPEC-20261206-lane-restart-takeover REQ-3). A ledger that
/// cannot be read records none, so the entry's own worktree decides alone (REQ-4).
fn reserved_by_the_lane(project: &Path, entry: &SessionEntry, running: &str) -> bool {
    let sessions: Vec<String> = entry
        .session
        .iter()
        .chain(&entry.previous_sessions)
        .cloned()
        .collect();
    held_worktrees(project, &sessions)
        .unwrap_or_default()
        .iter()
        .any(|w| resolves_to(w, running).unwrap_or(false))
}

/// Whether the worktree `recorded` (a path text a reservation or an entry stored) is the folder
/// `running` names, once `recorded` is resolved. `Err` when `recorded` cannot be resolved, so a
/// caller refuses it instead of reading it as another folder
/// (SPEC-20261221-adopt-windows-path REQ-3 to REQ-6).
pub(crate) fn resolves_to(recorded: &str, running: &str) -> std::io::Result<bool> {
    let real = crate::install::canonical_plain(Path::new(recorded))?;
    Ok(real
        .to_str()
        .is_some_and(|real| crate::identity::same_real_path(real, running)))
}

/// Refuses a write that would remove from the registry the id of another session whose `held`
/// reservation records a worktree that still exists, since `card adopt` knows the same lane by
/// that id (SPEC-20261206-lane-restart-takeover REQ-1), and a write that removes an id while
/// the ledger cannot be read (REQ-2). `written` is the entry to be written, `files` every file
/// it overwrites or replaces and `own` the running session. Reads only.
fn keep_card_evidence<'a>(
    project: &Path,
    written: &Value,
    own: Option<&str>,
    files: impl Iterator<Item = &'a PathBuf>,
) -> Result<(), String> {
    let stays: Vec<&str> = written["session"]
        .as_str()
        .into_iter()
        .chain(
            written["previous_sessions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        )
        .collect();
    let mut gone: Vec<String> = Vec::new();
    let mut lanes = std::collections::BTreeSet::new();
    for file in files {
        let Some(old) = read_any(file)? else {
            continue;
        };
        for id in old.session.iter().chain(&old.previous_sessions) {
            if own != Some(id.as_str()) && !stays.contains(&id.as_str()) {
                gone.push(id.clone());
                lanes.insert(old.name.clone());
            }
        }
    }
    if gone.is_empty() {
        return Ok(());
    }
    let lanes = lanes.into_iter().collect::<Vec<_>>().join("`, `");
    let mut held = held_worktrees(project, &gone).map_err(|why| {
        format!(
            "conflict in session registry: this registration would remove a session id from the entry of `{lanes}`, and whether that session still holds a card cannot be read: {why}. Repair what the message names, or take the entry over with `session-register --continue` under that name"
        )
    })?;
    // A worktree that is gone holds nothing to adopt; one that cannot be looked at may.
    held.retain(|w| Path::new(w).try_exists().unwrap_or(true));
    if held.is_empty() {
        return Ok(());
    }
    Err(format!(
        "conflict in session registry: this registration would remove from the entry of `{lanes}` the id of a session that still holds a card, and `card adopt` could then not take it over. Run `session-register --continue` under that name from the card's worktree instead: {}",
        held.join(", ")
    ))
}

/// The proofs `--continue` needs and the entry it replaces, as one refusal naming the first
/// missing proof (SPEC-20261123-lane-continues-card REQ-2). `own` is the running session's host
/// id and `worktree` the canonical worktree of the running folder; `reserved` says a held card
/// of the entry's lane is in that worktree, which then counts as the entry's own
/// (SPEC-20261206-lane-restart-takeover REQ-3). `now` judges the entry's lease
/// (SPEC-20261217-session-registry-cleanup REQ-9, D-4): an ended entry of mode `agent` — the
/// name and the project match, the session is gone — resumes from any worktree of this clone,
/// while a `leader` entry keeps today's condition even when ended, its name carrying the
/// `--by leader` authority no other worktree's session may take over (REQ-11).
///
/// SPEC-20261218-continue-keeps-mode: a `leader` entry whose lease has not ended is never
/// continued (REQ-1). `host` is what the host session folder says about the entry's session:
/// `absent` lets a live `agent` entry resume from any worktree too (REQ-4), `unknown` changes
/// nothing (REQ-5), and `listed` keeps even an ended `agent` entry to its worktree
/// (SPEC-20261222-auditor-live-lanes REQ-13).
fn continue_proof(
    current: &SessionEntry,
    own: Option<&str>,
    worktree: Option<&str>,
    reserved: bool,
    host: crate::host_wake::HostSession,
    now: i64,
) -> Result<(), String> {
    let refuse = |why: String| Err(format!("session-register --continue refused: {why}"));
    let Some(own) = own else {
        return refuse(
            "this session has no host session id, so there is nothing to continue as".into(),
        );
    };
    let Some(worktree) = worktree else {
        return refuse("the running folder is not inside a git worktree".into());
    };
    let name = &current.name;
    let Some(held) = current.session.as_deref() else {
        return refuse(format!("the entry of `{name}` names no host session id"));
    };
    if current.mode.as_deref() == Some("leader") && current.lease_until > now {
        return refuse(format!(
            "the entry of `{name}` is a live leader entry until {}; a leader entry is continued only after its lease has ended",
            crate::forge::policy::format_utc(current.lease_until)
        ));
    }
    let is_agent = current.mode.as_deref() == Some("agent");
    let listed = host == crate::host_wake::HostSession::Listed;
    let ended_agent = is_agent && current.lease_until <= now && !listed;
    let gone_agent = is_agent && host == crate::host_wake::HostSession::Absent;
    match current.worktree.as_deref() {
        _ if reserved => {}
        _ if ended_agent => {}
        _ if gone_agent => {}
        None => return refuse(format!("the entry of `{name}` records no worktree")),
        Some(w) if !crate::identity::same_real_path(w, worktree) => {
            return refuse(format!("the entry of `{name}` records another worktree"))
        }
        Some(_) => {}
    }
    if held == own {
        return refuse(format!(
            "the entry of `{name}` already names this session; renew it with --instance"
        ));
    }
    Ok(())
}

/// [`register`] with `continue_session`: when the entry of `name` names another host session in
/// the same worktree, the running session takes the entry over and keeps the replaced session id
/// first in `previous_sessions` (at most [`MAX_PREVIOUS_SESSIONS`], newest first); the answer
/// is `continued` with a fresh `instance`. Without a proof the call is refused and the entry is
/// left as it was; without an entry it is an ordinary registration
/// (SPEC-20261123-lane-continues-card REQ-1, REQ-2). Every registration records the canonical
/// worktree of the running folder (REQ-3).
///
/// A registration that continues nothing is refused when it would remove the id a held card is
/// adopted by, and a continuation or a renewal accepts a worktree of the lane's held cards
/// (SPEC-20261206-lane-restart-takeover REQ-1 to REQ-4).
pub fn register_with(
    project: &Path,
    name: &str,
    instance: Option<&str>,
    lease_secs: u64,
    mode: Option<&str>,
    now: i64,
    continue_session: bool,
) -> Result<Value, String> {
    if let Some(m) = mode {
        if !MODES.contains(&m) {
            return Err("session mode is invalid: only `leader` or `agent` is accepted".into());
        }
    }
    check_name(name)?;
    if continue_session && instance.is_some() {
        return Err(
            "session-register --continue refused: a continuation takes no --instance".into(),
        );
    }
    if !(MIN_LEASE_SECS..=MAX_LEASE_SECS).contains(&lease_secs) {
        return Err(format!(
            "lease must be {MIN_LEASE_SECS} to {MAX_LEASE_SECS} seconds, got {lease_secs}"
        ));
    }
    if let Some(i) = instance {
        if !valid_instance(i) {
            return Err(
                "instance must be 32 lowercase hex digits (as returned by a previous registration)"
                    .into(),
            );
        }
    }
    let own = own_session_id();
    let leader = mode == Some("leader");
    // SPEC-20261123-leader-registration-lease REQ-2: refused before the folder or the lock file
    // is created, so a refusal leaves the registry as it was.
    if leader {
        crate::leader_round::registration::require_session(own.as_deref())?;
    }
    let running_worktree = running_worktree();
    let (dir, lock) = open_locked(project)?;
    let found = scan_by_name(&dir, name)?;
    // C-739 (SPEC-20261208-leader-lease-renew-same-session REQ-5, REQ-6): a session that
    // registers the name its own live entry holds, with no instance of its own to give, renews
    // that entry. The host session id is the proof, so the entry is not "another instance"; the
    // live entry of another session keeps the name.
    let own_instance = (instance.is_none() && !continue_session)
        .then_some(own.as_deref())
        .flatten()
        .and_then(|me| {
            found
                .iter()
                .find(|f| f.entry.session.as_deref() == Some(me) && f.entry.lease_until > now)
        })
        .map(|f| f.entry.instance.clone());
    let instance = instance.or(own_instance.as_deref());
    // The entry that holds the name, in whichever file it is. Two live entries of one name exist
    // only by hand: it is a conflict unless every one carries the instance the caller gives.
    let held = holder(&found, now, instance);
    for other in &found {
        let is_held = held.is_some_and(|h| h.file == other.file);
        if !is_held
            && other.entry.lease_until > now
            && instance != Some(other.entry.instance.as_str())
        {
            return Err(format!(
                "conflict in session registry: name `{name}` is in use by another instance until {}; pick another name, or wait for that lease to end",
                crate::forge::policy::format_utc(other.entry.lease_until)
            ));
        }
    }
    let current = held.map(|h| h.entry.clone());
    // Whether the running folder is not the entry's worktree but one of the lane's held cards.
    let in_a_card_worktree = |cur: &SessionEntry| {
        running_worktree.as_deref().is_some_and(|w| {
            !cur.worktree
                .as_deref()
                .is_some_and(|stored| crate::identity::same_real_path(stored, w))
                && reserved_by_the_lane(project, cur, w)
        })
    };
    let previous = match (&current, instance) {
        (None, _) => "none",
        // The proofs are read under the registry lock; a lease that has ended does not matter
        // here, the entry names the session that held the name last.
        (Some(cur), None) if continue_session => {
            // What the host says about the session of an `agent` entry: `absent` lets it resume
            // from any worktree, `listed` keeps it to its own, `unknown` changes nothing.
            let host = match cur.session.as_deref() {
                Some(session) if cur.mode.as_deref() == Some("agent") => {
                    host_state_of(session, cur.config_dir.clone())
                }
                _ => crate::host_wake::HostSession::Unknown,
            };
            continue_proof(
                cur,
                own.as_deref(),
                running_worktree.as_deref(),
                in_a_card_worktree(cur),
                host,
                now,
            )?;
            // REQ-3: a continuation keeps the mode of the entry it takes over; another `--mode`
            // is no way to change it.
            if mode.is_some_and(|m| cur.mode.as_deref() != Some(m)) {
                return Err(format!(
                    "session-register --continue refused: the entry of `{name}` is of mode `{}`, and a continuation keeps it; drop --mode or give the entry's own",
                    cur.mode.as_deref().unwrap_or("none")
                ));
            }
            "other_session"
        }
        (Some(cur), _) if cur.lease_until <= now => "expired",
        (Some(cur), Some(mine)) if cur.instance == mine => "same_instance",
        (Some(cur), _) => {
            return Err(format!(
                "conflict in session registry: name `{name}` is in use by another instance until {}; pick another name, or wait for that lease to end",
                crate::forge::policy::format_utc(cur.lease_until)
            ))
        }
    };
    // REQ-3, REQ-4: one live leader entry at a time, renewed from its own host session. A live
    // leader entry answers to these rules whatever `--mode` the caller gives. A continuation
    // that takes a leader entry over writes a leader-mode entry too (REQ-10 keeps the mode,
    // SPEC-20261217-session-registry-cleanup), so it counts as a leader write here: refused
    // while a live leader entry of another name exists, the same conflict a leader registration
    // refuses (the security review of this SPEC, 2026-12-17).
    let leader_takeover = previous == "other_session"
        && current
            .as_ref()
            .is_some_and(|cur| cur.mode.as_deref() == Some("leader"));
    crate::leader_round::registration::check_leader_rules(
        project,
        name,
        current.as_ref(),
        previous,
        own.as_deref(),
        now,
        leader || leader_takeover,
    )?;
    let live_leader =
        crate::leader_round::registration::holds_live_leader(current.as_ref(), previous);
    // Test seam: widens the read-to-write window (at most 2 s) so the concurrency test can
    // show the lock is what keeps two registrations apart. Debug builds only: a release build
    // never reads the variable (SPEC-20261124-test-seams-release).
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var(TEST_HOLD_VAR)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        std::thread::sleep(std::time::Duration::from_millis(ms.min(2000)));
    }
    let instance = instance.map_or_else(new_instance, str::to_string);
    let lease_until = now + lease_secs as i64;
    let mut entry = json!({
        "schema_version": 1,
        "name": name,
        "instance": instance,
        "lease_until": lease_until,
        "registered_at": now,
    });
    // SPEC-20261209-lane-name-resume REQ-7: the caller's resolved configuration folder rides
    // along in every entry this call writes, so `--lane-check` can warn when the reader's
    // folder differs from the lane's and messages cannot reach it. A caller whose folder
    // cannot be resolved records none.
    if let Ok(home) = crate::home_workdir::home() {
        if let Ok(folder) = crate::host_home::resolve(crate::host_home::Host::Claude, &home) {
            entry["config_dir"] = json!(folder.display().to_string());
        }
    }
    // A renewal of a live leader entry keeps the mode when the caller gives none; a
    // continuation keeps the entry's mode too (SPEC-20261217-session-registry-cleanup REQ-10):
    // the resumed session works the lane it took over, not a nameless one.
    let carried_mode = mode
        .or(live_leader.then_some("leader"))
        .or_else(|| match previous {
            "other_session" => current.as_ref().and_then(|cur| cur.mode.as_deref()),
            _ => None,
        });
    if let Some(m) = &carried_mode {
        entry["mode"] = json!(m);
    }
    // BOARD 03 (가), SPEC-20261120-launcher-liveness REQ-1: the host session id rides along
    // as one more field under schema version 1 — an older binary that ignores unknown keys
    // still reads the entry — and a renewal by the same instance keeps the session id of the
    // entry, unless the lane's own restarted session proves it continues the lane (`follows`
    // below).
    let renewed = previous == "same_instance";
    // SPEC-20261213-lane-renewal-follows-host-session REQ-2, REQ-4 to REQ-6: a lane whose host
    // session id changed (a restart, a resume) renews with its instance from its own worktree.
    // With the proof `--continue` accepts (the caller has an id, differs from the entry's, and
    // runs in the entry's worktree or one of the lane's held cards) the entry follows to the
    // caller's id; any other renewal keeps the id it names. A leader entry never passes: the
    // leader rules above refuse a renewal by another session, and the proof refuses an entry that
    // names no session or names the caller's own (`tests/session_id_source.rs` pins both).
    let follows = renewed
        && current.as_ref().is_some_and(|cur| {
            continue_proof(
                cur,
                own.as_deref(),
                running_worktree.as_deref(),
                in_a_card_worktree(cur),
                crate::host_wake::HostSession::Unknown,
                now,
            )
            .is_ok()
        });
    // A leader entry written before the id was recorded gets the renewing session's id.
    let session = match (&current, renewed) {
        (Some(cur), true) if leader || live_leader => cur.session.clone().or_else(|| own.clone()),
        (Some(_), true) if follows => own.clone(),
        (Some(cur), true) => cur.session.clone(),
        _ => own.clone(),
    };
    if let Some(s) = session {
        entry["session"] = json!(s);
    }
    // SPEC-20261123-lane-continues-card REQ-3: the worktree the session registered from. A
    // renewal keeps the one the entry has, unless it runs in a worktree of the lane's held
    // cards (SPEC-20261206-lane-restart-takeover REQ-3); a folder outside git leaves the key
    // out.
    let keeps_its_worktree = renewed
        && current
            .as_ref()
            .is_some_and(|cur| cur.worktree.is_some() && !in_a_card_worktree(cur));
    let worktree = match &current {
        Some(cur) if keeps_its_worktree => cur.worktree.clone(),
        _ => running_worktree,
    };
    if let Some(w) = &worktree {
        entry["worktree"] = json!(w);
    }
    // The ids this lane name had before: a continuation puts the replaced session first, a
    // renewal and a registration by the session the entry names keep the list, any other
    // registration starts a new one.
    let mut previous_sessions: Vec<String> = Vec::new();
    if let Some(cur) = &current {
        if previous == "other_session" || follows {
            previous_sessions.extend(cur.session.clone());
            previous_sessions.extend(cur.previous_sessions.iter().cloned());
        } else if renewed || (own.is_some() && cur.session == own) {
            previous_sessions.extend(cur.previous_sessions.iter().cloned());
        }
    }
    // The session the entry names now is not its own predecessor: an older session of the lane
    // that comes back after later /clears finds its own id in the list it inherited.
    let named_now = entry["session"].as_str().map(str::to_string);
    let mut seen = std::collections::HashSet::new();
    previous_sessions
        .retain(|s| named_now.as_deref() != Some(s.as_str()) && seen.insert(s.clone()));
    previous_sessions.truncate(MAX_PREVIOUS_SESSIONS);
    if !previous_sessions.is_empty() {
        entry["previous_sessions"] = json!(previous_sessions);
    }
    // REQ-5, REQ-23: every session the lane name has had, from each entry that holds the name
    // and from the record a release left, whatever kind of registration this is.
    let record = read_record(&dir, name);
    let recorded: &[String] = match &record {
        Record::Ids(ids) => ids,
        _ => &[],
    };
    let lane_sessions = newest_lane_sessions(
        current
            .iter()
            .chain(found.iter().map(|f| &f.entry))
            .flat_map(sessions_of)
            .chain(recorded.iter().cloned()),
        named_now.as_deref(),
    );
    if !lane_sessions.is_empty() {
        entry["lane_sessions"] = json!(lane_sessions);
    }
    // A reader refuses an entry over MAX_ENTRY_BYTES, so an entry that would not be read back
    // is never written: the oldest past sessions go first, then a continuation refuses and any
    // other registration leaves the worktree out.
    fit_lane_sessions(&mut entry);
    if format!("{entry}\n").len() as u64 > MAX_ENTRY_BYTES {
        if continue_session {
            return Err(
                "session-register --continue refused: the entry would be over the registry's size limit"
                    .into(),
            );
        }
        if let Some(object) = entry.as_object_mut() {
            object.remove("worktree");
        }
    }
    // SPEC-20261125-session-registry-session-key REQ-1: a renewal rewrites the entry in the file
    // it is in; every other registration writes the file named by the session's own id, or by
    // the name when the session has no usable id (`own` is well formed, so a `-` id is the one
    // shape `valid_name` still refuses).
    let key = own.as_deref().filter(|id| valid_name(id)).unwrap_or(name);
    // An entry that follows its lane to a new host id moves to the file of that id and the old
    // file is removed, as a continuation does: the readers accept a file named by the entry's
    // name or by its `session`, and `previous` stays the answer `renewed`.
    let file = match (renewed && !follows, held) {
        (true, Some(h)) => h.file.clone(),
        _ => dir.join(format!("{key}.json")),
    };
    refuse_symlink(&file)?;
    // The file may already exist: it is replaced only when it holds this name or is this
    // session's own entry; the entry of a lane that is named like a session id is not ours.
    let written_session = entry["session"].as_str().map(str::to_string);
    if let Some(at) = read_any(&file)? {
        let ours = found.iter().any(|f| f.file == file)
            || (written_session.is_some() && at.session == written_session);
        if !ours {
            return Err(format!(
                "conflict in session registry: the entry file {} holds the lane `{}`, which is not this session's; remove it after checking that no session uses that name",
                file.display(),
                at.name
            ));
        }
    }
    // The files this registration replaces, listed before the write: every other file that holds
    // the name (all are expired, carry this instance, or are the predecessor `--continue` takes
    // over) and every other file whose entry has the session being written, so one session keeps
    // one entry. A live entry of another session is in neither list.
    // @cc:careful the sweep by session skips a file it cannot read, never removes it, and a
    // session with no id sweeps nothing by session, so entries that name no session stay.
    let mut replaced: Vec<PathBuf> = found.iter().map(|f| f.file.clone()).collect();
    if let Some(s) = &written_session {
        replaced.extend(files_of_session(&dir, s));
    }
    replaced.retain(|f| *f != file);
    replaced.sort();
    replaced.dedup();
    // @cc:careful judged before the first write, so a refusal leaves every entry as it was; a
    // continuation keeps the ids in its own list and is not judged.
    if previous != "other_session" {
        let files = std::iter::once(&file).chain(&replaced);
        keep_card_evidence(project, &entry, own.as_deref(), files)?;
    }
    // REQ-23, REQ-24: a record that was read moves into the entry, so it goes once the entry is
    // written; one that could not be read stays as it is.
    if matches!(record, Record::Ids(_)) {
        replaced.push(record_path(&dir, name));
    }
    let mut tmp_name = file.clone().into_os_string();
    tmp_name.push(format!(".tmp-{}", std::process::id()));
    let tmp = PathBuf::from(tmp_name);
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .and_then(|mut f| {
            f.write_all(format!("{entry}\n").as_bytes())?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, &file));
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "session registry entry {} write failed: {e}",
            file.display()
        ));
    }
    // A mark that cannot be left never stops the registration; the answer says so.
    let unmarked = (entry["mode"] == "leader")
        .then(|| mark_leader_registered(project).err())
        .flatten();
    // Written first, removed second: a failure here leaves the new entry in place, and the error
    // names the file that stayed.
    for old in &replaced {
        match fs::remove_file(old) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "session registry entry {} removal failed: {e}",
                    old.display()
                ))
            }
        }
    }
    drop(lock);
    let mut out = json!({
        "status": match previous {
            "same_instance" => "renewed",
            "other_session" => "continued",
            _ => "registered",
        },
        "previous": previous,
        "name": name,
        "instance": instance,
        "lease_until": crate::forge::policy::format_utc(lease_until),
        "entry": file.to_string_lossy(),
    });
    if let Some(m) = &carried_mode {
        out["mode"] = json!(m);
    }
    if let Some(why) = unmarked {
        out["warning"] = json!(format!(
            "registered, but the lasting leader mark under HOME was not written: {why}"
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-20261124-identity-home-arg REQ-7: with a symlinked home state folder in the
    /// environment HOME the registry folder answers as it does with a sound HOME.
    #[cfg(unix)]
    #[test]
    fn home_arg_claim_group_lane_registry_registry_dir() {
        crate::identity::linked_home_test::run(
            module_path!(),
            "home_arg_claim_group_lane_registry_registry_dir",
            |f| {
                let dir = registry_dir(&f.project).unwrap();
                assert!(dir.ends_with("sessions"), "{}", dir.display());
            },
        );
    }

    /// REQ-7 for `worktree_of`: the folder's work tree is still found.
    #[cfg(unix)]
    #[test]
    fn home_arg_claim_group_lane_registry_worktree_of() {
        crate::identity::linked_home_test::run(
            module_path!(),
            "home_arg_claim_group_lane_registry_worktree_of",
            |f| {
                assert_eq!(
                    worktree_of(&f.project).as_deref(),
                    f.project.to_str(),
                    "the work tree of the project folder"
                );
            },
        );
    }

    #[test]
    fn names_are_file_safe() {
        for ok in [
            "agent-8",
            "a",
            "pr-1-hB",
            "agent_22.x",
            &"a".repeat(MAX_NAME_LEN),
        ] {
            assert!(valid_name(ok), "{ok}");
        }
        let long = "a".repeat(MAX_NAME_LEN + 1);
        for bad in [
            "",
            ".",
            "..",
            ".hidden",
            "-x",
            "a/b",
            "a b",
            "a\\b",
            "ä",
            long.as_str(),
        ] {
            assert!(!valid_name(bad), "{bad:?}");
        }
    }

    /// #2902 O3a: a release names only `leader` as `by`, refused before any path is read.
    #[test]
    fn release_by_accepts_only_leader() {
        let nowhere = Path::new("/nonexistent/moai-o3a");
        for by in ["other", "Leader", ""] {
            let e = release(nowhere, "agent-8", &"0".repeat(32), Some(by), 0).unwrap_err();
            assert!(e.contains("--by is invalid"), "{by:?}: {e}");
        }
        let e = release(nowhere, "agent-8", &"0".repeat(32), Some("leader"), 0).unwrap_err();
        assert!(!e.contains("--by"), "{e}");
    }

    /// #2928 S-2 (decision D1 = (A)): the statusline's leader reading is a live entry for exactly
    /// this name whose `mode` is exactly `leader` or `agent`. Everything else — an ended lease, an
    /// entry naming another lane, any other mode text, no entry, a symlink, an oversized file or an
    /// unsafe name — reads as no mode, and the read creates nothing.
    #[cfg(unix)]
    #[test]
    fn mode_of_reads_only_a_live_exact_leader_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let common = tmp.path();
        let sessions = crate::clone_root::path(common).join("sessions");
        let now = 1_000;
        let entry = |name: &str, lease: i64, mode: Option<&str>| {
            let mut v = json!({
                "schema_version": 1,
                "name": name,
                "instance": "1".repeat(32),
                "lease_until": lease,
                "registered_at": 0,
            });
            if let Some(m) = mode {
                v["mode"] = json!(m);
            }
            v.to_string()
        };
        let put = |file: &str, text: &str| fs::write(sessions.join(file), text).unwrap();

        assert_eq!(mode_of(common, "leader", now), None, "no registry folder");
        assert!(!sessions.exists(), "the read creates no folder");
        fs::create_dir_all(&sessions).unwrap();
        assert_eq!(mode_of(common, "leader", now), None, "no entry");

        put("leader.json", &entry("leader", now + 1, Some("leader")));
        assert_eq!(mode_of(common, "leader", now), Some("leader"), "live");
        put("leader.json", &entry("leader", now, Some("leader")));
        assert_eq!(mode_of(common, "leader", now), None, "the lease end second");
        put("leader.json", &entry("leader", now + 1, Some("agent")));
        assert_eq!(mode_of(common, "leader", now), Some("agent"));
        for other in ["boss", "Leader", "leader ", "", "\u{1b}]0;leader\u{7}"] {
            put("leader.json", &entry("leader", now + 1, Some(other)));
            assert_eq!(mode_of(common, "leader", now), None, "{other:?}");
        }
        put("leader.json", &entry("leader", now + 1, None));
        assert_eq!(mode_of(common, "leader", now), None, "no mode");
        put("leader.json", &entry("agent-3", now + 1, Some("leader")));
        assert_eq!(
            mode_of(common, "leader", now),
            None,
            "the entry names another lane"
        );

        // 4096 bytes are read; 4097 are refused.
        let padded = |len: usize| {
            let mut s = entry("leader", now + 1, Some("leader"));
            s.push_str(&" ".repeat(len - s.len()));
            s
        };
        put("leader.json", &padded(4096));
        assert_eq!(mode_of(common, "leader", now), Some("leader"), "4096 bytes");
        put("leader.json", &padded(4097));
        assert_eq!(mode_of(common, "leader", now), None, "4097 bytes");

        // A symlinked entry or registry folder is never followed.
        let real = tmp.path().join("real.json");
        fs::write(&real, entry("leader", now + 1, Some("leader"))).unwrap();
        fs::remove_file(sessions.join("leader.json")).unwrap();
        std::os::unix::fs::symlink(&real, sessions.join("leader.json")).unwrap();
        assert_eq!(mode_of(common, "leader", now), None, "symlinked entry");
        fs::remove_file(sessions.join("leader.json")).unwrap();
        let elsewhere = tmp.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(
            elsewhere.join("leader.json"),
            entry("leader", now + 1, Some("leader")),
        )
        .unwrap();
        fs::remove_dir(&sessions).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &sessions).unwrap();
        assert_eq!(mode_of(common, "leader", now), None, "symlinked folder");

        for bad in ["", "../leader", ".leader", "a b"] {
            assert_eq!(mode_of(common, bad, now), None, "{bad:?}");
        }
    }

    fn numbered_entry(n: u64, lease: i64) -> String {
        format!(
            "{{\"schema_version\":1,\"name\":\"agent-{n}\",\"instance\":\"{}\",\"lease_until\":{lease}}}",
            "0".repeat(32)
        )
    }

    /// #2971: a lease that ends exactly at `now` is over; one second more is running.
    #[test]
    fn live_agent_numbers_split_at_the_lease_end() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("sessions");
        fs::create_dir(&dir).unwrap();
        let end = 1_000;
        fs::write(dir.join("agent-4.json"), numbered_entry(4, end)).unwrap();
        fs::write(dir.join("agent-7.json"), numbered_entry(7, end + 1)).unwrap();
        let at = |now: i64| {
            let mut live = live_agent_numbers(&dir, now).unwrap();
            live.sort_unstable();
            live
        };
        assert_eq!(at(end - 1), [4, 7]);
        assert_eq!(at(end), [7]);
        assert_eq!(at(end + 1), Vec::<u64>::new());
    }

    /// #2971: only canonical `agent-<n>.json` names count; a folder that is missing is empty and
    /// stays missing; nothing is written.
    #[test]
    fn live_agent_numbers_ignore_other_names_and_write_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("sessions");
        assert_eq!(live_agent_numbers(&dir, 0).unwrap(), Vec::<u64>::new());
        assert!(!dir.exists(), "no folder is created");
        fs::create_dir(&dir).unwrap();
        for ignored in [
            "leader.json",
            "agent-.json",
            "agent-x.json",
            "agent-01.json",
            "agent--1.json",
            "agent-4294967296.json",
            "agent-5.json.tmp-1",
            "agent-5.live",
            "agent-5",
        ] {
            fs::write(dir.join(ignored), "not json").unwrap();
        }
        fs::write(dir.join("agent-12.json"), numbered_entry(12, 10)).unwrap();
        let before = fs::read_dir(&dir).unwrap().count();
        assert_eq!(live_agent_numbers(&dir, 0).unwrap(), [12]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), before);
    }

    /// #2971: an entry that is one but cannot be trusted is an error, never "absent".
    #[test]
    fn live_agent_numbers_refuse_a_broken_entry() {
        for bad in [
            "not json".to_string(),
            "{}".to_string(),
            numbered_entry(9, 10),
            format!("{}{}", numbered_entry(4, 10), " ".repeat(5_000)),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            fs::write(tmp.path().join("agent-4.json"), &bad).unwrap();
            let e = live_agent_numbers(tmp.path(), 0).unwrap_err();
            assert!(e.contains("agent-4.json"), "{e}");
        }
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir(tmp.path().join("agent-4.json")).unwrap();
        assert!(live_agent_numbers(tmp.path(), 0).is_err(), "directory");
    }

    /// #2971: a symlinked entry is refused too, never followed.
    #[cfg(unix)]
    #[test]
    fn live_agent_numbers_refuse_a_symlinked_entry() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("real"), numbered_entry(4, 10)).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("real"), tmp.path().join("agent-4.json"))
            .unwrap();
        assert!(live_agent_numbers(tmp.path(), 0).is_err(), "symlink");
    }

    fn named_entry(name: &str, lease: i64) -> String {
        numbered_entry(0, lease).replace("agent-0", name)
    }

    /// #2871 U3c: every name counts once, not only `agent-<n>`; a lease that ends exactly at
    /// `now` is over; a missing folder has no session; other files are not sessions.
    #[test]
    fn live_session_count_counts_every_live_name_once() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("sessions");
        assert_eq!(live_session_count(&dir, 0), Ok(0), "missing folder");
        fs::create_dir(&dir).unwrap();
        let now = 1_000;
        fs::write(dir.join("leader.json"), named_entry("leader", now + 1)).unwrap();
        fs::write(dir.join("agent-3.json"), named_entry("agent-3", now + 5)).unwrap();
        fs::write(dir.join("agent-4.json"), named_entry("agent-4", now)).unwrap();
        fs::write(dir.join("registry.lock"), "").unwrap();
        fs::write(dir.join("notes.txt"), "x").unwrap();
        fs::write(dir.join(".hidden.json"), "not an entry").unwrap();
        assert_eq!(live_session_count(&dir, now), Ok(2));
        assert_eq!(live_session_count(&dir, now + 5), Ok(0));
        assert_eq!(live_session_count(&dir, now - 1), Ok(3));
    }

    /// #2871 U3c: what cannot be judged is an error, so the install apply fails closed.
    #[cfg(unix)]
    #[test]
    fn live_session_count_fails_on_what_it_cannot_judge() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("sessions");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("agent-1.json"), "{not json").unwrap();
        assert!(live_session_count(&dir, 0).is_err(), "malformed entry");
        fs::remove_file(dir.join("agent-1.json")).unwrap();
        fs::write(dir.join("real"), named_entry("leader", 10)).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("leader.json")).unwrap();
        assert!(live_session_count(&dir, 0).is_err(), "symlinked entry");
        fs::remove_file(dir.join("leader.json")).unwrap();
        let linked = tmp.path().join("linked");
        std::os::unix::fs::symlink(&dir, &linked).unwrap();
        assert!(live_session_count(&linked, 0).is_err(), "symlinked folder");
    }

    /// #2871 U3c (audit of #3041, B1): a launcher's lock on `agent-<n>.live` is a session with no
    /// registry entry at all; a lock nobody holds is dead; and a folder that cannot be listed is
    /// an error, never "no sessions" (the install apply must fail closed).
    #[cfg(unix)]
    #[test]
    fn live_session_count_follows_the_launcher_lock_and_fails_on_an_unlistable_folder() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("sessions");
        fs::create_dir(&dir).unwrap();
        let live = fs::File::create(dir.join("agent-5.live")).unwrap();
        live.lock().unwrap();
        assert_eq!(live_session_count(&dir, 0), Ok(1), "a held lock alone");
        // The same session as a registry entry too: one session, not two.
        fs::write(dir.join("agent-5.json"), named_entry("agent-5", 10)).unwrap();
        assert_eq!(live_session_count(&dir, 0), Ok(1), "lock and entry");
        fs::remove_file(dir.join("agent-5.json")).unwrap();
        drop(live);
        // A lock nobody holds is a file nobody has locked. The file that was just released is not
        // read back for this: while other tests spawn processes in the same run, a child that has
        // forked but not yet exec'd holds a copy of the open file for a moment, and the released
        // lock then still looks held (observed on a loaded machine, `Ok(1)` instead of `Ok(0)`).
        fs::remove_file(dir.join("agent-5.live")).unwrap();
        fs::File::create(dir.join("agent-6.live")).unwrap();
        assert_eq!(live_session_count(&dir, 0), Ok(0), "a lock nobody holds");
        // A folder that cannot be listed. A user who can list it anyway (root) cannot make
        // this input, so the check is skipped there.
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
        let denied = fs::read_dir(&dir).is_err();
        let counted = live_session_count(&dir, 0);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        if denied {
            let err = counted.expect_err("an unlistable folder is not zero sessions");
            assert!(err.contains("cannot be read"), "{err}");
        }
    }

    const SID_1: &str = "00000001-0000-4000-8000-000000000001";
    const SID_2: &str = "00000002-0000-4000-8000-000000000002";

    fn session_entry(name: &str, session: &str, lease: i64) -> String {
        named_entry(name, lease).replace('}', &format!(",\"session\":\"{session}\"}}"))
    }

    /// SPEC-20261125-session-registry-session-key REQ-5: a lookup by name reads `<name>.json` and
    /// the files named by a session id; the files of other lanes are not read.
    #[test]
    fn scan_by_name_reads_both_forms_and_leaves_other_lanes_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        fs::write(dir.join("agent-1.json"), named_entry("agent-1", 10)).unwrap();
        fs::write(
            dir.join(format!("{SID_1}.json")),
            session_entry("agent-2", SID_1, 20),
        )
        .unwrap();
        // The file of another lane is never opened, so even a broken one is no obstacle.
        fs::write(dir.join("agent-3.json"), "{not json").unwrap();
        let files = |name: &str| -> Vec<String> {
            scan_by_name(dir, name)
                .unwrap()
                .iter()
                .map(|f| f.file.file_name().unwrap().to_string_lossy().to_string())
                .collect()
        };
        assert_eq!(files("agent-1"), ["agent-1.json"]);
        assert_eq!(files("agent-2"), [format!("{SID_1}.json")]);
        assert!(files("agent-4").is_empty());
        // The broken file is the file of its own lane: that lookup fails, naming it.
        let e = scan_by_name(dir, "agent-3").err().unwrap();
        assert!(e.contains("agent-3.json"), "{e}");
        // A missing folder has no entry and stays missing.
        let missing = tmp.path().join("none");
        assert!(scan_by_name(&missing, "agent-1").unwrap().is_empty());
        assert!(!missing.exists());
    }

    /// A broken file named by a session id fails the lookup of every name; it never reads as free.
    #[test]
    fn scan_by_name_fails_on_a_broken_id_named_file() {
        for bad in [
            "{not json".to_string(),
            session_entry("agent-2", SID_2, 20),
            format!(
                "{}{}",
                session_entry("agent-2", SID_1, 20),
                " ".repeat(5_000)
            ),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            fs::write(tmp.path().join(format!("{SID_1}.json")), &bad).unwrap();
            for name in ["agent-2", "agent-9"] {
                let e = scan_by_name(tmp.path(), name).err().unwrap();
                assert!(e.contains(&format!("{SID_1}.json")), "{e}");
            }
            assert!(entry_file(tmp.path(), "agent-2").is_err());
        }
    }

    /// An entry is valid under its name or its own session id, and under no other file name.
    #[test]
    fn read_any_accepts_the_name_or_the_session_as_the_file_name() {
        let tmp = tempfile::tempdir().unwrap();
        let put = |file: &str, text: String| {
            let path = tmp.path().join(file);
            fs::write(&path, text).unwrap();
            path
        };
        let by_name = put("agent-2.json", named_entry("agent-2", 5));
        assert_eq!(read_any(&by_name).unwrap().unwrap().name, "agent-2");
        let by_session = put(&format!("{SID_1}.json"), session_entry("agent-2", SID_1, 5));
        assert_eq!(read_any(&by_session).unwrap().unwrap().name, "agent-2");
        let neither = put(&format!("{SID_2}.json"), session_entry("agent-2", SID_1, 5));
        assert!(read_any(&neither).is_err());
        let nameless = put("agent-5.json", named_entry("agent-2", 5));
        assert!(read_any(&nameless).is_err());
        assert_eq!(read_any(&tmp.path().join("agent-7.json")), Ok(None));
    }

    /// `entry_file` names the file that holds the name, in either form; the longest lease wins when
    /// two files name it.
    #[test]
    fn entry_file_finds_the_file_of_either_form() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert_eq!(entry_file(dir, "agent-2"), Ok(None));
        assert_eq!(entry_file(dir, "../x"), Ok(None), "no file name is read");
        fs::write(dir.join("agent-2.json"), named_entry("agent-2", 10)).unwrap();
        assert_eq!(
            entry_file(dir, "agent-2"),
            Ok(Some(dir.join("agent-2.json")))
        );
        let keyed = dir.join(format!("{SID_1}.json"));
        fs::write(&keyed, session_entry("agent-2", SID_1, 20)).unwrap();
        assert_eq!(entry_file(dir, "agent-2"), Ok(Some(keyed)));
        assert_eq!(entry_file(dir, "agent-3"), Ok(None));
    }

    /// The holder is the live entry that carries the instance, else the longest lease.
    #[test]
    fn holder_prefers_the_live_entry_with_the_instance() {
        let entry = |instance: &str, lease: i64| Found {
            entry: SessionEntry {
                name: "agent-2".into(),
                instance: instance.into(),
                lease_until: lease,
                mode: None,
                session: None,
                worktree: None,
                previous_sessions: Vec::new(),
                config_dir: None,
                lane_sessions: Vec::new(),
            },
            file: PathBuf::from(format!("{instance}.json")),
        };
        let (a, b) = ("a".repeat(32), "b".repeat(32));
        let found = [entry(&a, 50), entry(&b, 100)];
        let at = |now: i64, instance: Option<&str>| {
            holder(&found, now, instance).map(|f| f.entry.lease_until)
        };
        assert_eq!(at(10, None), Some(100), "the longest lease");
        assert_eq!(
            at(10, Some(&a)),
            Some(50),
            "the live entry with the instance"
        );
        assert_eq!(
            at(60, Some(&a)),
            Some(100),
            "an ended entry is not the holder"
        );
        assert!(holder(&[], 0, None).is_none());
    }

    #[test]
    fn instances_are_32_lowercase_hex() {
        let fresh = new_instance();
        assert!(valid_instance(&fresh), "{fresh}");
        assert_ne!(fresh, new_instance());
        assert!(valid_instance(&"0".repeat(32)));
        for bad in [
            "0".repeat(31),
            "0".repeat(33),
            "A".repeat(32),
            "g".repeat(32),
        ] {
            assert!(!valid_instance(&bad), "{bad}");
        }
    }

    /// SPEC-20261222-auditor-live-lanes REQ-5: a rename that would put a full entry over the
    /// size limit drops the oldest past session, and the renamed entry is still read.
    #[test]
    fn a_rename_of_a_full_entry_drops_the_oldest_past_session() {
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        let sessions = registry_dir(dir.path()).unwrap();
        fs::create_dir_all(&sessions).unwrap();
        let mut entry: Value = serde_json::from_str(&session_entry("agent-2", SID_1, 20)).unwrap();
        // 30 ids of equal length, the newest padded so the line is exactly at the limit.
        let mut ids: Vec<String> = (0..30).map(|n| format!("{n:0120}")).collect();
        entry["lane_sessions"] = json!(ids);
        let room = MAX_ENTRY_BYTES as usize - format!("{entry}\n").len();
        ids[0].push_str(&"x".repeat(room));
        entry["lane_sessions"] = json!(ids);
        let file = sessions.join(format!("{SID_1}.json"));
        fs::write(&file, format!("{entry}\n")).unwrap();

        let renamed = rename_session(dir.path(), SID_1, "agent-2-and-longer").unwrap();
        assert_eq!(renamed["status"], json!("renamed"), "{renamed}");
        let read = read_any(&file).unwrap().expect("the renamed entry");
        assert_eq!(read.name, "agent-2-and-longer");
        assert_eq!(read.lane_sessions, ids[..29]);
    }

    /// `git init -q <dir>` for a fixture, on every OS. The child gets a HOME of its own, so it
    /// reads no global git configuration of the environment.
    fn init_repo(dir: &Path) {
        let own_home = tempfile::tempdir().unwrap();
        let mut init = std::process::Command::new(crate::program::resolve("git"));
        init.arg("init").arg("-q").arg(dir);
        crate::identity::scrub_git_env(&mut init);
        init.env("HOME", own_home.path())
            .env("USERPROFILE", own_home.path())
            .env_remove("XDG_CONFIG_HOME")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        assert!(init.status().unwrap().success(), "git init");
    }

    /// SPEC-20261221-adopt-windows-path REQ-5: a real worktree resolves to itself, as the text
    /// `worktree_of` answers for it.
    #[test]
    fn resolves_to_a_real_worktree_is_itself() {
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        let running = worktree_of(dir.path()).expect("a git worktree");
        assert!(
            resolves_to(dir.path().to_str().unwrap(), &running).unwrap(),
            "{} is the running worktree {running}",
            dir.path().display()
        );
    }

    /// REQ-5: the same worktree spelled with a `.` segment is still itself.
    #[test]
    fn resolves_to_the_same_worktree_spelled_another_way() {
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        let running = worktree_of(dir.path()).expect("a git worktree");
        let spelled = dir.path().join(".");
        assert!(
            resolves_to(spelled.to_str().unwrap(), &running).unwrap(),
            "{} is the running worktree {running}",
            spelled.display()
        );
    }

    /// REQ-5: another folder is not the running worktree.
    #[test]
    fn resolves_to_another_folder_is_not_the_running_worktree() {
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        let running = worktree_of(dir.path()).expect("a git worktree");
        let other = tempfile::tempdir().unwrap();
        assert!(!resolves_to(other.path().to_str().unwrap(), &running).unwrap());
    }

    /// REQ-6: a path that cannot be resolved is an error, never read as another folder that
    /// merely differs.
    #[test]
    fn resolves_to_a_missing_path_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("absent");
        assert!(resolves_to(missing.to_str().unwrap(), "/anywhere").is_err());
    }
}
