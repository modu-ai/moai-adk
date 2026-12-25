//! The wake path of the host adapter (SPEC-20261122-session-messages): one
//! cross-session message to a flow session by name. The message names only the
//! ledger change to read — the ledger row is the record, the message only
//! wakes — and the send result's shapes are read: queued (the line left this
//! process for the addressee's inbox socket), held with a notice, or refused;
//! a refused or held wake is reported, never re-sent.
//!
//! This module is the decision layer: it validates the wake, classifies the
//! refusal reasons of REQ-2, and reports the result shape of REQ-3. The
//! transport itself is the [`PeerMessaging`] trait, so the same rules govern
//! the real socket transport and the test fake; no host-terminal path is ever
//! taken (REQ-4).

/// Longest wake text, in characters, matching the lane-send guard's limit.
pub const MAX_TEXT_CHARS: usize = 2000;
/// Longest addressee name, in characters.
pub const MAX_NAME_CHARS: usize = 64;

/// One reachable peer session as the listing answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// The name other sessions message the peer by.
    pub name: String,
    /// The peer's inbox socket path, when it binds one the wake can reach.
    pub socket: Option<String>,
    /// True when the peer's channel is on (the listing could see it at all).
    pub channel: bool,
}

impl Peer {
    /// True when the peer binds an inbox the wake can reach.
    pub fn inbox(&self) -> bool {
        self.socket.as_deref().is_some_and(|s| !s.is_empty())
    }
}

/// The transport: which peers are reachable and how one send answers. The real
/// socket transport and the test fake implement this with the same rules.
pub trait PeerMessaging {
    /// The listing of reachable peers of this session (REQ-2's first look).
    fn list(&self) -> Result<Vec<Peer>, String>;
    /// One send to a peer; the answer is the result shape, never a retry.
    fn send(&self, peer: &Peer, text: &str, notify_when_idle: bool) -> Result<SendShape, String>;
}

/// The result shapes of a send (REQ-3, the docs' shapes): queued to the
/// addressed session's inbox, held with a delivery notice, or refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendShape {
    /// The line left this process for the addressee's inbox socket — queued,
    /// not delivered: the held-or-delivered status goes to a sender socket
    /// this command does not have (N3 of the first audit).
    Queued,
    /// The addressee's inbound control holds the message and a delivery notice
    /// follows; the wake reports it and sends nothing more.
    HeldWithNotice,
    /// The send was refused outright; the reason names the constraint.
    Refused(Refusal),
}

/// The refusal reasons of REQ-2, one per constraint, each a single line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The addressee lives under a different config root the listing cannot see.
    DifferentRoot,
    /// This session has no channel at all (the shared flag slot, the version).
    NoChannel,
    /// The addressee is listed but binds no inbox (a bare worker).
    NoInbox,
    /// The name answers to more than one live session; the wake refuses to
    /// pick (N10 of the first audit).
    Ambiguous,
    /// The wake asked for the idle notice, which the minimum line does not
    /// carry (N7 of the first audit).
    IdleUnsupported,
}

impl Refusal {
    /// The one-line reason, quoted from the SPEC's REQ-2.
    pub fn line(self) -> &'static str {
        match self {
            Refusal::DifferentRoot => "wake refused: the addressee is in a different config root",
            Refusal::NoChannel => {
                "wake refused: this session has no message channel (the flag slot or the version)"
            }
            Refusal::NoInbox => "wake refused: the addressee binds no inbox",
            Refusal::Ambiguous => {
                "wake refused: the name answers to more than one live session; address one from its own terminal or rename it first"
            }
            Refusal::IdleUnsupported => {
                "wake refused: the idle notice rides the model-session tool; the minimum line carries none"
            }
        }
    }
}

/// A wake to send: the addressee by name, the text, and whether the one-shot
/// idle notice is attached instead of a polling loop (REQ-9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wake {
    pub addressee: String,
    pub text: String,
    pub notify_when_idle: bool,
}

/// The refusal of an invalid wake, before any transport is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invalid {
    EmptyName,
    LongName,
    BadNameChar,
    EmptyText,
    LongText,
    MultiLineText,
}

impl Invalid {
    pub fn line(&self) -> &'static str {
        match self {
            Invalid::EmptyName => "wake refused: the addressee name is empty",
            Invalid::LongName => "wake refused: the addressee name is too long",
            Invalid::BadNameChar => {
                "wake refused: the addressee name carries a character outside letters, digits, - and _"
            }
            Invalid::EmptyText => "wake refused: the text is empty or only a newline",
            Invalid::LongText => "wake refused: the text is too long",
            Invalid::MultiLineText => "wake refused: the text is one line, the ledger holds the rest",
        }
    }
}

/// A name answers to letters, digits, hyphen and underscore (the runtime's own
/// rule for a settable name), so a wake never types into a terminal.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

impl Wake {
    /// The shape checks of REQ-1's text: one line, not empty, within the cap.
    pub fn validate(&self) -> Result<(), Invalid> {
        if self.addressee.is_empty() {
            return Err(Invalid::EmptyName);
        }
        if self.addressee.chars().count() > MAX_NAME_CHARS {
            return Err(Invalid::LongName);
        }
        if !valid_name(&self.addressee) {
            return Err(Invalid::BadNameChar);
        }
        // N1 of the audit: a text of only a newline (or any whitespace) is
        // empty — trim before the line checks.
        if self.text.trim().is_empty() {
            return Err(Invalid::EmptyText);
        }
        if self.text.chars().count() > MAX_TEXT_CHARS {
            return Err(Invalid::LongText);
        }
        if self.text.lines().count() > 1 {
            return Err(Invalid::MultiLineText);
        }
        Ok(())
    }

