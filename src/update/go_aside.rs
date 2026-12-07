//! The Go `moai` first on PATH, stopped if it runs and moved aside, in `moai update`
//! (SPEC-20261207-v3-stop-and-update-aside, the second half of SPEC-20261207-install-go-aside).
//!
//! When the first `moai` on PATH is the Go generation, the preview names its path, the file a link
//! leads to, the pids that run that file and the name it would be moved to. Only
//! `--confirm-go-aside <token>` applies it, never a plain yes at the terminal question (a process
//! is ended, which cannot be undone). The token is the preview's clock-free content digest: the
//! path, the file and the pids, so a process that started since the preview makes it stale.
//!
//! The confirmed run sends SIGTERM once to each process of this user whose executable is that
//! file (told by what the system says the process runs, never by a name), leaves out this process
//! and its parents, reads each executable again just before its signal, waits up to ten seconds,
//! and sends nothing else: no other signal is ever sent. Whatever still runs is named by pid. The
//! file is then renamed in its own folder to `moai.v3-backup-<UTC>`; it is never deleted, its bytes
//! never change, a taken name is never overwritten and a link is renamed as a link. A running file
//! can be renamed, so a process that is left goes on from the moved file.

use crate::install::{moai_on_path_state, resolve_on_path};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::{Duration, Instant};

type Result<T> = std::result::Result<T, String>;

/// The token prefix, so a token of another part is never taken for this one.
const PREFIX: &str = "go-aside:";
/// The name pattern the preview shows for the moved file.
const SAVED_PATTERN: &str = "moai.v3-backup-<UTC>";
/// How long the confirmed run waits for the processes it signalled.
#[cfg(unix)]
const WAIT: Duration = Duration::from_secs(10);
/// The longest one `lsof` may run before the process list is called unreadable.
#[cfg(unix)]
const LSOF_LIMIT: Duration = Duration::from_secs(15);
const NOT_REVIEWED: &str =
    "the go-aside token differs from the preview's; nothing applied, preview again";

/// The preview of this part, with the token that confirms it.
#[derive(Debug)]
pub struct Layer {
    preview: Option<Value>,
    token: Option<String>,
}

/// The Go `moai` first on PATH.
#[derive(Debug)]
struct Found {
    /// The PATH entry, as written.
    path: PathBuf,
    /// The file it leads to, links followed.
    real: PathBuf,
    /// Whether the entry is a link.
    link: bool,
    /// The pids of this user that run `real`.
    pids: Vec<u32>,
    /// False when the processes could not be listed.
    listed: bool,
}

/// The pids of this user whose executable is `real`, without this process and its parents; the
/// flag is false when the list could not be read.
#[cfg(unix)]
fn running_pids(real: &Path) -> (Vec<u32>, bool) {
    // SAFETY: getuid cannot fail and touches no memory.
    let uid = unsafe { libc::getuid() };
    let mut skip = vec![std::process::id()];
    skip.extend(ancestors());
    let found = match lsof_path() {
        Some(lsof) => lsof_pids(&lsof, real, uid),
        None => proc_pids(real, uid),
    };
    match found {
        Some(pids) => (
            pids.into_iter().filter(|p| !skip.contains(p)).collect(),
            true,
        ),
        None => (Vec::new(), false),
    }
}

/// Windows has no signal to send and no listing here: nothing is listed, the list is unreadable.
#[cfg(not(unix))]
fn running_pids(_real: &Path) -> (Vec<u32>, bool) {
    (Vec::new(), false)
}

/// This process's parents, nearest first.
#[cfg(unix)]
fn ancestors() -> Vec<u32> {
    let mut out = Vec::new();
    let mut pid = std::process::id();
    for _ in 0..64 {
        let Some(text) = ps_field("ppid=", pid) else {
            break;
        };
        match text.trim().parse::<u32>() {
            Ok(parent) if parent > 1 => {
                out.push(parent);
                pid = parent;
            }
            _ => break,
        }
    }
    out
}