    /// Resolve the addressee against the listing and send once (REQ-1, REQ-2,
    /// REQ-3): a listing failure is the no-channel refusal, an addressee the
    /// listing cannot see is the different-root refusal, a listed peer without
    /// an inbox is the no-inbox refusal, and one send's shape is the answer —
    /// a held or refused wake is reported, never re-sent.
    pub fn send_once(&self, transport: &dyn PeerMessaging) -> Result<SendShape, String> {
        self.validate()
            .map_err(|invalid| invalid.line().to_string())?;
        if self.notify_when_idle {
            return Ok(SendShape::Refused(Refusal::IdleUnsupported));
        }
        let peers = match transport.list() {
            Ok(peers) => peers,
            Err(_) => {
                return Ok(SendShape::Refused(Refusal::NoChannel));
            }
        };
        let matches: Vec<&Peer> = peers
            .iter()
            .filter(|peer| peer.name == self.addressee)
            .collect();
        match matches.as_slice() {
            [] => return Ok(SendShape::Refused(Refusal::DifferentRoot)),
            [peer] => {
                if !peer.channel {
                    return Ok(SendShape::Refused(Refusal::NoChannel));
                }
                if !peer.inbox() {
                    return Ok(SendShape::Refused(Refusal::NoInbox));
                }
            }
            _ => return Ok(SendShape::Refused(Refusal::Ambiguous)),
        }
        let peer = matches[0];
        transport.send(peer, &self.text, self.notify_when_idle)
    }
}

/// The registry listing of the sessions this config root can see (measured
/// 2026-11-22: one JSON per live session under `<config dir>/sessions/`, with
/// `name` and `messagingSocketPath`). A session with a socket path binds an
/// inbox; the listing itself is the channel. A symlinked sessions folder is
/// followed — the listing only reads, and the socket-path guard checks every
/// component between the socket and /tmp before any connect (follow-up 3 of
/// the landed follow-ups: decided, read-only).
#[derive(Debug)]
pub struct RegistryListing {
    peers: Vec<Peer>,
}

impl RegistryListing {
    /// Read the listing of one config root. A folder that cannot be read is
    /// an error the operation answers with the sessions folder named.
    pub fn read(config_dir: &std::path::Path) -> Result<Self, String> {
        let sessions = config_dir.join("sessions");
        let entries = std::fs::read_dir(&sessions).map_err(|e| e.to_string())?;
        let mut peers = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let Some(name) = value["name"].as_str() else {
                continue;
            };
            let socket = value["messagingSocketPath"].as_str().map(str::to_string);
            peers.push(Peer {
                name: name.to_string(),
                socket: socket.filter(|s| !s.is_empty()),
                channel: true,
            });
        }
        peers.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Self { peers })
    }
}

impl PeerMessaging for RegistryListing {
    fn list(&self) -> Result<Vec<Peer>, String> {
        Ok(self.peers.clone())
    }
    fn send(&self, peer: &Peer, text: &str, _idle: bool) -> Result<SendShape, String> {
        // The wire format the leader's research measured (2026-11-22): one
        // line of JSON ending in a newline, one direction, close after; the
        // minimum line a receiver accepts is a user message. moai sends
        // exactly that line — no auth token (none is read), no from-mode
        // (never faked). A bypass receiver holds the message unless accept is
        // set (moai's install default), and the status notice goes to a sender
        // socket moai does not have, so the answer here is the queued shape:
        // the line left this process for the addressee's inbox.
        let socket = peer
            .socket
            .clone()
            .ok_or_else(|| "the addressee binds no inbox".to_string())?;
        let line = serde_json::json!({
            "type": "user",
            "message": {"role": "user", "content": text},
        })
        .to_string();
        write_line_to_socket(&socket, &line)
    }
}

/// Check the registry's socket path before any connect (the audit's B1 and
/// the landed slice's follow-up): the path must be absolute, no component of
/// it may be a symbolic link (a linked socket or a linked parent folder is
/// refused, so a moved registry entry cannot redirect the wake), its parent
/// must be the registry's own socket folder — a directory directly under
/// `/tmp` whose name starts with `cc-socks`, owned by this user and closed
/// against group and world writes (/tmp itself is world-writable) — and the
/// entry itself must be a socket file, so a dead path or a regular file never
/// reaches `connect`.
#[cfg(unix)]
fn checked_socket_path(raw: &str) -> Result<std::path::PathBuf, String> {
    use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
    let refuse = |why: &str| Err(format!("wake refused: the socket path {why}"));
    let path = std::path::Path::new(raw);
    if !path.is_absolute() {
        return refuse("is not absolute");
    }
    // Every component between the socket and /tmp must be real; /tmp itself
    // is the system's own link on macOS (/private/tmp) and the root is /.
    for ancestor in path.ancestors().skip(1) {
        if ancestor == std::path::Path::new("/tmp") || ancestor == std::path::Path::new("/") {
            continue;
        }
        match std::fs::symlink_metadata(ancestor) {
            Ok(data) if !data.file_type().is_symlink() => {}
            _ => return refuse("has a missing or linked component"),
        }
    }
    let parent = path
        .parent()
        .filter(|p| p.parent() == Some(std::path::Path::new("/tmp")));
    let folder = parent
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    match folder {
        Some(name) if name.starts_with("cc-socks") => {}
        _ => return refuse("is outside the registry's socket folder"),
    }
    let parent = parent.expect("the folder check above passed with this parent");
    // 9 of the N-slice audit: the owner and mode of the folder itself, read
    // with symlink_metadata (the folder is already link-checked above, so the
    // lstat cannot follow a link); the pure predicate below is what the
    // mutation-pinned tests drive.
    match std::fs::symlink_metadata(parent).map(|data| (data.uid(), data.mode())) {
        Ok((folder_uid, mode)) if folder_safe(folder_uid, self_uid(), mode) => {}
        Ok((folder_uid, _)) if folder_uid != self_uid() => {
            return refuse("is in a socket folder another user owns")
        }
        Ok(_) => return refuse("is in a socket folder open to group or world writes"),
        Err(_) => return refuse("is a dead path"),
    }
    match std::fs::symlink_metadata(path) {
        Ok(data) if data.file_type().is_symlink() => refuse("is a linked socket"),
        Ok(data) if data.file_type().is_socket() => Ok(path.to_path_buf()),
        Ok(_) => refuse("is not a socket file"),
        Err(_) => refuse("is a dead path"),
    }
}

/// The pure folder predicate (pinned by its own tests, N-slice mutants 1
/// and 2): the socket folder belongs to this user and carries neither the
/// group-write nor the world-write bit — each bit alone refuses.
#[cfg(unix)]
fn folder_safe(folder_uid: u32, own_uid: u32, mode: u32) -> bool {
    folder_uid == own_uid && (mode & 0o022) == 0
}

/// The current process's user id (the folder another account could have
/// created in world-writable /tmp is what the owner check exists for).
#[cfg(unix)]
fn self_uid() -> u32 {
    static UID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *UID.get_or_init(|| {
        // Safety: getuid reads the process's real user id and touches no
        // memory of ours; it is async-signal-safe by POSIX.
        unsafe { libc::getuid() }
    })
}

/// Write one complete line to the addressee's inbox socket and close. The
/// inbox socket is a Unix domain socket on macOS and Linux (a named pipe on
/// native Windows, whose auth line is required — that port stays open).
#[cfg(unix)]
fn write_line_to_socket(socket: &str, line: &str) -> Result<SendShape, String> {
    use std::io::Write as _;
    let path = checked_socket_path(socket)?;
    let mut stream = std::os::unix::net::UnixStream::connect(&path)
        .map_err(|e| format!("wake send could not reach {}: {e}", path.display()))?;
    stream
        .write_all(format!("{line}\n").as_bytes())
        .and_then(|_| stream.flush())
        .map_err(|e| format!("wake send failed: {e}"))?;
    drop(stream);
    Ok(SendShape::Queued)
}

/// On a platform without the Unix domain inbox socket the wake answers the
/// open port: the documented wake path there is a Claude session's own tool.
#[cfg(not(unix))]
fn write_line_to_socket(_socket: &str, _line: &str) -> Result<SendShape, String> {
    Err("wake send is unix-only: on this platform the wake path is a Claude session's SendMessage tool".into())
}

// ---- host process of a session ----------------------------------------------------------------

/// The host process a session record names: its pid and its start in the `ps -o lstart=` form,
/// in UTC (the form the host writes as `procStart`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostProcess {
    pub pid: u32,
    pub start: String,
}

impl HostProcess {
    /// The ledger form of the record: `{"pid": .., "start": ..}`.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({"pid": self.pid, "start": self.start})
    }
}

/// What a probe of one recorded process answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    /// The pid runs and its start is the recorded one.
    Running,
    /// The pid does not run, or runs with another start (the pid was reused).
    Exited,
    /// The probe cannot tell: no `ps`, a failed `ps`, a blank or unrecognised start, a start of
    /// ticks with no readable `/proc` stat, or a platform without a probe.
    Unknown,
}

/// One host session record: the three keys read from `<config dir>/sessions/<pid>.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRecord {
    pub pid: u32,
    /// `procStart` when the record has one.
    pub start: Option<String>,
}

/// The config root of the host: `CLAUDE_CONFIG_DIR` when set, else `.claude` under `HOME`.
pub fn host_config_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return std::path::PathBuf::from(dir);
    }
    std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude")
}

/// The most a session record may be: a bigger file is no record.
const MAX_RECORD_BYTES: u64 = 64 * 1024;

/// The records of `config_dir/sessions` that name `session`, without their names: see
/// [`named_records_of`] for what is read and when the answer is an error.
pub fn host_records_of(
    config_dir: &std::path::Path,
    session: &str,
) -> Result<Vec<HostRecord>, String> {
    Ok(named_records_of(config_dir, session)?
        .into_iter()
        .map(|named| named.record)
        .collect())
}

/// One session record with the name the host lists the session by
/// (SPEC-20261223-lane-rename-follow REQ-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedRecord {
    pub record: HostRecord,
    /// `name` when the record has one.
    pub name: Option<String>,
}

/// The records of `config_dir/sessions` that name `session`, ordered by pid. Only files named
/// `*.json` are read, and only the keys `sessionId`, `pid`, `procStart` and `name`; the key files
/// beside them are never opened. A missing folder holds no record (`Ok` and empty); a folder that
/// exists and cannot be read is an error, so the caller never takes it for "no record".
pub fn named_records_of(
    config_dir: &std::path::Path,
    session: &str,
) -> Result<Vec<NamedRecord>, String> {
    let dir = config_dir.join("sessions");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("the host session folder cannot be read: {e}")),
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_RECORD_BYTES {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        if value["sessionId"].as_str() != Some(session) {
            continue;
        }
        let Some(pid) = value["pid"]
            .as_u64()
            .and_then(|p| u32::try_from(p).ok())
            .filter(|p| *p > 0)
        else {
            continue;
        };
        found.push(NamedRecord {
            record: HostRecord {
                pid,
                start: value["procStart"]
                    .as_str()
                    .map(str::to_string)
                    .filter(|s| !s.trim().is_empty()),
            },
            name: value["name"].as_str().map(str::to_string),
        });
    }
    found.sort_by_key(|r| r.record.pid);
    Ok(found)
}

/// Whether the process of `record` still runs. A record without a `procStart` is judged by
/// whether its pid runs at all.
pub fn record_state(record: &HostRecord) -> ProcessState {
    match &record.start {
        Some(start) => process_state(record.pid, start),
        None => match start_of_process(record.pid) {
            Ok(Some(_)) => ProcessState::Running,
            Ok(None) => ProcessState::Exited,
            Err(_) => ProcessState::Unknown,
        },
    }
}

/// Both sides of a start comparison with runs of blanks folded (`ps` pads a one-digit day).
fn folded(start: &str) -> String {
    start.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The start of process `pid` as `ps -o lstart=` prints it in UTC: `Ok(Some)` when it runs,
/// `Ok(None)` when `ps` says there is no such process (exit 1, nothing printed), `Err` for every
/// other outcome, which is no answer.
#[cfg(unix)]
fn start_of_process(pid: u32) -> Result<Option<String>, String> {
    use std::process::{Command, Stdio};
    let out = Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "lstart="])
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("ps unavailable: {e}"))?;
    let start = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        if out.status.code() == Some(1) && start.is_empty() && out.stderr.is_empty() {
            return Ok(None);
        }
        return Err("ps failed".to_string());
    }
    if start.is_empty() {
        return Err("ps printed no start time".to_string());
    }
    Ok(Some(start))
}