/// One `ps -o <field> -p <pid>` answer, or `None` when there is no such process.
#[cfg(unix)]
fn ps_field(field: &str, pid: u32) -> Option<String> {
    let out = Command::new("ps")
        .args(["-o", field, "-p", &pid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// Whether the process is still there; one that ended and waits to be collected is not.
#[cfg(unix)]
fn alive(pid: u32) -> bool {
    ps_field("stat=", pid).is_some_and(|s| !s.starts_with('Z'))
}

/// The `lsof` program, also where it sits outside a short PATH (`/usr/sbin` on macOS).
#[cfg(unix)]
fn lsof_path() -> Option<PathBuf> {
    let env = std::env::var("PATH").unwrap_or_default();
    resolve_on_path(&env, "lsof").or_else(|| {
        ["/usr/sbin/lsof", "/usr/bin/lsof"]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
    })
}

/// The output of one `lsof` run, or `None` when it did not end within [`LSOF_LIMIT`] or failed.
/// An exit status of 1 with nothing printed is "no match", which is an empty answer.
#[cfg(unix)]
fn lsof_run(lsof: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new(lsof)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(status) => {
                if status.code().is_none_or(|c| c > 1) {
                    return None;
                }
                break;
            }
            None if start.elapsed() > LSOF_LIMIT => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
    let mut text = String::new();
    std::io::Read::read_to_string(&mut child.stdout.take()?, &mut text).ok()?;
    Some(text)
}

/// The pids whose `txt` entry (the program a process runs) is `real`, owned by `uid`.
#[cfg(unix)]
fn lsof_pids(lsof: &Path, real: &Path, uid: u32) -> Option<Vec<u32>> {
    let text = lsof_run(lsof, &["-nP", "-F", "pRuf", "--", real.to_str()?])?;
    let mut pids: Vec<u32> = Vec::new();
    let (mut pid, mut owner): (Option<u32>, Option<u32>) = (None, None);
    for line in text.lines() {
        if let Some(p) = line.strip_prefix('p') {
            pid = p.parse().ok();
            owner = None;
        } else if let Some(u) = line.strip_prefix('u') {
            owner = u.parse().ok();
        } else if line == "ftxt" {
            if let (Some(p), Some(o)) = (pid, owner) {
                if o == uid && !pids.contains(&p) {
                    pids.push(p);
                }
            }
        }
    }
    Some(pids)
}

/// The same list read from `/proc/<pid>/exe` where `lsof` is missing (Linux).
#[cfg(unix)]
fn proc_pids(real: &Path, uid: u32) -> Option<Vec<u32>> {
    use std::os::unix::fs::MetadataExt;
    let want = fs::metadata(real).ok()?;
    let entries = fs::read_dir("/proc").ok()?;
    let mut pids = Vec::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(owner) = fs::metadata(entry.path()) else {
            continue;
        };
        if owner.uid() != uid {
            continue;
        }
        let Ok(exe) = fs::metadata(entry.path().join("exe")) else {
            continue;
        };
        if exe.dev() == want.dev() && exe.ino() == want.ino() {
            pids.push(pid);
        }
    }
    Some(pids)
}

/// Whether the process still runs `real`, read again just before its signal: a pid can be given
/// to another program between the listing and the signal.
#[cfg(unix)]
fn still_runs(pid: u32, real: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let Ok(want) = fs::metadata(real) else {
        return false;
    };
    let same =
        |p: &Path| fs::metadata(p).is_ok_and(|m| m.dev() == want.dev() && m.ino() == want.ino());
    match lsof_path() {
        Some(lsof) => {
            let Some(text) = lsof_run(
                &lsof,
                &["-nP", "-a", "-p", &pid.to_string(), "-d", "txt", "-F", "n"],
            ) else {
                return false;
            };
            text.lines()
                .filter_map(|l| l.strip_prefix('n'))
                .any(|name| same(Path::new(name)))
        }
        None => same(&PathBuf::from(format!("/proc/{pid}/exe"))),
    }
}

/// SIGTERM, once, to each of `pids` that still runs `real`, then up to ten seconds of waiting.
/// Returns what was signalled and what is still there; no other signal is ever sent.
#[cfg(unix)]
fn stop(pids: &[u32], real: &Path) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    let (mut signalled, mut skipped, mut remain) = (Vec::new(), Vec::new(), Vec::new());
    for &pid in pids {
        if !still_runs(pid, real) {
            skipped.push(pid);
            continue;
        }
        // SAFETY: a signal to one pid; the pid was read again just above.
        if unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) } == 0 {
            signalled.push(pid);
        } else {
            remain.push(pid);
        }
    }
    let start = Instant::now();
    let mut waiting = signalled.clone();
    while !waiting.is_empty() && start.elapsed() < WAIT {
        waiting.retain(|p| alive(*p));
        if waiting.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    waiting.retain(|p| alive(*p));
    remain.extend(waiting);
    (signalled, skipped, remain)
}

#[cfg(not(unix))]
fn stop(_pids: &[u32], _real: &Path) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
    (Vec::new(), Vec::new(), Vec::new())
}