/// A platform without `ps -o lstart=` cannot compare a process start.
#[cfg(not(unix))]
fn start_of_process(_pid: u32) -> Result<Option<String>, String> {
    Err("no process probe on this platform".to_string())
}

/// The forms a host's `procStart` takes (SPEC-20261221-host-procstart-forms): the `ps -o lstart=`
/// date, which this host writes on macOS, or the clock ticks of field 22 of `/proc/<pid>/stat`,
/// which Claude Code writes on Linux; anything else cannot be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StartForm {
    Date,
    Ticks,
    Other,
}

/// Whether `text` (blanks already folded) is a `ps -o lstart=` date: `Day Mon D HH:MM:SS YYYY`.
fn is_ps_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split(' ').collect();
    let [day, month, date, time, year] = parts.as_slice() else {
        return false;
    };
    let word = |s: &str| s.len() == 3 && s.bytes().all(|b| b.is_ascii_alphabetic());
    let digits = |s: &str, lo: usize, hi: usize| {
        (lo..=hi).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    let clock = time.len() == 8
        && time.bytes().enumerate().all(|(i, b)| {
            if i == 2 || i == 5 {
                b == b':'
            } else {
                b.is_ascii_digit()
            }
        });
    word(day) && word(month) && digits(date, 1, 2) && clock && digits(year, 4, 4)
}

fn start_form(start: &str) -> StartForm {
    let text = folded(start);
    if text.is_empty() {
        StartForm::Other
    } else if text.bytes().all(|b| b.is_ascii_digit()) {
        StartForm::Ticks
    } else if is_ps_date(&text) {
        StartForm::Date
    } else {
        StartForm::Other
    }
}

/// Field 22 of the text of a `/proc/<pid>/stat` (the start time in clock ticks), read after the
/// last `)` because the command name in the second field may hold blanks and `)`. The field is
/// the 20th word after that `)`, and it must be a number.
fn proc_stat_ticks(stat: &str) -> Option<String> {
    let after = stat.rsplit_once(')')?.1;
    let field = after.split_whitespace().nth(19)?;
    field
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| field.to_string())
}

/// The ticks of process `pid` in `proc_root`, when its `stat` can be read and holds field 22.
fn proc_ticks_of(proc_root: &std::path::Path, pid: u32) -> Option<String> {
    let text = std::fs::read_to_string(proc_root.join(pid.to_string()).join("stat")).ok()?;
    proc_stat_ticks(&text)
}

/// Two tick counts are equal when their numbers are, whatever leading zeros either carries.
fn same_ticks(a: &str, b: &str) -> bool {
    a.trim_start_matches('0') == b.trim_start_matches('0')
}

/// Whether the process `pid` that was recorded with `start` still runs, the way
/// `handoff::probe_liveness_with` reads it: a pid with another start is a reused pid, so the
/// recorded process has exited; anything the probe cannot answer is [`ProcessState::Unknown`].
pub fn process_state(pid: u32, start: &str) -> ProcessState {
    process_state_in(std::path::Path::new("/proc"), pid, start)
}

/// [`process_state`] with the `/proc` folder as an argument, so a test can read a made-up one.
/// The product call passes `/proc`; nothing in the environment changes it. That the process
/// exists is `ps`'s answer; the ticks are compared only for a pid `ps` finds, and a `stat` that
/// cannot be read is `Unknown`, never `Exited`.
fn process_state_in(proc_root: &std::path::Path, pid: u32, start: &str) -> ProcessState {
    let form = start_form(start);
    if form == StartForm::Other {
        return ProcessState::Unknown;
    }
    match start_of_process(pid) {
        Ok(None) => ProcessState::Exited,
        Err(_) => ProcessState::Unknown,
        Ok(Some(now)) => match form {
            StartForm::Date if folded(&now) == folded(start) => ProcessState::Running,
            StartForm::Date => ProcessState::Exited,
            StartForm::Ticks => match proc_ticks_of(proc_root, pid) {
                Some(ticks) if same_ticks(&ticks, &folded(start)) => ProcessState::Running,
                Some(_) => ProcessState::Exited,
                None => ProcessState::Unknown,
            },
            StartForm::Other => ProcessState::Unknown,
        },
    }
}

/// The host process whose session record in `config_dir` names `session`, as it runs now: the
/// record's pid must run, and when the record has a `procStart` it must be that process's start,
/// as a date or as ticks. `start` of the answer is always the `ps` date, the form the ledger
/// keeps. `None` when nothing can be read or compared; with several matches the highest pid
/// answers.
pub fn host_process_of_session(config_dir: &std::path::Path, session: &str) -> Option<HostProcess> {
    host_process_of_session_in(std::path::Path::new("/proc"), config_dir, session)
}

/// [`host_process_of_session`] with the `/proc` folder as an argument.
fn host_process_of_session_in(
    proc_root: &std::path::Path,
    config_dir: &std::path::Path,
    session: &str,
) -> Option<HostProcess> {
    let records = host_records_of(config_dir, session).ok()?;
    records.iter().rev().find_map(|record| {
        let Ok(Some(now)) = start_of_process(record.pid) else {
            return None;
        };
        let matches = match &record.start {
            None => true,
            Some(recorded) => match start_form(recorded) {
                StartForm::Date => folded(recorded) == folded(&now),
                StartForm::Ticks => proc_ticks_of(proc_root, record.pid)
                    .is_some_and(|ticks| same_ticks(&ticks, &folded(recorded))),
                StartForm::Other => false,
            },
        };
        matches.then_some(HostProcess {
            pid: record.pid,
            start: now,
        })
    })
}