/// Follows a link to the file it leads to; a file that cannot be resolved is its own answer.
fn real_of(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The Go `moai` first on `path_env`, with the pids that run it; `None` when the first `moai` is
/// not the Go generation or sits in the project tree.
fn find(path_env: &str, project_root: &Path) -> Option<Found> {
    let state = moai_on_path_state(project_root, path_env, None);
    if state["generation"] != json!("go") {
        return None;
    }
    found_at(Path::new(state["path"].as_str()?))
}

/// The processes of the Go `moai` at `path`, which the caller has already told is the Go
/// generation: an absolute path that exists.
fn found_at(path: &Path) -> Option<Found> {
    if !path.is_absolute() {
        return None;
    }
    let link = fs::symlink_metadata(path).ok()?.file_type().is_symlink();
    let real = real_of(path);
    let (pids, listed) = running_pids(&real);
    Some(Found {
        path: path.to_path_buf(),
        real,
        link,
        pids,
        listed,
    })
}

fn token_for(found: &Found) -> String {
    let mut pids = found.pids.clone();
    pids.sort_unstable();
    let text = format!(
        "{}|{}|{}",
        found.path.display(),
        found.real.display(),
        pids.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",")
    );
    let digest = Sha256::digest(text.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("{PREFIX}{}", &hex[..16])
}

fn pid_text(pids: &[u32]) -> String {
    pids.iter()
        .map(|p| format!("pid {p}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The preview of the first `moai` on the running process's PATH. Writes nothing.
pub fn plan(project_root: &Path) -> Layer {
    let env = std::env::var("PATH").unwrap_or_default();
    plan_for(&env, project_root)
}

/// The preview of the first `moai` on `path_env`. Writes nothing.
pub fn plan_for(path_env: &str, project_root: &Path) -> Layer {
    match find(path_env, project_root) {
        Some(found) => layer_of(&found),
        None => Layer {
            preview: None,
            token: None,
        },
    }
}

/// The preview of the Go `moai` at `path`, taken as the Go generation without asking it. Writes
/// nothing.
pub fn plan_at(path: &Path) -> Layer {
    match found_at(path) {
        Some(found) => layer_of(&found),
        None => Layer {
            preview: None,
            token: None,
        },
    }
}

fn layer_of(found: &Found) -> Layer {
    let dir_ok = found.path.parent().is_some_and(writable_dir);
    let token = dir_ok.then(|| token_for(found));
    let running = if !found.listed {
        "the processes that run it could not be listed, so none would be stopped".to_string()
    } else if found.pids.is_empty() {
        "no process runs it".to_string()
    } else {
        format!(
            "running: {} (each would get SIGTERM, then up to 10 seconds of waiting; never SIGKILL)",
            pid_text(&found.pids)
        )
    };
    let summary = match &token {
        Some(t) => format!(
            "the first moai on PATH is the Go edition: {} · {running} · it would be moved to {SAVED_PATTERN} in its own folder, never deleted · confirm with: moai update --confirm-go-aside {t}",
            found.path.display()
        ),
        None => format!(
            "the first moai on PATH is the Go edition: {} · its folder is not writable by you, so it is left as it is; move it yourself: mv -- '{}' '{}.v3-backup-<UTC>'",
            found.path.display(),
            found.path.display(),
            found.path.display()
        ),
    };
    let preview = json!({
        "action": if token.is_some() { "stop_and_move" } else { "left" },
        "file": found.path.display().to_string(),
        "link": found.link,
        "real_file": found.real.display().to_string(),
        "pids": found.pids,
        "listed": found.listed,
        "saved_as": SAVED_PATTERN,
        "summary": summary,
        "confirm_token": token,
        "apply_flag": token.as_ref().map(|t| format!("--confirm-go-aside {t}")),
        "signal": "SIGTERM once, up to 10 seconds, no other signal",
        "original_kept": true,
        "writes": false,
    });
    Layer {
        preview: Some(preview),
        token,
    }
}

/// Whether the person can create and rename entries in `dir`.
fn writable_dir(dir: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::CString::new(dir.as_os_str().as_bytes())
            // SAFETY: access reads one NUL-terminated path.
            .is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
    }
    #[cfg(not(unix))]
    {
        fs::metadata(dir).is_ok_and(|m| !m.permissions().readonly())
    }
}

impl Layer {
    /// The part's preview, when there is one.
    pub fn to_json(&self) -> Option<&Value> {
        self.preview.as_ref()
    }

    /// The token `--confirm-go-aside` takes, when confirming would write something.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// Whether confirming would stop a process or move a file.
    pub fn writes(&self) -> bool {
        self.token.is_some()
    }

    /// The terminal question's lines for this part; empty when there is no part.
    pub fn summary(&self) -> String {
        match &self.preview {
            Some(p) => format!(
                "the Go moai first on PATH\n  {}\n",
                p["summary"].as_str().unwrap_or("")
            ),
            None => String::new(),
        }
    }
}

/// Refuse a `--confirm-go-aside` token that is not the preview's, before anything is changed.
pub fn check_token<'a>(layer: &Layer, given: Option<&'a str>) -> Result<Option<&'a str>> {
    let Some(t) = given else {
        return Ok(None);
    };
    if layer.token() != Some(t) {
        return Err(NOT_REVIEWED.into());
    }
    Ok(Some(t))
}

/// `YYYY-MM-DDTHH:MM:SSZ` -> `YYYYMMDDTHHMMSSZ`, or `None` when `now` is not that shape.
fn compact_utc(now: &str) -> Option<String> {
    let b = now.as_bytes();
    let shape = b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    shape.then(|| now.chars().filter(|c| c.is_ascii_alphanumeric()).collect())
}

/// The first free name `moai.v3-backup-<stamp>`, `-2`, `-3` ... beside `path`, with the Windows
/// extension kept.
fn backup_name(path: &Path, stamp: &str) -> PathBuf {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let base = format!("moai.v3-backup-{stamp}");
    let mut candidate = dir.join(format!("{base}{ext}"));
    let mut n = 2;
    while fs::symlink_metadata(&candidate).is_ok() {
        candidate = dir.join(format!("{base}-{n}{ext}"));
        n += 1;
    }
    candidate
}

/// Stop what runs the Go `moai` and move it aside, after `token` was checked against a fresh
/// preview: the file is read again, so a state that changed since the preview applies nothing.
pub fn apply(path_env: &str, project_root: &Path, token: &str, now: &str) -> Result<Value> {
    let found = find(path_env, project_root).ok_or(NOT_REVIEWED)?;
    apply_found(&found, path_env, token, now)
}

/// [`apply`] for the Go `moai` at `path`, taken as the Go generation without asking it.
pub fn apply_at(path: &Path, path_env: &str, token: &str, now: &str) -> Result<Value> {
    let found = found_at(path).ok_or(NOT_REVIEWED)?;
    apply_found(&found, path_env, token, now)
}

fn apply_found(found: &Found, path_env: &str, token: &str, now: &str) -> Result<Value> {
    if layer_of(found).token() != Some(token) {
        return Err(NOT_REVIEWED.into());
    }
    let stamp = compact_utc(now).ok_or("the clock gave no UTC time; nothing applied")?;
    let (signalled, skipped, remain) = stop(&found.pids, &found.real);
    let backup = backup_name(&found.path, &stamp);
    let moved = fs::rename(&found.path, &backup);
    let undo = format!("mv -- '{}' '{}'", backup.display(), found.path.display());
    let (state, error) = match &moved {
        Ok(()) => ("applied", None),
        Err(e) => ("not_moved", Some(e.to_string())),
    };
    let first_after = resolve_on_path(path_env, "moai");
    Ok(json!({
        "state": state,
        "file": found.path.display().to_string(),
        "saved_as": backup.display().to_string(),
        "signalled": signalled,
        "no_longer_that_file": skipped,
        "still_running": remain,
        "undo": moved.is_ok().then_some(undo),
        "error": error,
        "first_on_path_now": first_after.map(|p| p.display().to_string()),
        "original_kept": true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stamp_is_compact_and_a_wrong_shape_is_refused() {
        assert_eq!(
            compact_utc("2026-12-08T01:02:03Z").as_deref(),
            Some("20261208T010203Z")
        );
        assert!(compact_utc("2026-12-08 01:02:03").is_none());
    }

    #[test]
    fn a_taken_backup_name_gets_the_next_free_number() {
        let d = tempfile::tempdir().expect("tmp");
        let file = d.path().join("moai");
        fs::write(&file, b"x").expect("write");
        let first = backup_name(&file, "20261208T010203Z");
        assert_eq!(first, d.path().join("moai.v3-backup-20261208T010203Z"));
        fs::write(&first, b"y").expect("write");
        assert_eq!(
            backup_name(&file, "20261208T010203Z"),
            d.path().join("moai.v3-backup-20261208T010203Z-2")
        );
    }

    #[test]
    fn the_token_follows_the_path_the_file_and_the_pids() {
        let found = |pids: Vec<u32>| Found {
            path: PathBuf::from("/a/moai"),
            real: PathBuf::from("/a/moai"),
            link: false,
            pids,
            listed: true,
        };
        assert_eq!(token_for(&found(vec![1, 2])), token_for(&found(vec![2, 1])));
        assert_ne!(token_for(&found(vec![1])), token_for(&found(vec![1, 2])));
    }
}