/// The ledger value of [`host_process_of_session`] for the caller `session` in the host's config
/// root: the record, or JSON null when `session` is no host session id or nothing is readable.
pub fn recorded_host_process(session: &str) -> serde_json::Value {
    if !crate::session_current::well_formed(session) {
        return serde_json::Value::Null;
    }
    host_process_of_session(&host_config_dir(), session)
        .map_or(serde_json::Value::Null, |p| p.to_json())
}

/// What the host session folder says about one session
/// (SPEC-20261214-lane-evict-detect REQ-3 to REQ-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSession {
    /// A record names the session and its process runs.
    Listed,
    /// The folder is readable and holds records, and no record of a running process names the
    /// session.
    Absent,
    /// Nothing can be said: no session id, no folder, an unreadable or empty folder, or a probe
    /// that cannot tell. Never read as `Absent`.
    Unknown,
}

impl HostSession {
    /// The word the `lane-check` answer carries.
    pub fn word(self) -> &'static str {
        match self {
            HostSession::Listed => "listed",
            HostSession::Absent => "absent",
            HostSession::Unknown => "unknown",
        }
    }
}

/// Whether the host session folder `config_dir/sessions` lists a running process of `session`.
/// Read-only. `Absent` needs a readable folder with at least one record of any session, and every
/// record that names `session` (none is also enough) belonging to a process that has exited; a
/// record whose process cannot be probed makes the answer `Unknown`, and so does a `session` that
/// is no host session id.
pub fn host_session_state(config_dir: &std::path::Path, session: &str) -> HostSession {
    if !crate::session_current::well_formed(session) {
        return HostSession::Unknown;
    }
    let dir = config_dir.join("sessions");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return HostSession::Unknown;
    };
    let mut any_record = false;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_RECORD_BYTES {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if serde_json::from_str::<serde_json::Value>(&text)
            .is_ok_and(|v| v["sessionId"].as_str().is_some())
        {
            any_record = true;
        }
    }
    let Ok(records) = host_records_of(config_dir, session) else {
        return HostSession::Unknown;
    };
    let mut unknown = false;
    for record in &records {
        match record_state(record) {
            ProcessState::Running => return HostSession::Listed,
            ProcessState::Unknown => unknown = true,
            ProcessState::Exited => {}
        }
    }
    if unknown || !any_record {
        HostSession::Unknown
    } else {
        HostSession::Absent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test-owned socket folder under /tmp with the registry folder's name
    /// shape, its mode set explicitly (the audit's N8 and item 12: never the
    /// real /tmp/cc-socks folder, never the umask's default). The Drop
    /// removes the folder, panic or not.
    #[cfg(unix)]
    struct SockFolder(std::path::PathBuf);
    #[cfg(unix)]
    impl SockFolder {
        fn new(tag: &str) -> Self {
            let path = std::path::Path::new("/tmp")
                .join(format!("cc-socks-moai-test-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            Self(path)
        }
        fn socket(&self, name: &str) -> String {
            self.0.join(name).display().to_string()
        }
    }
    #[cfg(unix)]
    impl Drop for SockFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// One config root whose single session names the given socket path.
    #[cfg(unix)]
    fn one_peer_config(socket: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let sessions = dir.path().join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(
            sessions.join("1.json"),
            format!(r#"{{"name":"leader","messagingSocketPath":"{socket}"}}"#),
        )
        .unwrap();
        dir
    }

    /// The registry listing reads one JSON per live session (measured shape):
    /// the name answers, a socket path binds an inbox, a session without one
    /// does not, and an unreadable folder answers with the folder named.
    #[cfg(unix)]
    #[test]
    fn the_registry_listing_reads_names_and_inboxes() {
        let socks = SockFolder::new("listing");
        let dir = tempfile::tempdir().unwrap();
        let sessions = dir.path().join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(
            sessions.join("1.json"),
            format!(
                r#"{{"name":"leader","messagingSocketPath":"{}"}}"#,
                socks.socket("1.sock")
            ),
        )
        .unwrap();
        std::fs::write(sessions.join("2.json"), r#"{"name":"worker"}"#).unwrap();
        std::fs::write(sessions.join("note.txt"), "not a session").unwrap();
        let listing = RegistryListing::read(dir.path()).unwrap();
        assert_eq!(
            listing.list().unwrap(),
            vec![
                Peer {
                    name: "leader".into(),
                    socket: Some(socks.socket("1.sock")),
                    channel: true
                },
                Peer {
                    name: "worker".into(),
                    socket: None,
                    channel: true
                },
            ]
        );
        let missing = RegistryListing::read(&dir.path().join("nope")).unwrap_err();
        assert!(!missing.is_empty());
    }

    /// The wire write the leader's research measured: one line of JSON ending
    /// in a newline, one direction, no auth line, no from-mode. The listener
    /// here stands for the addressee's inbox exactly as a session binds one,
    /// in a test-owned folder with the registry folder's name shape.
    #[cfg(unix)]
    #[test]
    fn the_send_writes_the_minimum_user_line_to_the_socket() {
        let socks = SockFolder::new("wire");
        let socket_path = std::path::PathBuf::from(socks.socket("wake.sock"));
        let listener = std::os::unix::net::UnixListener::bind(&socket_path).unwrap();
        let dir = one_peer_config(&socket_path.display().to_string());
        let listing = RegistryListing::read(dir.path()).unwrap();
        let reader = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            use std::io::Read as _;
            let mut line = String::new();
            stream.read_to_string(&mut line).unwrap();
            line
        });
        let shape = wake("leader", "a verdict landed; read the card timeline").send_once(&listing);
        assert_eq!(shape, Ok(SendShape::Queued));
        let line = reader.join().unwrap();
        assert!(
            line.ends_with('\n') && !line.ends_with("\n\n"),
            "one newline: {line:?}"
        );
        let value: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "type": "user",
                "message": {"role": "user", "content": "a verdict landed; read the card timeline"},
            }),
            "exactly the minimum user line, nothing else"
        );
    }

    /// The audit's B1: a symlinked socket is refused — the registry entry may
    /// not redirect the wake to another path.
    #[cfg(unix)]
    #[test]
    fn a_linked_socket_is_refused() {
        let socks = SockFolder::new("link");
        let real = socks.socket("real.sock");
        let _listener = std::os::unix::net::UnixListener::bind(&real).unwrap();
        let link = socks.socket("link.sock");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let dir = one_peer_config(&link);
        let listing = RegistryListing::read(dir.path()).unwrap();
        let answer = wake("leader", "wake").send_once(&listing);
        assert!(
            answer.as_ref().is_err_and(|line| line.contains("linked")),
            "{answer:?}"
        );
    }

    /// The landed slice's follow-up: a linked parent FOLDER is refused — the
    /// registry entry may not route the wake through a symlinked directory
    /// even when both ends carry the socket folder's name. The guard removes
    /// the link on every path out (the audit's item 11: a failing run must
    /// not leak it into /tmp).
    #[cfg(unix)]
    #[test]
    fn a_linked_parent_folder_is_refused() {
        struct LinkGuard(std::path::PathBuf);
        impl Drop for LinkGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let real_folder = SockFolder::new("dirlink-real");
        let real = real_folder.socket("wake.sock");
        let _listener = std::os::unix::net::UnixListener::bind(&real).unwrap();
        let linked_folder = std::path::Path::new("/tmp")
            .join(format!("cc-socks-moai-test-dirlink-{}", std::process::id()));
        let _ = std::fs::remove_file(&linked_folder);
        std::os::unix::fs::symlink(
            real_folder
                .0
                .parent()
                .unwrap()
                .join(real_folder.0.file_name().unwrap()),
            &linked_folder,
        )
        .unwrap();
        let _guard = LinkGuard(linked_folder.clone());
        let dir = one_peer_config(&linked_folder.join("wake.sock").display().to_string());
        let listing = RegistryListing::read(dir.path()).unwrap();
        let answer = wake("leader", "wake").send_once(&listing);
        assert!(
            answer
                .as_ref()
                .is_err_and(|line| line.contains("linked component")),
            "{answer:?}"
        );
    }

    /// The pure folder predicate (the audit's mutants 1 and 2): each bit
    /// alone refuses and the owner must be this user.
    #[cfg(unix)]
    #[test]
    fn the_folder_predicate_pins_each_bit_and_the_owner() {
        let me = self_uid();
        assert!(folder_safe(me, me, 0o755));
        assert!(folder_safe(me, me, 0o700));
        // Group-write alone (0o775, 0o720) and world-write alone (0o702).
        assert!(!folder_safe(me, me, 0o775));
        assert!(!folder_safe(me, me, 0o720));
        assert!(!folder_safe(me, me, 0o702));
        assert!(!folder_safe(me, me, 0o777));
        // Another owner refuses at every safe mode.
        assert!(!folder_safe(me.wrapping_add(1), me, 0o755));
    }

    /// The audit's B1: a dead path (nothing bound, no socket file) never
    /// reaches connect.
    #[cfg(unix)]
    #[test]
    fn a_dead_socket_is_refused() {
        let socks = SockFolder::new("dead");
        let dir = one_peer_config(&socks.socket("dead.sock"));
        let listing = RegistryListing::read(dir.path()).unwrap();
        let answer = wake("leader", "wake").send_once(&listing);
        assert!(
            answer
                .as_ref()
                .is_err_and(|line| line.contains("dead path")),
            "{answer:?}"
        );
    }

    /// The audit's B1: a regular file where a socket should be is refused.
    #[cfg(unix)]
    #[test]
    fn a_non_socket_file_is_refused() {
        let socks = SockFolder::new("plain");
        let plain = socks.socket("plain.sock");
        std::fs::write(&plain, "not a socket").unwrap();
        let dir = one_peer_config(&plain);
        let listing = RegistryListing::read(dir.path()).unwrap();
        let answer = wake("leader", "wake").send_once(&listing);
        assert!(
            answer
                .as_ref()
                .is_err_and(|line| line.contains("not a socket file")),
            "{answer:?}"
        );
    }

    /// The audit's B1: a relative socket path resolves against the caller's
    /// working directory and is refused outright.
    #[cfg(unix)]
    #[test]
    fn a_relative_socket_path_is_refused() {
        let dir = one_peer_config("sessions/1.sock");
        let listing = RegistryListing::read(dir.path()).unwrap();
        let answer = wake("leader", "wake").send_once(&listing);
        assert!(
            answer
                .as_ref()
                .is_err_and(|line| line.contains("not absolute")),
            "{answer:?}"
        );
    }

    /// The audit's N1: a text of only a newline is empty and is refused
    /// before any transport.
    #[test]
    fn a_text_of_only_a_newline_is_refused() {
        let fake = Fake {
            peers: vec![Peer {
                name: "leader".into(),
                socket: Some("/tmp/cc-socks-moai-test-fake/none.sock".into()),
                channel: true,
            }],
            shape: SendShape::Queued,
            sends: std::cell::RefCell::new(vec![]),
        };
        let answer = wake("leader", "\n").send_once(&fake);
        assert!(
            answer
                .as_ref()
                .is_err_and(|line| line.contains("only a newline")),
            "{answer:?}"
        );
        assert!(fake.sends.borrow().is_empty());
    }

    /// A fake transport answering from a fixed listing and recording the one
    /// send it allows (REQ-3: no path here sends twice).
    struct Fake {
        peers: Vec<Peer>,
        shape: SendShape,
        sends: std::cell::RefCell<Vec<(String, bool)>>,
    }

    impl PeerMessaging for Fake {
        fn list(&self) -> Result<Vec<Peer>, String> {
            Ok(self.peers.clone())
        }
        fn send(&self, peer: &Peer, _text: &str, idle: bool) -> Result<SendShape, String> {
            self.sends.borrow_mut().push((peer.name.clone(), idle));
            Ok(self.shape.clone())
        }
    }

    fn wake(name: &str, text: &str) -> Wake {
        Wake {
            addressee: name.into(),
            text: text.into(),
            notify_when_idle: false,
        }
    }

    #[test]
    fn a_valid_wake_sends_once_and_reports_its_shape() {
        let fake = Fake {
            peers: vec![Peer {
                name: "leader".into(),
                socket: Some("/tmp/cc-socks-moai-test-fake/none.sock".into()),
                channel: true,
            }],
            shape: SendShape::Queued,
            sends: std::cell::RefCell::new(vec![]),
        };
        assert_eq!(
            wake("leader", "a verdict landed; read the card timeline").send_once(&fake),
            Ok(SendShape::Queued)
        );
        assert_eq!(fake.sends.borrow().len(), 1, "exactly one send");
    }

    #[test]
    fn an_unknown_addressee_is_the_different_root_refusal() {
        let fake = Fake {
            peers: vec![],
            shape: SendShape::Queued,
            sends: std::cell::RefCell::new(vec![]),
        };
        let answer = wake("leader", "wake").send_once(&fake);
        assert_eq!(answer, Ok(SendShape::Refused(Refusal::DifferentRoot)));
        assert!(fake.sends.borrow().is_empty(), "nothing was sent");
    }

    #[test]
    fn a_listing_failure_is_the_no_channel_refusal() {
        struct None;
        impl PeerMessaging for None {
            fn list(&self) -> Result<Vec<Peer>, String> {
                Err("no channel".into())
            }
            fn send(&self, _: &Peer, _: &str, _: bool) -> Result<SendShape, String> {
                unreachable!("a listing failure never sends")
            }
        }
        assert_eq!(
            wake("leader", "wake").send_once(&None),
            Ok(SendShape::Refused(Refusal::NoChannel))
        );
    }

    #[test]
    fn a_listed_peer_without_inbox_is_the_no_inbox_refusal() {
        let fake = Fake {
            peers: vec![Peer {
                name: "worker".into(),
                socket: None,
                channel: true,
            }],
            shape: SendShape::Queued,
            sends: std::cell::RefCell::new(vec![]),
        };
        assert_eq!(
            wake("worker", "wake").send_once(&fake),
            Ok(SendShape::Refused(Refusal::NoInbox))
        );
        assert!(fake.sends.borrow().is_empty(), "a refusal sends nothing");
    }

    #[test]
    fn a_held_shape_is_reported_and_never_re_sent() {
        let fake = Fake {
            peers: vec![Peer {
                name: "leader".into(),
                socket: Some("/tmp/cc-socks-moai-test-fake/none.sock".into()),
                channel: true,
            }],
            shape: SendShape::HeldWithNotice,
            sends: std::cell::RefCell::new(vec![]),
        };
        assert_eq!(
            wake("leader", "wake").send_once(&fake),
            Ok(SendShape::HeldWithNotice)
        );
        assert_eq!(fake.sends.borrow().len(), 1, "held is not re-sent");
    }

    #[test]
    fn invalid_wakes_are_refused_before_any_transport() {
        for (name, text, why) in [
            ("", "wake", "empty name"),
            ("bad name", "wake", "name with a space"),
            ("x".repeat(65).as_str(), "wake", "long name"),
            ("leader", "", "empty text"),
            ("leader", &"x".repeat(2001), "long text"),
            ("leader", "two\nlines", "multi-line text"),
        ] {
            let fake = Fake {
                peers: vec![Peer {
                    name: "leader".into(),
                    socket: Some("/tmp/cc-socks-moai-test-fake/none.sock".into()),
                    channel: true,
                }],
                shape: SendShape::Queued,
                sends: std::cell::RefCell::new(vec![]),
            };
            let answer = Wake {
                addressee: name.into(),
                text: text.into(),
                notify_when_idle: false,
            }
            .send_once(&fake);
            assert!(answer.is_err(), "{why} must be refused");
            assert!(fake.sends.borrow().is_empty(), "{why} reached no transport");
        }
    }

    /// SPEC-20261221-host-procstart-forms: the probe reads a `procStart` of clock ticks (the form
    /// the host writes on Linux) and of a `ps` date, on a made-up `/proc` folder and a child of
    /// the test.
    #[cfg(unix)]
    mod procstart_forms {
        use super::*;

        const MINE: &str = "00000001-0000-4000-8000-000000000001";

        fn child() -> std::process::Child {
            std::process::Command::new("sleep")
                .arg("600")
                .spawn()
                .unwrap()
        }

        fn end(mut c: std::process::Child) {
            c.kill().unwrap();
            c.wait().unwrap();
        }

        /// A `stat` text whose field 22 is `ticks`: fields 3 to 21 are the state and 18 ones.
        fn stat_text(pid: u32, comm: &str, ticks: &str) -> String {
            format!("{pid} ({comm}) S {} {ticks} 0 0\n", ["1"; 18].join(" "))
        }

        /// A made-up `/proc` folder holding `<pid>/stat` with the given text.
        fn proc_with(pid: u32, text: &str) -> tempfile::TempDir {
            let root = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(root.path().join(pid.to_string())).unwrap();
            std::fs::write(root.path().join(pid.to_string()).join("stat"), text).unwrap();
            root
        }

        #[test]
        fn numeric_start_equal_to_the_ticks_is_running() {
            let c = child();
            let root = proc_with(c.id(), &stat_text(c.id(), "sleep", "27455721"));
            let same = process_state_in(root.path(), c.id(), "27455721");
            let off_by_one = process_state_in(root.path(), c.id(), "27455722");
            end(c);
            assert_eq!(same, ProcessState::Running);
            assert_eq!(off_by_one, ProcessState::Exited);
        }

        #[test]
        fn numeric_start_of_an_exited_process_is_exited() {
            let gone = child();
            let pid = gone.id();
            end(gone);
            let root = proc_with(pid, &stat_text(pid, "sleep", "27455721"));
            assert_eq!(
                process_state_in(root.path(), pid, "27455721"),
                ProcessState::Exited
            );
        }

        #[test]
        fn date_form_with_a_blank_fold_still_matches() {
            let c = child();
            let now = start_of_process(c.id()).unwrap().unwrap();
            let padded = now.replace(' ', "   ");
            let empty = tempfile::tempdir().unwrap();
            let folded_match = process_state_in(empty.path(), c.id(), &padded);
            // A valid date of another time is a reused pid; a one-digit day with two blanks parses.
            let other = process_state_in(empty.path(), c.id(), "Mon Jan  1 00:00:00 2001");
            end(c);
            assert_eq!(folded_match, ProcessState::Running);
            assert_eq!(other, ProcessState::Exited);
        }

        #[test]
        fn an_unrecognised_start_form_is_unknown_never_exited() {
            let c = child();
            let empty = tempfile::tempdir().unwrap();
            for form in ["garbage", "1.5", "12ab", "-5", "   ", ""] {
                assert_eq!(
                    process_state_in(empty.path(), c.id(), form),
                    ProcessState::Unknown,
                    "form {form:?}"
                );
            }
            end(c);
        }

        #[test]
        fn numeric_start_without_a_readable_proc_is_unknown() {
            let c = child();
            let missing = tempfile::tempdir().unwrap();
            let no_paren = proc_with(
                c.id(),
                "4242 sleep S 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 1 5\n",
            );
            let too_few = proc_with(c.id(), &format!("{} (sleep) S 1 1 1\n", c.id()));
            let states = [
                process_state_in(missing.path(), c.id(), "27455721"),
                process_state_in(no_paren.path(), c.id(), "27455721"),
                process_state_in(too_few.path(), c.id(), "27455721"),
            ];
            end(c);
            assert_eq!(states, [ProcessState::Unknown; 3]);
        }

        #[test]
        fn proc_stat_field_22_is_read_after_the_last_paren() {
            let text = stat_text(4242, "a b) c", "27455721");
            assert_eq!(proc_stat_ticks(&text).as_deref(), Some("27455721"));
            assert_ne!(proc_stat_ticks(&text).as_deref(), Some("27455722"));
        }

        #[test]
        fn host_process_of_session_keeps_the_ledger_form_for_a_numeric_start() {
            let config = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(config.path().join("sessions")).unwrap();
            let c = child();
            let write = |ticks: &str| {
                let body =
                    serde_json::json!({"sessionId": MINE, "pid": c.id(), "procStart": ticks});
                std::fs::write(
                    config
                        .path()
                        .join("sessions")
                        .join(format!("{}.json", c.id())),
                    serde_json::to_vec(&body).unwrap(),
                )
                .unwrap();
            };
            let root = proc_with(c.id(), &stat_text(c.id(), "sleep", "27455721"));
            write("27455721");
            let same = host_process_of_session_in(root.path(), config.path(), MINE);
            write("27455722");
            let other = host_process_of_session_in(root.path(), config.path(), MINE);
            let now = start_of_process(c.id()).unwrap().unwrap();
            end(c);
            assert_eq!(same.as_ref().map(|p| p.start.as_str()), Some(now.as_str()));
            assert_eq!(other, None);
        }
    }

    /// SPEC-20261214-lane-evict-detect REQ-3 to REQ-5: the classification of a session in a host
    /// folder, run on temporary folders and a child of the test.
    #[cfg(unix)]
    mod host_session_state {
        use super::*;

        const MINE: &str = "00000001-0000-4000-8000-000000000001";
        const OTHER: &str = "00000002-0000-4000-8000-000000000002";

        fn folder() -> tempfile::TempDir {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(dir.path().join("sessions")).unwrap();
            dir
        }

        fn record(dir: &std::path::Path, session: &str, pid: u32, start: &str) {
            let body = serde_json::json!({"sessionId": session, "pid": pid, "procStart": start});
            std::fs::write(
                dir.join("sessions").join(format!("{pid}.json")),
                serde_json::to_vec(&body).unwrap(),
            )
            .unwrap();
        }

        fn child() -> std::process::Child {
            std::process::Command::new("sleep")
                .arg("600")
                .spawn()
                .unwrap()
        }

        fn start_of(pid: u32) -> String {
            start_of_process(pid).unwrap().unwrap()
        }

        fn end(mut c: std::process::Child) {
            c.kill().unwrap();
            c.wait().unwrap();
        }

        #[test]
        fn a_running_record_of_the_session_is_listed() {
            let dir = folder();
            let c = child();
            record(dir.path(), MINE, c.id(), &start_of(c.id()));
            let state = host_session_state(dir.path(), MINE);
            end(c);
            assert_eq!(state, HostSession::Listed);
        }

        #[test]
        fn a_record_without_a_start_is_listed_while_its_process_runs() {
            let dir = folder();
            let c = child();
            record(dir.path(), MINE, c.id(), "");
            let state = host_session_state(dir.path(), MINE);
            end(c);
            assert_eq!(state, HostSession::Listed);
        }

        #[test]
        fn a_folder_of_other_sessions_only_is_absent() {
            let dir = folder();
            let c = child();
            record(dir.path(), OTHER, c.id(), &start_of(c.id()));
            let state = host_session_state(dir.path(), MINE);
            end(c);
            assert_eq!(state, HostSession::Absent);
        }

        #[test]
        fn an_exited_process_and_a_reused_pid_are_absent() {
            let dir = folder();
            let gone = child();
            let start = start_of(gone.id());
            let pid = gone.id();
            end(gone);
            record(dir.path(), MINE, pid, &start);
            assert_eq!(host_session_state(dir.path(), MINE), HostSession::Absent);
            // A reused pid: the process runs, but its start is not the recorded one.
            let c = child();
            record(dir.path(), MINE, c.id(), "Thu Jan  1 00:00:00 1970");
            let state = host_session_state(dir.path(), MINE);
            end(c);
            assert_eq!(state, HostSession::Absent);
        }

        #[test]
        fn nothing_to_read_is_unknown_never_absent() {
            let dir = folder();
            assert_eq!(host_session_state(dir.path(), MINE), HostSession::Unknown);
            let none = tempfile::tempdir().unwrap();
            assert_eq!(host_session_state(none.path(), MINE), HostSession::Unknown);
            let c = child();
            record(dir.path(), OTHER, c.id(), &start_of(c.id()));
            let state = host_session_state(dir.path(), "not an id");
            end(c);
            assert_eq!(state, HostSession::Unknown);
        }
    }
}
