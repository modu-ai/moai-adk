//! Claude Code adapter (Issue #1992, 02-B). `doctor`, `projection` and `settings_plan` only
//! read; `settings_apply` is the one function that writes (a project's `.claude/settings.json`
//! and its ownership receipt).
//!
//! `doctor` predicts whether Claude Code reads a project's `AGENTS.md`, following the rules
//! of https://code.claude.com/docs/en/memory (read 2026-11-08): direct reading needs v2.1.277
//! or later; a `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` in the working directory
//! or above suppresses it under the default `claude-md-or-agents-md`, except the user's own
//! `~/.claude/CLAUDE.md`; the `pluginConfigs.<id>.options.instructionFiles` entry is honoured
//! only in user, `--settings` and managed settings, never in project settings; the plugin id
//! is `cc-plugin-agents-md@builtin` from v2.1.285, which still reads the older
//! `agents-md@builtin`, and only `agents-md@builtin` before.
//! The result is a prediction from files and settings; whether a session actually loaded the
//! file is `host_loaded: not_run` until a session receipt exists.
//!
//! `projection` renders the Claude copy of the common package's `SKILL.md` (REQ-02B-01/03):
//! the body stays byte-identical to the canonical one and the frontmatter only gains fields
//! from the Claude allow-list (https://code.claude.com/docs/en/skills, read 2026-11-08).
use serde_json::{json, Map, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;

pub const MIN_AGENTS_VERSION: (u32, u32, u32) = (2, 1, 277);
const PLUGIN_ID_SINCE: (u32, u32, u32) = (2, 1, 285);
/// Files that suppress direct `AGENTS.md` reading under the default setting.
const SUPPRESSING: [&str; 3] = ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"];
const AGENTS_FILES: [&str; 2] = ["AGENTS.md", ".claude/AGENTS.md"];
/// Upper bound on bytes read from one CLAUDE file or settings file.
const READ_LIMIT: u64 = 4 * 1024 * 1024;
const VERSION_OUTPUT_LIMIT: usize = 4096;

fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let token = text.split_whitespace().next()?;
    let mut parts = token.split('.').map(|p| p.parse::<u32>().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

/// How long `claude --version` may run before the probe gives up (#2349).
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
const VERSION_GROUP_KILLER: &str = "/bin/kill";

/// Outcome of the `claude --version` probe.
pub(crate) enum VersionProbe {
    Found((u32, u32, u32)),
    NoVersion,
    TimedOut { group_signal_sent: bool },
}

/// The leader has not been reaped at any call site, keeping its group id reserved.
fn stop_version_probe(child: &mut std::process::Child, _group_kill_program: &Path) -> bool {
    #[cfg(unix)]
    let group_signal_sent = Command::new(_group_kill_program)
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    #[cfg(not(unix))]
    let group_signal_sent = false;
    let _ = child.kill();
    let _ = child.wait();
    group_signal_sent
}

/// Stops a child that was started in its own process group (`process_group(0)`) and has run out
/// of time: the group is signalled before the leader is reaped, as the version probe does, so a
/// descendant does not outlive it. Returns whether the signal command acknowledged the request.
pub(crate) fn stop_process_group(child: &mut std::process::Child) -> bool {
    stop_version_probe(child, Path::new(VERSION_GROUP_KILLER))
}

fn timeout_reason(group_signal_sent: bool) -> &'static str {
    if group_signal_sent {
        "claude --version timed out after 5 s; process-group SIGKILL was acknowledged"
    } else {
        "claude --version timed out after 5 s; process-group termination was not confirmed"
    }
}

/// The native install command of Claude Code for Windows PowerShell (https://code.claude.com/docs/en/setup.md,
/// "Install Claude Code", read 2026-11-28).
pub const WINDOWS_INSTALL_COMMAND: &str = "irm https://claude.ai/install.ps1 | iex";

/// The last part of a path as text, split at `/` and at `\`, so a Windows path is read the same
/// way on every platform.
fn leaf(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The endings a path's last part can have for Windows, lower-cased: Windows drops the trailing
/// dots and spaces of a file name (`claude.cmd.` is `claude.cmd`), and a data stream
/// (`claude.cmd:s`, `claude.cmd::$DATA`) names the file before the colon, so the part is read
/// both whole and cut at its first colon.
fn endings(path: &str) -> [Option<String>; 2] {
    let leaf = leaf(path);
    let read = |part: &str| {
        part.trim_end_matches(['.', ' '])
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
    };
    [read(leaf), read(leaf.split(':').next().unwrap_or(leaf))]
}

/// What a name is on Windows: a shim when any reading of it ends in `.cmd` or `.bat` (a shim
/// wins over an `.exe` ending, as in `x.exe:y.cmd`), a native executable when one ends in
/// `.exe`, anything else otherwise.
#[derive(PartialEq)]
enum Kind {
    Shim,
    Exe,
    Other,
}

fn kind(path: &str) -> Kind {
    let read = endings(path);
    let any = |wanted: &[&str]| read.iter().flatten().any(|e| wanted.contains(&e.as_str()));
    if any(&["cmd", "bat"]) {
        Kind::Shim
    } else if any(&["exe"]) {
        Kind::Exe
    } else {
        Kind::Other
    }
}

fn refuse_quote(shown: &str) -> String {
    format!(
        "refusing to start {shown}: the name holds a quote, which cmd.exe would read again; use \
         the path of a native claude.exe, installed with `{WINDOWS_INSTALL_COMMAND}`"
    )
}

fn refuse_shim(shown: &str) -> String {
    format!(
        "refusing to start {shown}: Windows runs .bat and .cmd files through cmd.exe, which cannot \
         escape arguments safely; install Claude Code natively with `{WINDOWS_INSTALL_COMMAND}` \
         (https://code.claude.com/docs/en/agent-sdk/troubleshooting.md, \"Refusing to execute batch \
         script\")"
    )
}

/// The program moai starts for Claude Code (SPEC-20261122-host-small-fixes REQ-1, REQ-2).
///
/// On Windows only a native `claude.exe` is started, never a `.cmd` or `.bat` file: a name that
/// holds a quote is refused; a name that ends in `.cmd` or `.bat`, read as Windows reads it (see
/// [`endings`]), is refused; a name that ends in `.exe` is kept; for any other name
/// `files` (what it resolves to, in search order, see [`candidates_in`]) decides: the first
/// `.exe` wins whatever shims come before it, a list with only shims is refused, and an empty
/// list leaves the name to the start itself, whose error names it. On every other target the
/// name is returned as given. The target is an argument so every branch runs on every platform.
pub fn choose_program(name: &str, windows: bool, files: &[PathBuf]) -> Result<PathBuf> {
    if !windows {
        return Ok(PathBuf::from(name));
    }
    if name.contains('"') {
        return Err(refuse_quote(name));
    }
    match kind(name) {
        Kind::Shim => return Err(refuse_shim(name)),
        Kind::Exe => return Ok(PathBuf::from(name)),
        Kind::Other => {}
    }
    let mut shim: Option<&PathBuf> = None;
    for file in files {
        match kind(&file.to_string_lossy()) {
            Kind::Exe => return Ok(file.clone()),
            Kind::Shim => shim = shim.or(Some(file)),
            Kind::Other => {}
        }
    }
    match shim {
        Some(file) => Err(refuse_shim(&file.to_string_lossy())),
        None => Ok(PathBuf::from(name)),
    }
}

/// The files `name` can resolve to, in search order, that exist: for a bare name each folder of
/// `dirs` in turn, for a name with a folder part the folder it names; in each place `.exe`, then
/// `.cmd`, then `.bat` is tried (the official pages do not state the order Windows uses, so this
/// is moai's own: a native executable first). A longer name that only starts like `name` is not
/// mistaken for it, and a folder named like a file does not count.
pub fn candidates_in(dirs: &[PathBuf], name: &str) -> Vec<PathBuf> {
    let bases: Vec<String> = if name.contains(['/', '\\']) {
        vec![name.to_string()]
    } else {
        dirs.iter()
            .map(|d| d.join(name).to_string_lossy().into_owned())
            .collect()
    };
    let mut found = Vec::new();
    for base in bases {
        for ending in ["exe", "cmd", "bat"] {
            let candidate = PathBuf::from(format!("{base}.{ending}"));
            if candidate.is_file() {
                found.push(candidate);
            }
        }
    }
    found
}

/// The folders of a `PATH` value, in order, without the empty entries (`;;`, a trailing `;`):
/// an empty entry is not a folder, would read as the current folder, and `resolve_program` of
/// `src/headless_run.rs` skips it too. A relative entry such as `.` stays, as on Windows.
pub fn path_dirs(path: &std::ffi::OsStr) -> Vec<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .collect()
}

/// [`start_program`] with the target and the `PATH` value as arguments, so every branch runs on
/// every platform: off Windows the name as given; on Windows [`choose_program`] over the files
/// the `PATH` folders hold for the name.
pub fn start_program_in(
    name: &str,
    windows: bool,
    path: Option<&std::ffi::OsStr>,
) -> Result<PathBuf> {
    if !windows {
        return Ok(PathBuf::from(name));
    }
    let dirs = path.map(path_dirs).unwrap_or_default();
    choose_program(name, true, &candidates_in(&dirs, name))
}

/// What both places that start Claude Code call: the program for `name` on this platform.
pub fn start_program(name: &str) -> Result<PathBuf> {
    start_program_in(name, cfg!(windows), std::env::var_os("PATH").as_deref())
}

/// `claude --version` with a fixed argv, bounded by `VERSION_TIMEOUT`. The probe runs in
/// its own process group; timeout cleanup signals the group before reaping its
/// leader and reports whether the system signal command acknowledged the request.
pub(crate) fn claude_version() -> VersionProbe {
    // On Windows a `.cmd` or `.bat` file is never started (REQ-1, REQ-2): no version is read.
    let Ok(program) = start_program("claude") else {
        return VersionProbe::NoVersion;
    };
    let mut cmd = Command::new(program);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let Ok(mut child) = cmd.spawn() else {
        return VersionProbe::NoVersion;
    };
    let stdout = child.stdout.take();
    let (tx, rx) = mpsc::channel();
    // Read on its own thread so the wait below stays bounded.
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(pipe) = stdout {
            let _ = pipe
                .take(VERSION_OUTPUT_LIMIT as u64 + 1)
                .read_to_end(&mut buf);
        }
        let _ = tx.send(buf);
    });
    let deadline = Instant::now() + VERSION_TIMEOUT;
    // Wait for stdout before reaping the leader: a launcher may exit while a
    // descendant still holds the pipe, and its process group must remain reserved.
    let out = match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(out) => out,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            let group_signal_sent = stop_version_probe(&mut child, Path::new(VERSION_GROUP_KILLER));
            return VersionProbe::TimedOut { group_signal_sent };
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            stop_version_probe(&mut child, Path::new(VERSION_GROUP_KILLER));
            return VersionProbe::NoVersion;
        }
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => break None,
            Err(_) => {
                stop_version_probe(&mut child, Path::new(VERSION_GROUP_KILLER));
                return VersionProbe::NoVersion;
            }
        }
    };
    let Some(status) = status else {
        let group_signal_sent = stop_version_probe(&mut child, Path::new(VERSION_GROUP_KILLER));
        return VersionProbe::TimedOut { group_signal_sent };
    };
    if !status.success() || out.len() > VERSION_OUTPUT_LIMIT {
        return VersionProbe::NoVersion;
    }
    match std::str::from_utf8(&out).ok().and_then(parse_version) {
        Some(v) => VersionProbe::Found(v),
        None => VersionProbe::NoVersion,
    }
}

fn read_bounded(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(READ_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= READ_LIMIT).then_some(bytes)
}

fn text(p: &Path) -> Result<String> {
    p.to_str()
        .map(str::to_string)
        .ok_or_else(|| "non UTF-8 path".into())
}

/// Every existing file named in `names` in `start` and each directory above it.
fn found_upward(start: &Path, names: &[&str]) -> Vec<PathBuf> {
    start
        .ancestors()
        .flat_map(|dir| names.iter().map(move |n| dir.join(n)))
        .filter(|p| p.is_file())
        .collect()
}

/// The line without its inline code spans: text between a backtick and the next one is
/// dropped, and an unclosed span drops the rest of the line.
fn outside_code_spans(line: &str) -> String {
    line.split('`').step_by(2).collect::<Vec<_>>().join(" ")
}

/// True when the file holds an `@...AGENTS.md` import outside code fences and code spans.
pub(crate) fn imports_agents(path: &Path) -> bool {
    let Some(bytes) = read_bounded(path) else {
        return false;
    };
    let mut fenced = false;
    String::from_utf8_lossy(&bytes).lines().any(|line| {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            return false;
        }
        !fenced
            && outside_code_spans(line)
                .split_whitespace()
                .any(|t| t.starts_with('@') && t.ends_with("AGENTS.md"))
    })
}

/// The user-settings `instructionFiles` value under the first of `plugin_ids` that has one:
/// `Ok(None)` when absent, `Err` when the file cannot be read as JSON.
fn user_instruction_files(home: &Path, plugin_ids: &[&str]) -> Result<Option<String>> {
    // The user's settings sit in the Claude folder (`CLAUDE_CONFIG_DIR` or `~/.claude`, C-79).
    let path =
        crate::host_home::resolve(crate::host_home::Host::Claude, home)?.join("settings.json");
    if fs::symlink_metadata(&path).is_err() {
        return Ok(None);
    }
    let bytes = read_bounded(&path).ok_or("user settings unreadable")?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| "user settings are not JSON")?;
    for id in plugin_ids {
        match &v["pluginConfigs"][*id]["options"]["instructionFiles"] {
            Value::Null => continue,
            Value::String(s) => return Ok(Some(s.clone())),
            _ => return Err("instructionFiles is not a string".into()),
        }
    }
    Ok(None)
}

fn paths(list: &[PathBuf]) -> Result<Value> {
    Ok(json!(list
        .iter()
        .map(|p| text(p))
        .collect::<Result<Vec<_>>>()?))
}

/// Predicts AGENTS.md loading for a session started in `project`. Never writes. `Err` only
/// for an unusable input path; everything else is a typed status.
pub fn doctor(project: &Path) -> Result<Value> {
    let meta = fs::symlink_metadata(project).map_err(|_| "path unavailable")?;
    if meta.file_type().is_symlink() {
        return Err("path is a symlink; refused".into());
    }
    if !meta.is_dir() {
        return Err("path must be a directory".into());
    }
    let dir = fs::canonicalize(project).map_err(|_| "path unavailable")?;
    let home = std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    // The user's own CLAUDE.md (in `CLAUDE_CONFIG_DIR` or `~/.claude`, C-79) loads alongside
    // AGENTS.md and does not suppress it.
    let user_claude = home
        .as_ref()
        .and_then(|h| fs::canonicalize(h).ok())
        .and_then(|h| crate::host_home::resolve(crate::host_home::Host::Claude, &h).ok())
        .map(|dir| fs::canonicalize(&dir).unwrap_or(dir).join("CLAUDE.md"));
    let agents = found_upward(&dir, &AGENTS_FILES);
    let claude_files: Vec<PathBuf> = found_upward(&dir, &SUPPRESSING)
        .into_iter()
        .filter(|p| Some(p) != user_claude.as_ref())
        .collect();
    let importing: Vec<PathBuf> = claude_files
        .iter()
        .filter(|p| imports_agents(p))
        .cloned()
        .collect();
    let probe = claude_version();
    let version = match probe {
        VersionProbe::Found(v) => Some(v),
        VersionProbe::NoVersion | VersionProbe::TimedOut { .. } => None,
    };
    let mut out = json!({
        "agents_md_status": "unknown",
        "reason": null,
        "load_path": null,
        "claude_version": version.map(|(a, b, c)| format!("{a}.{b}.{c}")),
        "minimum_version": "2.1.277",
        "agents_md_files": paths(&agents)?,
        "suppressing_files": paths(&claude_files)?,
        "importing_files": paths(&importing)?,
        "instruction_files": null,
        "instruction_files_source": null,
        "managed_settings": "not_checked",
        "suggestions": [],
        "basis": "predicted",
        "host_loaded": "not_run",
        "writes": false,
    });
    let set = |out: &mut Value, status: &str, reason: &str| {
        out["agents_md_status"] = json!(status);
        out["reason"] = json!(reason);
    };
    let Some(version) = version else {
        let reason = match probe {
            VersionProbe::TimedOut { group_signal_sent } => timeout_reason(group_signal_sent),
            _ => "claude --version gave no version",
        };
        set(&mut out, "unknown", reason);
        return Ok(out);
    };
    if version < MIN_AGENTS_VERSION {
        set(
            &mut out,
            "unsupported_version",
            "AGENTS.md reading needs 2.1.277 or later",
        );
        return Ok(out);
    }
    let plugin_ids: &[&str] = if version >= PLUGIN_ID_SINCE {
        &["cc-plugin-agents-md@builtin", "agents-md@builtin"]
    } else {
        &["agents-md@builtin"]
    };
    let setting = match &home {
        Some(home) => match user_instruction_files(home, plugin_ids) {
            Ok(s) => s,
            Err(e) => {
                set(&mut out, "unknown", &e);
                return Ok(out);
            }
        },
        None => None,
    };
    out["instruction_files_source"] = json!(if setting.is_some() {
        "user_settings"
    } else {
        "default"
    });
    let setting = setting.unwrap_or_else(|| "claude-md-or-agents-md".into());
    out["instruction_files"] = json!(setting);
    if agents.is_empty() {
        set(
            &mut out,
            "unknown",
            "no AGENTS.md in the directory or above",
        );
        return Ok(out);
    }
    match setting.as_str() {
        "claude-md-and-agents-md" => {
            out["agents_md_status"] = json!("loaded");
            out["load_path"] = json!("direct");
        }
        "claude-md-or-agents-md" if claude_files.is_empty() => {
            out["agents_md_status"] = json!("loaded");
            out["load_path"] = json!("direct");
        }
        "claude-md-or-agents-md" if !importing.is_empty() => {
            out["agents_md_status"] = json!("loaded");
            out["load_path"] = json!("import");
        }
        "claude-md-or-agents-md" => {
            set(
                &mut out,
                "suppressed_by_claude_md",
                "a CLAUDE file in the directory or above takes precedence",
            );
            // Proposals only (REQ-02B-05): nothing is applied.
            out["suggestions"] = json!([
                "move the text of your AGENTS.md into CLAUDE.md (for a file of this project, /moai update offers the pick `move`)",
            ]);
        }
        "claude-md" if !importing.is_empty() => {
            out["agents_md_status"] = json!("loaded");
            out["load_path"] = json!("import");
        }
        "claude-md" | "managed-only" => set(
            &mut out,
            "unknown",
            "instructionFiles excludes direct AGENTS.md reading",
        ),
        _ => set(&mut out, "unknown", "unrecognised instructionFiles value"),
    }
    Ok(out)
}

/// Top-level `settings.json` keys MoAI may own (REQ-02B-06/07). `outputStyle` is managed only
/// when the user asks for it; it is never set by default.
/// `permissions` (#2244) is managed only with narrowing values; see [`check_permissions`].
/// `hooks` (rc.2 I1 #2238) is owned as a whole key and written only by `hooks::apply`, from the
/// fixed MoAI hook set: a project whose `hooks` the user already set plans as a conflict, never
/// a merge. A length-free slice, so two branches that each add a key merge without a silent
/// length clash (PR #2044).
/// `env` and `model` (#2936 R8) are managed only so the user's earlier values can be merged back
/// on the user's say-so; they are never set by default.
/// `worktree` (card C-70) is managed only as `{"baseRef": "head" | "fresh"}`, set when the user
/// picks the local flow in `/moai project`.
pub const MANAGED_SETTINGS: &[&str] = &[
    "outputStyle",
    "statusLine",
    "permissions",
    "hooks",
    "env",
    "model",
    "worktree",
    "claudeMdExcludes",
    "enabledPlugins",
];

/// The managed keys a caller may set through `claude-settings-plan` / `-apply` (#2239, #2244):
/// every managed key except `hooks`.
pub const USER_SETTINGS: &[&str] = &[
    "outputStyle",
    "statusLine",
    "permissions",
    "env",
    "model",
    "worktree",
    "claudeMdExcludes",
    "enabledPlugins",
];

/// Bounds for the `env` and `model` values a caller may set (#2936 R8).
pub const ENV_ENTRIES_MAX: usize = 64;
pub const ENV_VALUE_CHARS_MAX: usize = 1024;
pub const MODEL_CHARS_MAX: usize = 128;

/// `env` names that read as holding a credential; such an entry is refused, whatever its value.
const SECRET_ENV_NAMES: [&str; 8] = [
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "CREDENTIAL",
    "PRIVATE",
    "APIKEY",
    "API_KEY",
];

/// Why one `env` entry cannot be carried into a committed settings file, or `None`.
pub(crate) fn env_entry_refusal(name: &str, value: &Value) -> Option<&'static str> {
    let mut chars = name.chars();
    let name_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name.len() <= 128;
    if !name_ok {
        return Some("the name is not a plain variable name");
    }
    let Some(text) = value.as_str() else {
        return Some("the value is not a string");
    };
    if text.chars().count() > ENV_VALUE_CHARS_MAX || text.chars().any(char::is_control) {
        return Some("the value is not a one-line string within the size limit");
    }
    let upper = name.to_ascii_uppercase();
    if SECRET_ENV_NAMES.iter().any(|s| upper.contains(s))
        || credential_like(name)
        || credential_like(text)
    {
        return Some("the name or the value looks like a credential");
    }
    None
}

/// Whether a string looks like it holds a credential: a known token shape or a URL with
/// `user:password@host`. The same rule for every settings value a file may get (audit 6888156222).
/// The text is judged as given and with its [`invisible_char`]s removed, so a token split by a
/// zero-width or direction character is still one: it is refused as a value and hidden in a
/// message (SPEC-20261122-project-scale-settings D-6).
pub(crate) fn credential_like(text: &str) -> bool {
    let shaped = |t: &str| {
        crate::agents_local_merge::secret_kind(t).is_some()
            || (t.contains("://") && t.contains('@'))
    };
    shaped(text) || (text.chars().any(invisible_char) && shaped(&visible_text(text)))
}

/// `text` without its [`invisible_char`]s.
fn visible_text(text: &str) -> String {
    text.chars().filter(|c| !invisible_char(*c)).collect()
}

/// Whether a character prints as nothing or moves other text: a control character, or a format,
/// line or paragraph separator character (soft hyphen, zero-width and joiner characters, the
/// direction marks, embeddings, overrides and isolates, word joiner and invisible operators,
/// the byte order mark, interlinear annotation marks and tag characters), or a character that
/// prints as a blank in a value no setting needs it in (the braille blank, the unassigned
/// specials, the musical null notehead, the Khitan filler and the Egyptian hieroglyph format
/// controls). Spaces, combining marks and look-alike letters stay out: they print
/// (SPEC-20261122-project-scale-settings D-7).
pub(crate) fn invisible_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{17B4}'
                | '\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF0}'..='\u{FFFB}'
                | '\u{13430}'..='\u{1343F}'
                | '\u{16FE4}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D159}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// A picked or requested value as a refusal message may show it: at most 64 characters without
/// [`invisible_char`]s, or a placeholder when [`credential_like`] flags the value either as given
/// or with those characters stripped (a control, zero-width or direction character inside a
/// token would otherwise hide its shape and the stripped token would be printed looking whole),
/// so no message carries a secret back. A value that lost characters says so, so a stripped
/// name is not read as the allowed name it now looks like.
pub(crate) fn shown_value(text: &str) -> String {
    if credential_like(text) {
        return "<value hidden: looks like a credential>".into();
    }
    let clean: String = visible_text(text).chars().take(64).collect();
    if text.chars().any(invisible_char) {
        format!("{clean} (invisible characters removed)")
    } else {
        clean
    }
}

/// Whether any string inside `value` (a leaf or an object key) looks like a credential.
pub(crate) fn holds_credential(value: &Value) -> bool {
    match value {
        Value::String(s) => credential_like(s),
        Value::Array(items) => items.iter().any(holds_credential),
        Value::Object(map) => map
            .iter()
            .any(|(k, v)| credential_like(k) || holds_credential(v)),
        _ => false,
    }
}

/// The settings keys, other than `env` (which has its own per-entry rule), whose value must not
/// look like a credential: they go to a file that is usually committed. `enabledPlugins` is
/// screened by its keys too, which its own check would accept in a token's shape.
const CREDENTIAL_FREE_KEYS: [&str; 5] = [
    "permissions",
    "model",
    "statusLine",
    "outputStyle",
    "enabledPlugins",
];

/// Validates a desired `env` value: an object of at most [`ENV_ENTRIES_MAX`] plain entries.
fn check_env(value: &Value) -> Result<()> {
    let Value::Object(map) = value else {
        return Err("env must be an object".into());
    };
    if map.len() > ENV_ENTRIES_MAX {
        return Err(format!("env must have at most {ENV_ENTRIES_MAX} entries"));
    }
    for (name, v) in map {
        if let Some(why) = env_entry_refusal(name, v) {
            return Err(format!("env entry {} refused: {why}", shown_value(name)));
        }
    }
    Ok(())
}

/// Validates a desired `worktree` value: a non-empty object of `baseRef` (card C-70: `head` or
/// `fresh`, the two values Claude Code documents; https://code.claude.com/docs/en/worktrees, as
/// read in `docs/worktree-strategy-2026-11-10.md` row H1) and the large-codebase keys
/// `sparsePaths` and `symlinkDirectories` (SPEC-20261122-project-scale-settings: arrays of
/// repository-relative folder paths). Other worktree keys (`bgIsolation`, `location`) are left
/// to the user.
fn check_worktree(value: &Value) -> Result<()> {
    let refuse = || -> Result<()> {
        Err("worktree must be a non-empty object of baseRef (\"head\" or \"fresh\"), sparsePaths and symlinkDirectories".into())
    };
    let Some(map) = value.as_object().filter(|m| !m.is_empty()) else {
        return refuse();
    };
    for (key, v) in map {
        match key.as_str() {
            "baseRef" if matches!(v.as_str(), Some("head" | "fresh")) => {}
            "sparsePaths" | "symlinkDirectories" => {
                check_scale_list(&format!("worktree.{key}"), v, |s| {
                    relative_path_refusal(s, false)
                })?
            }
            _ => return refuse(),
        }
    }
    Ok(())
}

/// Bounds for the large-codebase keys (SPEC-20261122-project-scale-settings REQ-9).
pub const SCALE_LIST_MAX: usize = 256;
pub const SCALE_VALUE_CHARS_MAX: usize = 256;
pub const ENABLED_PLUGINS_MAX: usize = 64;

/// One non-empty line within [`SCALE_VALUE_CHARS_MAX`] that does not look like a credential.
fn scale_value_ok(s: &str) -> bool {
    !s.trim().is_empty()
        && s.chars().count() <= SCALE_VALUE_CHARS_MAX
        && !s.chars().any(char::is_control)
        && !credential_like(s)
}

/// Why a path is not a repository-relative path, or `None`: no root, no drive, no home, no
/// network share, and `..` segments only at its start when `leading_up` allows them (REQ-10).
fn relative_path_refusal(s: &str, leading_up: bool) -> Option<&'static str> {
    if !scale_value_ok(s) {
        return Some("not a one-line value within the size limit, or it looks like a credential");
    }
    let b = s.as_bytes();
    if s.starts_with(['/', '\\', '~'])
        || (b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic())
    {
        return Some("not a relative path");
    }
    let mut named = false;
    for part in s.split(['/', '\\']) {
        if part == ".." {
            if !leading_up || named {
                return Some("a `..` leaves the repository");
            }
        } else if !part.is_empty() && part != "." {
            named = true;
        }
    }
    None
}

/// An array of at most [`SCALE_LIST_MAX`] strings, each passing `refusal`.
fn check_scale_list(
    name: &str,
    value: &Value,
    refusal: impl Fn(&str) -> Option<&'static str>,
) -> Result<()> {
    let Value::Array(items) = value else {
        return Err(format!("{name} must be an array of strings"));
    };
    if items.len() > SCALE_LIST_MAX {
        return Err(format!("{name} must have at most {SCALE_LIST_MAX} entries"));
    }
    for item in items {
        let Some(s) = item.as_str() else {
            return Err(format!("{name} entries must be strings"));
        };
        if let Some(why) = refusal(s) {
            return Err(format!("{name} entry refused: {why}"));
        }
    }
    Ok(())
}

/// `claudeMdExcludes`: glob patterns Claude Code matches against absolute paths; no `..`.
fn check_claude_md_excludes(value: &Value) -> Result<()> {
    check_scale_list("claudeMdExcludes", value, |s| {
        if !scale_value_ok(s) {
            Some("not a one-line value within the size limit, or it looks like a credential")
        } else if s.split(['/', '\\']).any(|p| p == "..") {
            Some("a `..` leaves the repository")
        } else {
            None
        }
    })
}

/// `enabledPlugins`: at most [`ENABLED_PLUGINS_MAX`] `name@marketplace` keys, each turned on.
fn check_enabled_plugins(value: &Value) -> Result<()> {
    let Value::Object(map) = value else {
        return Err("enabledPlugins must be an object of name@marketplace keys".into());
    };
    if map.len() > ENABLED_PLUGINS_MAX {
        return Err(format!(
            "enabledPlugins must have at most {ENABLED_PLUGINS_MAX} entries"
        ));
    }
    let part_ok = |p: &str| {
        !p.is_empty()
            && p.len() <= 128
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    for (key, v) in map {
        let named = key
            .split_once('@')
            .is_some_and(|(name, market)| part_ok(name) && part_ok(market));
        if !named || v != &Value::Bool(true) {
            return Err("enabledPlugins entries must be name@marketplace keys set to true".into());
        }
    }
    Ok(())
}

/// REQ-10: every `permissions.additionalDirectories` entry, read from PROJECT, stays inside the
/// repository that holds PROJECT (the nearest folder at or above it with a `.git` entry);
/// without one, no entry may go up.
fn check_additional_directories_inside(project: &Path, desired: &Map<String, Value>) -> Result<()> {
    let Some(dirs) = desired
        .get("permissions")
        .and_then(|p| p.get("additionalDirectories"))
        .and_then(Value::as_array)
    else {
        return Ok(());
    };
    let abs = fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let depth = abs
        .ancestors()
        .position(|a| fs::symlink_metadata(a.join(".git")).is_ok())
        .unwrap_or(0);
    for dir in dirs.iter().filter_map(Value::as_str) {
        let ups = dir.split(['/', '\\']).filter(|p| *p == "..").count();
        if ups > depth {
            return Err(
                "permissions.additionalDirectories entry refused: it leaves the repository".into(),
            );
        }
    }
    Ok(())
}

/// Validates a desired `model` value: one non-empty line of at most [`MODEL_CHARS_MAX`] characters.
fn check_model(value: &Value) -> Result<()> {
    let ok = value.as_str().is_some_and(|s| {
        !s.trim().is_empty()
            && s.chars().count() <= MODEL_CHARS_MAX
            && !s.chars().any(char::is_control)
    });
    if ok {
        Ok(())
    } else {
        Err(format!(
            "model must be a non-empty one-line string of at most {MODEL_CHARS_MAX} characters"
        ))
    }
}

/// REQ-I2-01: names every key outside `allowed` and refuses; nothing is planned.
fn refuse_unlisted<'a>(keys: impl Iterator<Item = &'a str>, allowed: &[&str]) -> Result<()> {
    let mut refused: Vec<&str> = keys.filter(|k| !allowed.contains(k)).collect();
    if refused.is_empty() {
        return Ok(());
    }
    refused.sort_unstable();
    refused.dedup();
    let shown: Vec<String> = refused.iter().take(8).map(|k| shown_value(k)).collect();
    Err(format!(
        "unmanaged claude settings key refused: {}{}; allowed: {}",
        shown.join(", "),
        if refused.len() > 8 { ", …" } else { "" },
        allowed.join(", ")
    ))
}

/// The desired map for `claude-settings-plan` / `-apply` (#2239): the caller may set
/// `outputStyle`, `statusLine` and `permissions`, never `hooks` — only `hooks-apply` writes that key, from the
/// fixed MoAI hook set (#2238). A `hooks` key MoAI already owns is carried over unchanged, so a
/// settings change never drops the generated hook set.
pub fn user_settings_desired(
    project: &Path,
    desired: &Map<String, Value>,
) -> Result<Map<String, Value>> {
    user_settings_desired_in(project, desired, SettingsScope::Project)
}

/// [`user_settings_desired`] for one scope. Only the project file carries the generated hook
/// set (`hooks-apply` writes `settings.json`), so the local scope never carries `hooks` over.
pub fn user_settings_desired_in(
    project: &Path,
    desired: &Map<String, Value>,
    scope: SettingsScope,
) -> Result<Map<String, Value>> {
    refuse_unlisted(desired.keys().map(String::as_str), USER_SETTINGS)?;
    check_additional_directories_inside(project, desired)?;
    let mut out = desired.clone();
    if scope == SettingsScope::Project {
        if let Some(hooks) = owned_settings(project)?.get("hooks") {
            out.insert("hooks".into(), hooks.clone());
        }
    }
    Ok(out)
}

/// [`user_settings_desired_in`] for `--keep-owned` (card C-70): every key MoAI owns in that
/// scope's file and the request does not name keeps its owned value, so a request that sets
/// one key (the flow's `worktree`) never drops another. Without the flag a key the request leaves
/// out is removed, as before.
pub fn user_settings_desired_keep_owned(
    project: &Path,
    desired: &Map<String, Value>,
    scope: SettingsScope,
) -> Result<Map<String, Value>> {
    let mut out = user_settings_desired_in(project, desired, scope)?;
    for (key, value) in scope_view(project, scope)?.0 {
        out.entry(key).or_insert(value);
    }
    Ok(out)
}

/// Which Claude Code settings file a `claude-settings-plan` / `-apply` writes (#2581).
/// `Project` is the shared `.claude/settings.json` (the default, unchanged). `Local` is
/// `.claude/settings.local.json`, the file Claude Code also reads for sessions started in a
/// linked worktree of the repository (leader observation, #2581 comment 6839995170 for the
/// status line), so a git-ignored `.claude/` can still reach worktree sessions. Each scope has
/// its own ownership receipt, and the plan digest binds the scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsScope {
    Project,
    Local,
}

impl SettingsScope {
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "project" => Ok(Self::Project),
            "local" => Ok(Self::Local),
            _ => Err("scope must be project or local".into()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Local => "local",
        }
    }

    pub(crate) fn file(self) -> &'static str {
        match self {
            Self::Project => SETTINGS_FILE,
            Self::Local => SETTINGS_LOCAL_FILE,
        }
    }

    fn receipt(self) -> &'static str {
        match self {
            Self::Project => SETTINGS_RECEIPT,
            Self::Local => SETTINGS_LOCAL_RECEIPT,
        }
    }
}

/// The main checkout of a linked worktree, read from its `.git` file (`gitdir: <main>/.git/
/// worktrees/<name>`); `None` when PROJECT is not a linked worktree.
fn linked_worktree_main(root: &Path) -> Option<Option<PathBuf>> {
    let dotgit = root.join(".git");
    let meta = fs::symlink_metadata(&dotgit).ok()?;
    if !meta.is_file() {
        return None;
    }
    let text = fs::read_to_string(&dotgit).ok();
    let main = text
        .as_deref()
        .and_then(|t| t.trim().strip_prefix("gitdir:"))
        .map(|g| PathBuf::from(g.trim()))
        .and_then(|g| {
            let parts: Vec<_> = g.components().collect();
            let n = parts.len();
            (n >= 3
                && parts[n - 2].as_os_str() == "worktrees"
                && parts[n - 3].as_os_str() == ".git")
                .then(|| parts[..n - 3].iter().collect::<PathBuf>())
        });
    Some(main)
}

/// Permission modes a managed `permissions.defaultMode` may take. `auto` and
/// `bypassPermissions` skip prompts and are refused: package content never widens permissions.
/// Mode list from https://code.claude.com/docs/en/permissions (read 2026-11-09).
const PERMISSION_MODES: [&str; 4] = ["default", "acceptEdits", "plan", "dontAsk"];
/// Bounds for one rule list (`allow`, `deny`, `ask`) and one rule.
const PERMISSION_RULES_MAX: usize = 256;
const PERMISSION_RULE_CHARS_MAX: usize = 256;

/// Validates a desired `permissions` value: an object with only `allow`, `deny`, `ask`
/// (arrays of non-empty one-line rules), `defaultMode` (a narrowing mode) and
/// `additionalDirectories` (relative paths, SPEC-20261122-project-scale-settings; the file
/// access applies only after the user trusts the folder). Any other sub-key
/// (`disableBypassPermissionsMode`, ...) is undecided and refused.
pub(crate) fn check_permissions(value: &Value) -> Result<()> {
    let Value::Object(map) = value else {
        return Err("permissions must be an object".into());
    };
    for (key, v) in map {
        match key.as_str() {
            "allow" | "deny" | "ask" => {
                let Value::Array(rules) = v else {
                    return Err(format!("permissions.{key} must be an array of rules"));
                };
                if rules.len() > PERMISSION_RULES_MAX {
                    return Err(format!(
                        "permissions.{key} must be at most {PERMISSION_RULES_MAX} rules"
                    ));
                }
                for rule in rules {
                    let ok = rule.as_str().is_some_and(|s| {
                        !s.trim().is_empty()
                            && s.chars().count() <= PERMISSION_RULE_CHARS_MAX
                            && !s.chars().any(char::is_control)
                    });
                    if !ok {
                        return Err(format!(
                            "permissions.{key} rules must be non-empty one-line strings of at most {PERMISSION_RULE_CHARS_MAX} characters"
                        ));
                    }
                }
            }
            "defaultMode" => {
                if !v.as_str().is_some_and(|m| PERMISSION_MODES.contains(&m)) {
                    return Err(
                        "permissions.defaultMode must be default, acceptEdits, plan or dontAsk; widening modes are refused"
                            .into(),
                    );
                }
            }
            "additionalDirectories" => {
                check_scale_list("permissions.additionalDirectories", v, |s| {
                    relative_path_refusal(s, true)
                })?
            }
            _ => {
                return Err(format!(
                    "unknown permissions key {} refused",
                    shown_value(key)
                ))
            }
        }
    }
    Ok(())
}

/// A planned settings object (`None` on conflict) and the conflicting keys.
pub type SettingsPlan = (Option<Map<String, Value>>, Vec<String>);

/// Three-way plan for the managed keys of a Claude `settings.json` (SETTINGS-PRESERVE).
/// `baseline` holds what MoAI owned after its last apply, `current` the file now, `desired`
/// what MoAI wants. A key changes only when the user left it as MoAI owned it; a key the user
/// changed, or one MoAI never owned that differs, is a conflict and nothing is planned. Every
/// other key, and the order of keys, stays as in `current`. Missing, `null` and other values
/// are all distinct.
pub fn plan_settings(
    baseline: &Map<String, Value>,
    current: &Map<String, Value>,
    desired: &Map<String, Value>,
) -> Result<SettingsPlan> {
    // REQ-I2-01: only the managed keys are written; any other key is refused and named.
    refuse_unlisted(
        baseline.keys().chain(desired.keys()).map(String::as_str),
        MANAGED_SETTINGS,
    )?;
    for key in CREDENTIAL_FREE_KEYS {
        if desired.get(key).is_some_and(holds_credential) {
            return Err(format!(
                "{key} refused: a value looks like a credential; nothing is written"
            ));
        }
    }
    if let Some(p) = desired.get("permissions") {
        check_permissions(p)?;
    }
    if let Some(e) = desired.get("env") {
        check_env(e)?;
    }
    if let Some(m) = desired.get("model") {
        check_model(m)?;
    }
    if let Some(w) = desired.get("worktree") {
        check_worktree(w)?;
    }
    if let Some(c) = desired.get("claudeMdExcludes") {
        check_claude_md_excludes(c)?;
    }
    if let Some(p) = desired.get("enabledPlugins") {
        check_enabled_plugins(p)?;
    }
    let mut keys: Vec<&String> = baseline.keys().chain(desired.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut candidate = current.clone();
    let mut conflicts = Vec::new();
    for key in keys {
        let (old, now, new) = (baseline.get(key), current.get(key), desired.get(key));
        if now == new || new == old {
            continue;
        }
        if now != old {
            conflicts.push(key.clone());
            continue;
        }
        match new {
            // Insert keeps an existing key's position and appends a new one.
            Some(v) => {
                candidate.insert(key.clone(), v.clone());
            }
            // Filtering keeps the order of the remaining keys with or without preserve_order.
            None => candidate = candidate.into_iter().filter(|(k, _)| k != key).collect(),
        }
    }
    Ok(((conflicts.is_empty()).then_some(candidate), conflicts))
}

const SETTINGS_FILE: &str = ".claude/settings.json";
/// Ownership receipt under the project state root; 04-B UPDATE reads it as the baseline.
const SETTINGS_RECEIPT: &str = "manifests/claude-settings.json";
/// The local scope (#2581): Claude Code's personal project settings file and its own receipt.
const SETTINGS_LOCAL_FILE: &str = ".claude/settings.local.json";
const SETTINGS_LOCAL_RECEIPT: &str = "manifests/claude-settings-local.json";

/// Size bound for the settings file and its receipt, the same as `agents::write_replace`
/// re-reads, so a plan this module offers is one the writer accepts.
const SETTINGS_LIMIT: u64 = 262_144;

pub(crate) fn read_existing(path: &Path) -> Result<Option<Vec<u8>>> {
    match crate::apply::retrying_transient(|| fs::symlink_metadata(path)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("target metadata unavailable ({e})")),
        Ok(m) if m.file_type().is_symlink() => Err("symlink target refused".into()),
        Ok(m) if !m.is_file() || m.len() > SETTINGS_LIMIT => {
            Err("target is not a bounded regular file".into())
        }
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|_| "target read failed".into()),
    }
}

pub(crate) fn refuse_symlink_dir(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err("symlink target refused".into()),
        _ => Ok(()),
    }
}

/// One planned settings change: everything the plan digest binds and apply re-checks.
struct SettingsState {
    settings: PathBuf,
    receipt: PathBuf,
    before: Option<Vec<u8>>,
    receipt_before: Option<Vec<u8>>,
    owned: Map<String, Value>,
    current: Map<String, Value>,
    candidate: Option<Map<String, Value>>,
    conflicts: Vec<String>,
    /// New settings bytes; `None` when the file stays as it is.
    after: Option<Vec<u8>>,
    digest: String,
    /// The confirmed replacement a conflict offers (#2383); `None` when there is none.
    replace: Option<Replace>,
}

impl SettingsState {
    /// What the write of this state, or else the confirmed replacement it offers, would be
    /// refused for (SPEC-20261122-settings-write-check). Observation only, outside the digest.
    fn would_refuse(&self, scope: SettingsScope) -> Vec<Value> {
        let offered = self.replace.as_ref().map(|r| r.after.as_slice());
        crate::settings_write::entries(
            scope.file(),
            self.before.as_deref(),
            &self.current,
            self.after.as_deref().or(offered),
        )
    }
}

/// #2383 range 2 (leader decision 6846938102): a conflict on keys a caller may set can be
/// replaced after the user confirms. The existing file is kept byte for byte under
/// `.moai-cli/settings-backups/<UTC>-<scope>/` first; only the conflicting keys change.
struct Replace {
    keys: Vec<String>,
    current: Map<String, Value>,
    replace_with: Map<String, Value>,
    after: Vec<u8>,
    token: String,
}

/// Project-relative folder that holds the originals of confirmed replacements (#2383).
const SETTINGS_BACKUPS: &str = "settings-backups";

/// The confirmed replacement for a conflict, or `None` when it cannot be offered: no
/// settings file to keep, or a conflicting key a caller may not set (`hooks` stays with
/// `hooks-apply`). The replaced file is the ordinary three-way plan with each conflicting key
/// read as if MoAI owned its current value, so the request's other keys are planned exactly
/// as without a conflict. The token binds the scope, both files, the request, the conflicting
/// keys and the replaced bytes, so any change after the preview invalidates it.
#[allow(clippy::too_many_arguments)]
fn replacement(
    scope: SettingsScope,
    before: Option<&[u8]>,
    receipt_before: Option<&[u8]>,
    owned: &Map<String, Value>,
    current: &Map<String, Value>,
    desired: &Map<String, Value>,
    conflicts: &[String],
    canonical_desired: &[u8],
) -> Option<Replace> {
    let before = before?;
    if conflicts.is_empty()
        || conflicts
            .iter()
            .any(|k| !USER_SETTINGS.contains(&k.as_str()))
    {
        return None;
    }
    let mut baseline = owned.clone();
    let (mut now, mut new) = (Map::new(), Map::new());
    for key in conflicts {
        match current.get(key) {
            Some(v) => {
                now.insert(key.clone(), v.clone());
                baseline.insert(key.clone(), v.clone());
            }
            None => {
                baseline.remove(key);
            }
        }
        if let Some(v) = desired.get(key) {
            new.insert(key.clone(), v.clone());
        }
    }
    let (Some(candidate), rest) = plan_settings(&baseline, current, desired).ok()? else {
        return None;
    };
    if !rest.is_empty() {
        return None;
    }
    let mut after = serde_json::to_vec_pretty(&candidate).expect("JSON object");
    after.push(b'\n');
    if after.len() as u64 > SETTINGS_LIMIT {
        return None;
    }
    let bound = serde_json::to_vec(&(
        "settings-replace",
        scope.name(),
        crate::digest(before),
        receipt_before.map(crate::digest),
        crate::digest(canonical_desired),
        conflicts,
        crate::digest(&after),
    ))
    .expect("replace tuple");
    let hex = crate::digest(&bound);
    let token = format!(
        "settings-replace:{}:{}",
        scope.name(),
        &hex["sha256:".len().."sha256:".len() + 16]
    );
    Some(Replace {
        keys: conflicts.to_vec(),
        current: now,
        replace_with: new,
        after,
        token,
    })
}

/// The project's `.claude/settings.json` is the user's own settings file when the project is
/// the home directory, or when its `.claude` is `CLAUDE_CONFIG_DIR`. Writing there is a
/// home write, which is blocked (#2239); planning it is refused too, so no digest exists.
fn refuse_user_scope(root: &Path) -> Result<()> {
    let canon = |v: Option<std::ffi::OsString>| v.and_then(|p| fs::canonicalize(p).ok());
    let home = canon(std::env::var_os("HOME"));
    // Whatever folder `CLAUDE_CONFIG_DIR` names is a user folder; an empty or relative value
    // is refused by name (card C-79).
    let config =
        crate::host_home::variable_dir(crate::host_home::Host::Claude, |k| std::env::var_os(k))
            .map_err(|e| format!("user-scope claude settings refused: {e}"))?
            .and_then(|p| fs::canonicalize(p).ok());
    let claude_dir = fs::canonicalize(root.join(".claude")).ok();
    if home.as_deref() == Some(root)
        || (config.is_some() && claude_dir.is_some() && config == claude_dir)
    {
        return Err("user-scope claude settings refused: the project is the home directory or its .claude is CLAUDE_CONFIG_DIR; home writes are blocked".into());
    }
    Ok(())
}

fn settings_state(
    project: &Path,
    desired: &Map<String, Value>,
    scope: SettingsScope,
) -> Result<SettingsState> {
    settings_state_with(project, desired, scope, false)
}

/// [`settings_state`]; with `hooks_on_disk` (the hook writer, C-55) the recorded `hooks` is the
/// baseline only while the file has a `hooks` key. The record is not tracked by git and the
/// settings file is, so a reset or checkout can leave a record that names hooks the file does
/// not have; the absent key is then planned again instead of read as a user's edit to keep.
/// A `hooks` key the file does have is compared as before (an edit of the current set stays).
fn settings_state_with(
    project: &Path,
    desired: &Map<String, Value>,
    scope: SettingsScope,
    hooks_on_disk: bool,
) -> Result<SettingsState> {
    let root = fs::canonicalize(project).map_err(|_| "project directory unavailable")?;
    if !root.is_dir() {
        return Err("project must be a directory".into());
    }
    refuse_user_scope(&root)?;
    // #2581: Claude Code reads settings.local.json from the main checkout for a session in a
    // linked worktree, so a local file written inside the worktree would not be the one read.
    // The plan never writes outside PROJECT: it names the main checkout instead.
    if scope == SettingsScope::Local {
        if let Some(main) = linked_worktree_main(&root) {
            return Err(match main {
                Some(m) => format!(
                    "local scope refused in a linked worktree: Claude Code reads settings.local.json from the main checkout; plan it on {}",
                    m.display()
                ),
                None => "local scope refused in a linked worktree: Claude Code reads settings.local.json from the main checkout".into(),
            });
        }
    }
    let state_dir = crate::state_root::path(&root, "");
    for dir in [
        root.join(".claude"),
        state_dir.clone(),
        state_dir.join("manifests"),
    ] {
        refuse_symlink_dir(&dir)?;
    }
    let (settings, receipt) = (root.join(scope.file()), state_dir.join(scope.receipt()));
    let before = read_existing(&settings)?;
    let receipt_before = read_existing(&receipt)?;
    let owned = match &receipt_before {
        None => Map::new(),
        Some(bytes) => resolve_owned(bytes, before.as_deref().map(crate::digest))?,
    };
    let current = match &before {
        None => Map::new(),
        Some(bytes) => match serde_json::from_slice::<Value>(bytes) {
            Ok(Value::Object(m)) => m,
            _ => {
                return Err(format!(
                    "existing {} requires preservation review",
                    scope.file()
                ))
            }
        },
    };
    let mut baseline = owned.clone();
    if hooks_on_disk && !current.contains_key("hooks") {
        baseline.remove("hooks");
    }
    // REQ-10: the plan itself refuses an additional directory that leaves the repository,
    // whichever caller built the desired map.
    check_additional_directories_inside(&root, desired)?;
    let (candidate, conflicts) = plan_settings(&baseline, &current, desired)?;
    let after = candidate.as_ref().filter(|c| **c != current).map(|c| {
        let mut b = serde_json::to_vec_pretty(c).expect("JSON object");
        b.push(b'\n');
        b
    });
    if after
        .as_ref()
        .is_some_and(|b| b.len() as u64 > SETTINGS_LIMIT)
    {
        return Err("rendered settings exceed the 256 KiB limit; refused".into());
    }
    use crate::spec::Canonical;
    let canonical =
        |m: &Map<String, Value>| crate::spec::SortedKeys.bytes(&Value::Object(m.clone()));
    let canonical_desired = canonical(desired);
    let replace = replacement(
        scope,
        before.as_deref(),
        receipt_before.as_deref(),
        &owned,
        &current,
        desired,
        &conflicts,
        &canonical_desired,
    );
    let tuple = (
        1,
        crate::digest(&canonical_desired),
        before.as_deref().map(crate::digest),
        receipt_before.as_deref().map(crate::digest),
        after.as_deref().map(crate::digest),
        &conflicts,
    );
    // The project scope keeps its digest as before; the local scope binds its name, so a
    // digest planned for one file never applies to the other (#2581).
    let digest = crate::digest(
        &match scope {
            SettingsScope::Project => serde_json::to_vec(&tuple),
            SettingsScope::Local => serde_json::to_vec(&(scope.name(), tuple)),
        }
        .expect("plan tuple"),
    );
    Ok(SettingsState {
        settings,
        receipt,
        before,
        receipt_before,
        owned,
        current,
        candidate,
        conflicts,
        after,
        digest,
        replace,
    })
}

/// The managed keys MoAI owns in `PROJECT/.claude/settings.json` now, from its receipt (empty
/// when there is none). A caller that changes one key starts from this, so its plan never drops
/// another key MoAI already owns.
pub fn owned_settings(project: &Path) -> Result<Map<String, Value>> {
    Ok(settings_state(project, &Map::new(), SettingsScope::Project)?.owned)
}

/// What MoAI owns and what the file holds now, for one scope: the receipt's owned keys and the
/// file's top-level keys (#3004 P4-3 recognises its old status line in them). Reads only.
pub fn scope_view(
    project: &Path,
    scope: SettingsScope,
) -> Result<(Map<String, Value>, Map<String, Value>)> {
    let s = settings_state(project, &Map::new(), scope)?;
    Ok((s.owned, s.current))
}

/// The top-level keys of `PROJECT/.claude/settings.json` now (#2936 R8); empty when the file is
/// absent. A file that is not a bounded JSON object is the same preservation-review error the
/// plan gives. Reads only.
pub fn current_settings(project: &Path) -> Result<Map<String, Value>> {
    Ok(settings_state(project, &Map::new(), SettingsScope::Project)?.current)
}

/// Whether git ignores `PROJECT/.claude/settings.json` (#2581): `ignored`, `not_ignored`, or
/// `unknown` when PROJECT is not in a git work tree or git fails. Index-aware (the default of
/// `git check-ignore`): a tracked file that matches an ignore pattern is `not_ignored`. The
/// caller's git environment is scrubbed so PROJECT is the repository read (#2054).
fn settings_ignored(root: &Path, file: &str) -> &'static str {
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.arg("--no-optional-locks")
        .arg("-C")
        .arg(root)
        .args(["check-ignore", "-q", "--", file]);
    crate::identity::scrub_git_env(&mut cmd);
    let status = cmd
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match status.ok().and_then(|s| s.code()) {
        Some(0) => "ignored",
        Some(1) => "not_ignored",
        _ => "unknown",
    }
}

/// What a session started in a linked worktree of this repository sees of the settings file
/// (#2581). Claude Code reads the shared project settings from the session's working folder
/// (https://code.claude.com/docs/en/settings, read 2026-11-12), and a linked worktree carries
/// only the files git checks out, so an ignored settings file never reaches it.
fn worktree_sessions(ignored: &str) -> &'static str {
    match ignored {
        "ignored" => "not_reached",
        "not_ignored" => "reached_when_committed",
        _ => "unknown",
    }
}

/// `(settings_ignored, worktree_sessions)` of the root `.claude/settings.json` of `root`: the two
/// facts a plan answer carries about whether the file reaches sessions started in a linked worktree.
pub(crate) fn settings_reach(root: &Path) -> (&'static str, &'static str) {
    // Same answer as `settings_ignored`, but a repository's own fsmonitor program never runs for
    // it: the secret deny preview starts no program the repository configures.
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.args(["--no-optional-locks", "-c", "core.fsmonitor=false", "-C"])
        .arg(root)
        .args(["check-ignore", "-q", "--", SETTINGS_FILE]);
    crate::identity::scrub_git_env(&mut cmd);
    let status = cmd
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let ignored = match status.ok().and_then(|s| s.code()) {
        Some(0) => "ignored",
        Some(1) => "not_ignored",
        _ => "unknown",
    };
    (ignored, worktree_sessions(ignored))
}

/// Previews setting `desired` (managed keys only) in `PROJECT/.claude/settings.json`. Never
/// writes. The returned `plan_digest` binds the current file, the receipt and the result.
/// `settings_ignored` and `worktree_sessions` report whether the file reaches sessions started
/// in a linked worktree (#2581); they are facts for the caller and do not change the plan.
pub fn settings_plan(project: &Path, desired: &Map<String, Value>) -> Result<Value> {
    settings_plan_in(project, desired, SettingsScope::Project)
}

/// [`settings_plan`] for one scope (#2581). The local scope reports `worktree_sessions:
/// reached_from_main_checkout`: Claude Code reads the main checkout's settings.local.json for
/// a worktree session (leader observation for the status line; other keys not yet observed).
pub fn settings_plan_in(
    project: &Path,
    desired: &Map<String, Value>,
    scope: SettingsScope,
) -> Result<Value> {
    plan_of(project, settings_state(project, desired, scope)?, scope)
}

/// [`settings_plan`] for `hooks-plan`: `desired` carries the generated hook set, and a file
/// without a `hooks` key gets it whatever the record says (C-55).
pub fn hooks_settings_plan(project: &Path, desired: &Map<String, Value>) -> Result<Value> {
    let scope = SettingsScope::Project;
    plan_of(
        project,
        settings_state_with(project, desired, scope, true)?,
        scope,
    )
}

fn plan_of(project: &Path, s: SettingsState, scope: SettingsScope) -> Result<Value> {
    let root = fs::canonicalize(project).map_err(|_| "project directory unavailable")?;
    let ignored = settings_ignored(&root, scope.file());
    let sessions = match scope {
        SettingsScope::Project => worktree_sessions(ignored),
        SettingsScope::Local => "reached_from_main_checkout",
    };
    let action = match (&s.candidate, &s.after, &s.before) {
        (None, _, _) => "conflict",
        (Some(_), None, _) => "unchanged",
        (Some(_), Some(_), None) => "create",
        (Some(_), Some(_), Some(_)) => "update",
    };
    let mut out = json!({
        "action": action,
        "settings_path": scope.file(),
        "scope": scope.name(),
        "conflicts": s.conflicts,
        "expected_sha256": s.before.as_deref().map(crate::digest),
        "planned_sha256": s.after.as_deref().map(crate::digest),
        "plan_digest": s.digest,
        "settings_ignored": ignored,
        "worktree_sessions": sessions,
        "writes": false,
    });
    // #2383: only a conflict that can be replaced carries the field; every other plan is
    // byte-identical to before.
    if let Some(r) = &s.replace {
        out["confirm_replace"] = json!({
            "keys": r.keys,
            "current": r.current,
            "replace_with": r.replace_with,
            "planned_sha256": crate::digest(&r.after),
            "backup_root": crate::state_root::rel(&root, SETTINGS_BACKUPS),
            "backup_layout": format!("<UTC>-{}/{}", scope.name(), settings_name(scope)),
            "confirm_token": r.token,
        });
    }
    let observed = s.would_refuse(scope);
    if !observed.is_empty() {
        out[crate::settings_write::FIELD] = json!(observed);
    }
    Ok(out)
}

/// The settings file name inside a backup folder (`settings.json` / `settings.local.json`).
fn settings_name(scope: SettingsScope) -> &'static str {
    scope.file().rsplit('/').next().expect("file name")
}

/// Receipt bytes. `pending` is the ownership MoAI intends once the settings file carries the
/// given sha256; it is written before the settings file and cleared after.
fn receipt_bytes(
    settings_path: &str,
    owned: &Map<String, Value>,
    settings_sha256: Option<&str>,
    pending: Option<(&Map<String, Value>, &str)>,
) -> Vec<u8> {
    let mut r = json!({
        "schema_version": 1,
        "settings_path": settings_path,
        "owned": owned,
        "settings_sha256": settings_sha256,
    });
    if let Some((owned, sha)) = pending {
        r["pending"] = json!({"owned": owned, "settings_sha256": sha});
    }
    let mut bytes = serde_json::to_vec_pretty(&r).expect("receipt");
    bytes.push(b'\n');
    bytes
}

/// The ownership a receipt grants for the settings file whose sha256 is `current`. A pending
/// receipt left by an interrupted apply resolves by which side the file is on: the intended
/// one (the settings write landed) or the recorded one (it did not). Anything else is a
/// change nobody recorded and needs review.
fn resolve_owned(bytes: &[u8], current: Option<String>) -> Result<Map<String, Value>> {
    let review = || "claude settings receipt requires preservation review".to_string();
    let r: Value = serde_json::from_slice(bytes).map_err(|_| review())?;
    let Value::Object(owned) = &r["owned"] else {
        return Err(review());
    };
    if r["schema_version"].as_u64() != Some(1) {
        return Err(review());
    }
    let Some(pending) = r.get("pending") else {
        return Ok(owned.clone());
    };
    let (Value::Object(intended), Value::String(intended_sha)) =
        (&pending["owned"], &pending["settings_sha256"])
    else {
        return Err(review());
    };
    if current.as_deref() == Some(intended_sha.as_str()) {
        Ok(intended.clone())
    } else if current.as_deref() == r["settings_sha256"].as_str() {
        Ok(owned.clone())
    } else {
        Err(review())
    }
}

/// Applies a previewed settings plan: re-plans against the files now, requires the same
/// digest, replaces the settings file only when it changes, then records ownership. A key is
/// owned only when MoAI already owned it or set it now; an equal value the user already had is
/// left unowned. Before the settings file changes, the receipt records the intended ownership
/// as `pending`; an interruption after either write is resolved on the next plan by the file's
/// sha256, so a re-run completes it without adopting or losing a key.
pub fn settings_apply(
    project: &Path,
    desired: &Map<String, Value>,
    plan_digest: &str,
    permission: &str,
) -> Result<Value> {
    settings_apply_in(
        project,
        desired,
        plan_digest,
        permission,
        SettingsScope::Project,
        None,
    )
}

/// [`settings_apply`] for one scope (#2581). A local settings file this apply creates is
/// made readable by its owner only (0600 on unix), like the one Claude Code writes itself.
///
/// `confirm_replace` (#2383) is the `confirm_token` a conflict plan offered; with it the
/// conflicting keys are replaced after the existing file is kept in a new backup folder. A
/// token the current plan does not offer refuses the whole apply before any write.
pub fn settings_apply_in(
    project: &Path,
    desired: &Map<String, Value>,
    plan_digest: &str,
    permission: &str,
    scope: SettingsScope,
    confirm_replace: Option<&str>,
) -> Result<Value> {
    apply_of(
        project,
        desired,
        plan_digest,
        permission,
        scope,
        confirm_replace,
        false,
    )
}

/// [`settings_apply`] of a [`hooks_settings_plan`] plan, for `hooks-apply` (C-55).
pub fn hooks_settings_apply(
    project: &Path,
    desired: &Map<String, Value>,
    plan_digest: &str,
    permission: &str,
) -> Result<Value> {
    apply_of(
        project,
        desired,
        plan_digest,
        permission,
        SettingsScope::Project,
        None,
        true,
    )
}

fn apply_of(
    project: &Path,
    desired: &Map<String, Value>,
    plan_digest: &str,
    permission: &str,
    scope: SettingsScope,
    confirm_replace: Option<&str>,
    hooks_on_disk: bool,
) -> Result<Value> {
    // Authorization stays with the host; the reference is caller metadata, not a verifier.
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    let mut s = settings_state_with(project, desired, scope, hooks_on_disk)?;
    let file = scope.file();
    let replacing = match confirm_replace {
        None => None,
        Some(token) => match s.replace.take() {
            Some(r) if r.token == token => Some(r),
            _ => {
                return Err(format!(
                    "confirm token is not offered by the current plan of {file}; nothing applied — re-preview and confirm again"
                ))
            }
        },
    };
    if replacing.is_none() && !s.conflicts.is_empty() {
        return Err(format!(
            "conflict in {file}: {} changed outside MoAI; nothing applied",
            s.conflicts.join(", ")
        ));
    }
    if s.digest != plan_digest {
        return Err("stale or altered plan; re-preview required".into());
    }
    let backup = match &replacing {
        None => None,
        Some(r) => {
            s.after = Some(r.after.clone());
            Some(keep_original(project, scope, s.before.as_deref())?)
        }
    };
    let observed = s.would_refuse(scope);
    let owned: Map<String, Value> = desired
        .iter()
        .filter(|(k, v)| s.owned.contains_key(*k) || s.current.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let before_sha = s.before.as_deref().map(crate::digest);
    let final_bytes = s.after.as_deref().or(s.before.as_deref());
    let final_sha = final_bytes.map(crate::digest);
    let receipt = receipt_bytes(file, &owned, final_sha.as_deref(), None);
    let rel = crate::state_root::rel(project, scope.receipt());
    let mut files = Vec::new();
    let mut receipt_now = s.receipt_before.clone();
    if let Some(after) = &s.after {
        let after_sha = crate::digest(after);
        let pending = receipt_bytes(
            file,
            &s.owned,
            before_sha.as_deref(),
            Some((&owned, &after_sha)),
        );
        crate::agents::write_replace(&s.receipt, receipt_now.as_deref(), &pending)?;
        receipt_now = Some(pending);
        crate::agents::write_replace(&s.settings, s.before.as_deref(), after)?;
        #[cfg(unix)]
        if scope == SettingsScope::Local && s.before.is_none() {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&s.settings, fs::Permissions::from_mode(0o600)).map_err(|_| {
                // The file did change, so it is recorded although the apply fails.
                let _ = crate::settings_write::record(project, file, &observed);
                "local settings permission change failed".to_string()
            })?;
        }
        files.push(file);
    }
    let receipt_written = if receipt_now.as_deref() != Some(receipt.as_slice()) {
        crate::agents::write_replace(&s.receipt, receipt_now.as_deref(), &receipt)
    } else {
        Ok(())
    };
    // REQ-9, REQ-10: one line for an apply that changed the file, after its writes (a receipt
    // write has made the state folder by then). A line that cannot be appended fails nothing.
    let unrecorded =
        !files.is_empty() && crate::settings_write::record(project, file, &observed).is_err();
    if let Err(e) = receipt_written {
        return Err(if files.is_empty() {
            e
        } else {
            format!("partial apply: applied [{file}]; failed at {rel}: {e}")
        });
    }
    let created: Vec<&str> = if s.before.is_none() {
        files.clone()
    } else {
        vec![]
    };
    let mut out = json!({
        "state": if files.is_empty() { "unchanged" } else { "applied" },
        "files_changed": files,
        "files_created": created,
        "owned_keys": owned.keys().collect::<Vec<_>>(),
        "settings_sha256_before": s.before.as_deref().map(crate::digest),
        "settings_sha256_after": final_bytes.map(crate::digest),
        "host_loaded": "not_run",
        "execution_verified": "not_run",
    });
    if !observed.is_empty() {
        out[crate::settings_write::FIELD] = json!(observed);
    }
    if unrecorded {
        out["observation_recorded"] = json!(false);
    }
    if let (Some(r), Some(dir)) = (&replacing, &backup) {
        let kept = format!("{dir}/{}", settings_name(scope));
        out["state"] = json!("replaced");
        out["replaced_keys"] = json!(r.keys);
        out["backup_dir"] = json!(dir);
        out["revert"] = json!(format!(
            "from the project folder: cp '{kept}' '{file}' (MoAI then treats the restored value as your change and leaves it as it is)"
        ));
    }
    Ok(out)
}

/// One planned addition to `permissions.deny` of the root project settings file. It never goes
/// through the three-way plan of the managed keys: the file's `permissions` stays the user's, so
/// the receipt's `owned` list is neither read for this key nor changed by it.
pub(crate) struct DenyPlan {
    /// Binds the file, the receipt, the new bytes and the caller's `bind` bytes.
    pub(crate) digest: String,
    pub(crate) before_deny: Vec<String>,
    pub(crate) final_deny: Vec<String>,
    pub(crate) ignored: &'static str,
    pub(crate) sessions: &'static str,
    /// What the write would be refused for once the write checks enforce; report only.
    pub(crate) observed: Vec<Value>,
    state: SettingsState,
    /// The new settings bytes; `None` when the list stays as it is.
    after: Option<Vec<u8>>,
}

/// What [`deny_add_apply`] did.
pub(crate) struct DenyApplied {
    pub(crate) final_deny: Vec<String>,
    pub(crate) written: bool,
    pub(crate) created: bool,
    pub(crate) ignored: &'static str,
    pub(crate) sessions: &'static str,
    /// The folder that keeps the replaced original: absolute and relative to the project.
    pub(crate) backup: Option<(PathBuf, String)>,
    pub(crate) receipt_refreshed: bool,
    pub(crate) settings_sha256_before: Option<String>,
    pub(crate) settings_sha256_after: Option<String>,
    pub(crate) observed: Vec<Value>,
    pub(crate) unrecorded: bool,
}

fn check_deny_rules(rules: &[String]) -> Result<()> {
    if rules.len() > PERMISSION_RULES_MAX {
        return Err(format!(
            "permissions.deny must be at most {PERMISSION_RULES_MAX} rules; nothing written"
        ));
    }
    let ok = |s: &String| {
        !s.trim().is_empty()
            && s.chars().count() <= PERMISSION_RULE_CHARS_MAX
            && !s.chars().any(char::is_control)
    };
    if rules.iter().all(ok) {
        Ok(())
    } else {
        Err(format!(
            "permissions.deny rules must be non-empty one-line strings of at most {PERMISSION_RULE_CHARS_MAX} characters; nothing written"
        ))
    }
}

/// The `permissions.deny` list the file holds now; only that array is judged.
fn deny_rules_of(current: &Map<String, Value>) -> Result<Vec<String>> {
    let Some(permissions) = current.get("permissions") else {
        return Ok(Vec::new());
    };
    let Value::Object(permissions) = permissions else {
        return Err("permissions must be an object; nothing written".into());
    };
    let Some(deny) = permissions.get("deny") else {
        return Ok(Vec::new());
    };
    let Value::Array(rules) = deny else {
        return Err("permissions.deny must be an array of rules; nothing written".into());
    };
    let rules: Vec<String> = rules
        .iter()
        .map(|rule| rule.as_str().map(str::to_string))
        .collect::<Option<_>>()
        .ok_or_else(|| {
            format!(
                "permissions.deny rules must be non-empty one-line strings of at most {PERMISSION_RULE_CHARS_MAX} characters; nothing written"
            )
        })?;
    check_deny_rules(&rules)?;
    Ok(rules)
}

/// Plans the new `permissions.deny` list of `PROJECT/.claude/settings.json` that `extend` makes of
/// the list the file holds now; every other key and permission entry stays as it is. Never
/// writes. `bind` is bound into the digest next to the file, the receipt and the new bytes, so a
/// digest made for other picks, another file state or another receipt is never accepted. The file
/// is refused when it is a link, sits behind a linked `.claude` or state folder, is no JSON object
/// or is too large; an absent file is planned as created.
pub(crate) fn deny_add_plan(
    project: &Path,
    extend: &dyn Fn(&[String]) -> Vec<String>,
    bind: &[u8],
) -> Result<DenyPlan> {
    let state = settings_state_with(project, &Map::new(), SettingsScope::Project, false)?;
    let before_deny = deny_rules_of(&state.current)?;
    let final_deny = extend(&before_deny);
    check_deny_rules(&final_deny)?;
    let after = (final_deny != before_deny).then(|| {
        let mut candidate = state.current.clone();
        let permissions = candidate
            .entry("permissions")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(map) = permissions {
            map.insert("deny".into(), json!(final_deny));
        }
        let mut bytes = serde_json::to_vec_pretty(&candidate).expect("JSON object");
        bytes.push(b'\n');
        bytes
    });
    if after
        .as_ref()
        .is_some_and(|b| b.len() as u64 > SETTINGS_LIMIT)
    {
        return Err("rendered settings exceed the 256 KiB limit; refused".into());
    }
    let root = fs::canonicalize(project).map_err(|_| "project directory unavailable")?;
    let (ignored, sessions) = settings_reach(&root);
    let observed = crate::settings_write::entries(
        SETTINGS_FILE,
        state.before.as_deref(),
        &state.current,
        after.as_deref(),
    );
    let bound = serde_json::to_vec(&(
        "secret-deny",
        state.before.as_deref().map(crate::digest),
        state.receipt_before.as_deref().map(crate::digest),
        after.as_deref().map(crate::digest),
        crate::digest(bind),
    ))
    .expect("plan tuple");
    Ok(DenyPlan {
        digest: crate::digest(&bound),
        before_deny,
        final_deny,
        ignored,
        sessions,
        observed,
        state,
        after,
    })
}

/// Applies a plan of [`deny_add_plan`]: re-plans against the files now and writes nothing unless
/// the digest is the same. A file git ignores is refused before anything is kept or written.
/// Then the replaced original is kept in a new backup folder, the receipt (only when one exists)
/// records the intended file state as `pending`, the settings file is replaced atomically and the
/// receipt takes the new file state with its `owned` list as it was.
pub(crate) fn deny_add_apply(
    project: &Path,
    permission: &str,
    plan_digest: &str,
    extend: &dyn Fn(&[String]) -> Vec<String>,
    bind: &[u8],
) -> Result<DenyApplied> {
    // Authorization stays with the host; the reference is caller metadata, not a verifier.
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    let plan = deny_add_plan(project, extend, bind)?;
    let file = SETTINGS_FILE;
    if plan.ignored == "ignored" {
        return Err(format!(
            "git ignores {file}, so these rules would not reach sessions started in a worktree; track {file} (take it out of the ignore rules and add it to git), preview again and apply; nothing written"
        ));
    }
    if plan.digest != plan_digest {
        return Err("stale or altered plan; re-preview required".into());
    }
    let s = &plan.state;
    let mut out = DenyApplied {
        final_deny: plan.final_deny.clone(),
        written: false,
        created: false,
        ignored: plan.ignored,
        sessions: plan.sessions,
        backup: None,
        receipt_refreshed: false,
        settings_sha256_before: s.before.as_deref().map(crate::digest),
        settings_sha256_after: s.before.as_deref().map(crate::digest),
        observed: Vec::new(),
        unrecorded: false,
    };
    let Some(after) = plan.after.as_deref() else {
        return Ok(out);
    };
    if s.before.is_some() {
        out.backup = Some(keep_settings_original(
            project,
            SettingsScope::Project,
            s.before.as_deref(),
        )?);
    }
    let after_sha = crate::digest(after);
    let mut receipt_now = s.receipt_before.clone();
    let refresh = receipt_now.is_some();
    if refresh {
        let pending = receipt_bytes(
            file,
            &s.owned,
            out.settings_sha256_before.as_deref(),
            Some((&s.owned, &after_sha)),
        );
        crate::agents::write_replace(&s.receipt, receipt_now.as_deref(), &pending)?;
        receipt_now = Some(pending);
    }
    crate::agents::write_replace(&s.settings, s.before.as_deref(), after)?;
    let receipt_written = if refresh {
        let receipt = receipt_bytes(file, &s.owned, Some(&after_sha), None);
        crate::agents::write_replace(&s.receipt, receipt_now.as_deref(), &receipt)
    } else {
        Ok(())
    };
    out.written = true;
    out.created = s.before.is_none();
    out.settings_sha256_after = Some(after_sha);
    out.receipt_refreshed = refresh && receipt_written.is_ok();
    // One line for an apply that changed the file; a line that cannot be appended fails nothing.
    out.unrecorded = crate::settings_write::record(project, file, &plan.observed).is_err();
    out.observed = plan.observed.clone();
    if let Err(e) = receipt_written {
        let rel = crate::state_root::rel(project, SETTINGS_RECEIPT);
        return Err(format!(
            "partial apply: applied [{file}]; failed at {rel}: {e}"
        ));
    }
    Ok(out)
}

/// Makes the folder that keeps what an apply moves out of the project (a new
/// `settings-backups/<UTC>-project/` folder, as for a replaced settings original): absolute path
/// and path relative to the project.
pub(crate) fn backup_folder_of(project: &Path) -> Result<(PathBuf, String)> {
    let root = fs::canonicalize(project).map_err(|_| "project directory unavailable")?;
    backup_folder(&root, SettingsScope::Project)
}

/// Puts a `.gitignore` holding `*` in the backup root (once; an existing regular file is left
/// as it is), so no kept original under it is ever offered to git.
fn keep_out_of_git(backups: &Path) -> Result<()> {
    let ignore = backups.join(".gitignore");
    match fs::symlink_metadata(&ignore) {
        Ok(m) if m.is_file() => return Ok(()),
        Ok(_) => {
            return Err(format!(
                "{} is not a regular file; nothing applied",
                ignore.display()
            ))
        }
        Err(_) => {}
    }
    let made = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&ignore)
        .and_then(|mut f| {
            use std::io::Write;
            f.write_all(b"# moai settings backups (#2383): never committed\n*\n")
        });
    match made {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(format!(
            "writing {} failed ({e}); nothing applied",
            ignore.display()
        )),
    }
}

/// Keeps the existing settings file byte for byte in a new, exclusively created
/// `.moai-cli/settings-backups/<UTC>-<scope>/` folder before a confirmed replacement (#2383),
/// and reads it back. Returns the folder relative to the project.
pub(crate) fn keep_original(
    project: &Path,
    scope: SettingsScope,
    before: Option<&[u8]>,
) -> Result<String> {
    keep_settings_original(project, scope, before).map(|(_, rel)| rel)
}

/// [`keep_original`] that also answers the new folder's absolute path, for a caller that keeps
/// one more file in the same folder.
fn keep_settings_original(
    project: &Path,
    scope: SettingsScope,
    before: Option<&[u8]>,
) -> Result<(PathBuf, String)> {
    let before = before.ok_or("no settings file to keep; nothing applied")?;
    let root = fs::canonicalize(project).map_err(|_| "project directory unavailable")?;
    let (dir, rel) = backup_folder(&root, scope)?;
    keep_file(
        &dir,
        settings_name(scope),
        before,
        file_mode(&root.join(scope.file())),
    )?;
    Ok((dir, rel))
}

/// Makes the new, exclusively created, owner-only `<state>/settings-backups/<UTC>-<scope>/`
/// folder (and the backup root with its `*` ignore file when they are not there yet) for the
/// canonical project folder `root`. Answers its absolute path and its path relative to the project.
fn backup_folder(root: &Path, scope: SettingsScope) -> Result<(PathBuf, String)> {
    let backups = crate::state_root::path(root, SETTINGS_BACKUPS);
    refuse_symlink_dir(&crate::state_root::path(root, ""))?;
    refuse_symlink_dir(&backups)?;
    fs::create_dir_all(&backups).map_err(|e| {
        format!(
            "creating {} failed ({e}); nothing applied",
            backups.display()
        )
    })?;
    refuse_symlink_dir(&backups)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&backups, fs::Permissions::from_mode(0o700));
    }
    // Audit 6850258090 B1: the copies never reach git — one `*` ignore file covers every
    // backup folder — and never become more readable than the file they copy.
    keep_out_of_git(&backups)?;
    let stamp = crate::update::compact_stamp();
    let dir = crate::update::create_backup_dir(&backups, &stamp, scope.name())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| {
            format!(
                "making {} owner-only failed ({e}); nothing applied",
                dir.display()
            )
        })?;
    }
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("backup folder name unavailable")?;
    let rel = crate::state_root::rel(root, &format!("{SETTINGS_BACKUPS}/{name}"));
    Ok((dir, rel))
}

/// The permission bits of `path` when it is there, else owner-only; a kept copy never becomes more
/// readable than the file it copies.
fn file_mode(path: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::symlink_metadata(path)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0o600)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        0o600
    }
}

/// Keeps `bytes` as the new file `name` in the backup folder `dir` and reads them back.
fn keep_file(dir: &Path, name: &str, bytes: &[u8], mode: u32) -> Result<()> {
    let kept = dir.join(name);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let written = options.open(&kept).and_then(|mut f| {
        use std::io::Write;
        f.write_all(bytes)?;
        f.sync_all()
    });
    if let Err(e) = written {
        return Err(format!(
            "keeping the original in {} failed ({e}); nothing applied",
            kept.display()
        ));
    }
    if fs::read(&kept).ok().as_deref() != Some(bytes) {
        return Err(format!(
            "the kept original in {} does not match; nothing applied",
            kept.display()
        ));
    }
    Ok(())
}

/// Claude-only frontmatter fields a projection may add, with the values each accepts.
/// Fields that grant tools or register hooks (`allowed-tools`, `hooks`, ...) are not offered:
/// package content never widens permissions, and the RC1 hook set is empty (P04 = A).
const CLAUDE_FIELDS: [(&str, &[&str]); 9] = [
    ("when_to_use", &[]),
    ("argument-hint", &[]),
    ("model", &[]),
    ("agent", &[]),
    ("disable-model-invocation", &["true", "false"]),
    ("user-invocable", &["true", "false"]),
    ("effort", &["low", "medium", "high", "xhigh", "max"]),
    ("context", &["fork"]),
    ("shell", &["bash", "powershell"]),
];

/// The YAML scalar for one added field: an enumerated word as is, free text as a JSON
/// (YAML double-quoted) string on a single line.
fn field_value(key: &str, value: &Value) -> Result<String> {
    let (_, allowed) = CLAUDE_FIELDS
        .iter()
        .find(|(k, _)| *k == key)
        .ok_or("unknown claude frontmatter field")?;
    let word = match value {
        Value::Bool(b) => b.to_string(),
        Value::String(s) => s.clone(),
        _ => return Err("invalid claude frontmatter value".into()),
    };
    if !allowed.is_empty() {
        return if allowed.contains(&word.as_str()) {
            Ok(word)
        } else {
            Err("invalid claude frontmatter value".into())
        };
    }
    if word.trim().is_empty() || word.len() > 1024 || word.chars().any(char::is_control) {
        return Err("invalid claude frontmatter value".into());
    }
    Ok(serde_json::to_string(&word).expect("string"))
}

/// Splits `---\n<frontmatter>\n---\n<body>`; the body is returned as raw bytes.
fn split_frontmatter(bytes: &[u8]) -> Result<(&str, &[u8])> {
    let rest = bytes
        .strip_prefix(b"---\n")
        .ok_or("SKILL.md frontmatter missing")?;
    let end = rest
        .windows(5)
        .position(|w| w == b"\n---\n")
        .ok_or("SKILL.md frontmatter missing")?;
    let fm = std::str::from_utf8(&rest[..end]).map_err(|_| "SKILL.md is not UTF-8")?;
    Ok((fm, &rest[end + 5..]))
}

/// Renders the Claude projection of `package` (the common skill directory). `skills_root` is
/// the target `.claude/skills` directory (personal or project); when it does not exist yet a
/// session that is already running needs `/reload-skills` to see the skill. Never writes.
pub fn projection(package: &Path, skills_root: &Path, added: &Map<String, Value>) -> Result<Value> {
    let package_digest = crate::package_digest(package)?;
    let skill = read_bounded(&package.join("SKILL.md")).ok_or("package SKILL.md missing")?;
    let (fm, body) = split_frontmatter(&skill)?;
    let present: Vec<&str> = fm
        .lines()
        .filter(|l| !l.starts_with([' ', '\t', '#']))
        .filter_map(|l| l.split_once(':').map(|(k, _)| k.trim()))
        .collect();
    if !present.contains(&"name") || !present.contains(&"description") {
        return Err("SKILL.md frontmatter missing".into());
    }
    let mut keys: Vec<&String> = added.keys().collect();
    keys.sort();
    let mut lines = String::new();
    let mut recorded = Map::new();
    for key in keys {
        if present.contains(&key.as_str()) {
            return Err("canonical frontmatter field override refused".into());
        }
        let scalar = field_value(key, &added[key])?;
        lines.push_str(&format!("{key}: {scalar}\n"));
        recorded.insert(key.clone(), added[key].clone());
    }
    let mut projected = format!("---\n{fm}\n{lines}---\n").into_bytes();
    projected.extend_from_slice(body);
    let reload = fs::symlink_metadata(skills_root).is_err();
    Ok(json!({
        "skill_md": String::from_utf8(projected.clone()).expect("UTF-8 parts"),
        "manifest": {
            "canonical_package_digest": package_digest,
            "canonical_skill_sha256": crate::digest(&skill),
            "projected_skill_sha256": crate::digest(&projected),
            "body_sha256": crate::digest(body),
            "frontmatter_added": recorded,
            "supporting_files": "byte-identical copies of the package",
        },
        "target": text(&skills_root.join(crate::update::SKILL_DIR))?,
        "reload_skills_required": reload,
        "files_created": false,
        "host_loaded": "not_run",
        "execution_verified": "not_run",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #2511: the documented five-second `claude --version` probe is pinned here, by value,
    /// so the CLI tests in `tests/product_cli.rs` can bound wall time generously under load.
    #[test]
    fn version_probe_deadline_is_five_seconds() {
        assert_eq!(VERSION_TIMEOUT, Duration::from_secs(5));
    }

    fn package() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
    }
    fn added(pairs: &[(&str, Value)]) -> Map<String, Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn projection_keeps_the_canonical_body_and_records_additions() {
        let skills = tempfile::TempDir::new().unwrap();
        let canonical = fs::read(package().join("SKILL.md")).unwrap();
        let plain = projection(&package(), skills.path(), &Map::new()).unwrap();
        assert_eq!(plain["skill_md"].as_str().unwrap().as_bytes(), canonical);
        assert_eq!(plain["reload_skills_required"], json!(false));
        assert_eq!(plain["files_created"], json!(false));
        let v = projection(
            &package(),
            &skills.path().join("absent"),
            &added(&[
                ("user-invocable", json!(true)),
                ("effort", json!("high")),
                ("when_to_use", json!("say \"moai\": plan")),
            ]),
        )
        .unwrap();
        let text = v["skill_md"].as_str().unwrap();
        let (fm, body) = split_frontmatter(text.as_bytes()).unwrap();
        assert_eq!(body, split_frontmatter(&canonical).unwrap().1);
        assert_eq!(v["manifest"]["body_sha256"], json!(crate::digest(body)));
        assert!(fm.ends_with(
            "effort: high\nuser-invocable: true\nwhen_to_use: \"say \\\"moai\\\": plan\""
        ));
        assert_eq!(v["manifest"]["frontmatter_added"]["effort"], json!("high"));
        assert_eq!(v["reload_skills_required"], json!(true));
    }

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    // Ported from tests/claude_settings_plan_test.py (the provisional Python planner).
    #[test]
    fn claude_settings_adds_only_selected_keys_and_preserves_unknown_values() {
        let current = obj(json!({"model": "sonnet", "hooks": {"Start": [{"user": true}]}}));
        let (result, conflicts) = plan_settings(
            &Map::new(),
            &current,
            &obj(json!({"outputStyle": "MoAI-Easy"})),
        )
        .unwrap();
        assert!(conflicts.is_empty());
        let mut expected = current.clone();
        expected.insert("outputStyle".into(), json!("MoAI-Easy"));
        assert_eq!(result.unwrap(), expected);
    }

    #[test]
    fn claude_settings_user_owned_or_modified_setting_is_a_whole_plan_conflict() {
        let current =
            obj(json!({"model": "sonnet", "statusLine": {"type": "command", "command": "orca"}}));
        let desired = obj(
            json!({"outputStyle": "MoAI-Easy", "statusLine": {"type": "command", "command": "moai"}}),
        );
        let (result, conflicts) = plan_settings(&Map::new(), &current, &desired).unwrap();
        assert_eq!(result, None);
        assert_eq!(conflicts, ["statusLine"]);
    }

    /// #2383: a confirmed replacement is offered only for keys a caller may set and only when
    /// a file exists to keep; `hooks` stays with `hooks-apply`.
    #[test]
    fn a_replacement_is_offered_only_for_settable_keys_of_an_existing_file() {
        let current = obj(json!({"statusLine": {"command": "mine"}, "hooks": {"x": 1}}));
        let desired = obj(json!({"statusLine": {"command": "moai"}, "hooks": {"x": 1}}));
        let offer = |keys: &[&str], before: Option<&[u8]>| {
            let keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
            replacement(
                SettingsScope::Project,
                before,
                None,
                &Map::new(),
                &current,
                &desired,
                &keys,
                b"{}",
            )
        };
        let r = offer(&["statusLine"], Some(b"{}")).expect("offered");
        assert_eq!(r.keys, ["statusLine"]);
        assert_eq!(r.replace_with["statusLine"], json!({"command": "moai"}));
        assert!(r.token.starts_with("settings-replace:project:"));
        assert!(offer(&["hooks"], Some(b"{}")).is_none());
        assert!(offer(&["statusLine", "hooks"], Some(b"{}")).is_none());
        assert!(offer(&["statusLine"], None).is_none());
        assert!(offer(&[], Some(b"{}")).is_none());
    }

    #[test]
    fn claude_settings_three_way_update_idempotence_and_user_drift() {
        let baseline = obj(json!({"outputStyle": "old"}));
        let new = obj(json!({"outputStyle": "new"}));
        let (result, c) =
            plan_settings(&baseline, &obj(json!({"outputStyle": "old"})), &new).unwrap();
        assert_eq!((result.clone(), c.len()), (Some(new.clone()), 0));
        // Re-running against the applied file plans no change.
        let again = plan_settings(&new, &result.clone().unwrap(), &new).unwrap();
        assert_eq!(again, (result, vec![]));
        let user = obj(json!({"outputStyle": "user"}));
        assert_eq!(
            plan_settings(&baseline, &user, &obj(json!({"outputStyle": "old"}))).unwrap(),
            (Some(user.clone()), vec![])
        );
        assert_eq!(
            plan_settings(&baseline, &user, &new).unwrap(),
            (None, vec!["outputStyle".to_string()])
        );
    }

    #[test]
    fn claude_settings_missing_null_and_boolean_are_distinct() {
        let p = |b, c, d| plan_settings(&obj(b), &obj(c), &obj(d)).unwrap();
        assert_eq!(
            p(
                json!({}),
                json!({"outputStyle": null}),
                json!({"outputStyle": "new"})
            ),
            (None, vec!["outputStyle".to_string()])
        );
        assert_eq!(
            p(
                json!({"outputStyle": null}),
                json!({"outputStyle": null}),
                json!({})
            ),
            (Some(Map::new()), vec![])
        );
        assert_eq!(
            p(
                json!({"outputStyle": true}),
                json!({"outputStyle": 1}),
                json!({"outputStyle": false})
            ),
            (None, vec!["outputStyle".to_string()])
        );
    }

    #[test]
    fn claude_settings_refuses_unmanaged_keys_and_keeps_order() {
        for (b, d) in [
            // `permissions` (#2244), `hooks` (#2238), `env` and `model` (#2936 R8) are managed;
            // `enabledPlugins` is managed since SPEC-20261122-project-scale-settings;
            // `cleanupPeriodDays` stays unmanaged.
            (json!({}), json!({"cleanupPeriodDays": 30})),
            (json!({"cleanupPeriodDays": 30}), json!({})),
        ] {
            let err = plan_settings(&obj(b), &Map::new(), &obj(d)).unwrap_err();
            assert_eq!(
                crate::contract::classify(&err),
                crate::contract::Kind::InvalidInput
            );
        }
        // `hooks` is managed since #2238: a desired value plans, it is not refused.
        let (planned, conflicts) =
            plan_settings(&Map::new(), &Map::new(), &obj(json!({"hooks": {}}))).unwrap();
        assert!(conflicts.is_empty());
        assert_eq!(planned.unwrap()["hooks"], json!({}));
        // Removing an owned key keeps the user's other keys where they were.
        let current: Map<String, Value> =
            serde_json::from_str(r#"{"z":1,"outputStyle":"MoAI","a":2,"m":3}"#).unwrap();
        let (result, _) =
            plan_settings(&obj(json!({"outputStyle": "MoAI"})), &current, &Map::new()).unwrap();
        let keys: Vec<&String> = result.as_ref().unwrap().keys().collect();
        let mut expected: Vec<&String> = current.keys().filter(|k| *k != "outputStyle").collect();
        assert_eq!(keys, expected);
        expected.sort();
        assert_eq!(result.unwrap().len(), expected.len());
    }

    // #2244 (I7): `permissions` is a managed key; values that widen access are refused.
    #[test]
    fn claude_settings_plans_a_narrowing_permissions_key() {
        let desired = obj(json!({"permissions": {
            "allow": ["Bash(cargo test *)"], "deny": ["Bash(git push *)"], "ask": [],
            "defaultMode": "plan"}}));
        let (result, conflicts) = plan_settings(&Map::new(), &Map::new(), &desired).unwrap();
        assert!(conflicts.is_empty());
        assert_eq!(result.unwrap()["permissions"], desired["permissions"]);
        for mode in ["default", "acceptEdits", "plan", "dontAsk"] {
            let d = obj(json!({"permissions": {"defaultMode": mode}}));
            assert!(
                plan_settings(&Map::new(), &Map::new(), &d).is_ok(),
                "{mode}"
            );
        }
        // A user-authored permissions key MoAI never owned is a conflict, not an overwrite.
        let current = obj(json!({"permissions": {"allow": ["Read"]}}));
        let (result, conflicts) = plan_settings(&Map::new(), &current, &desired).unwrap();
        assert_eq!((result, conflicts), (None, vec!["permissions".to_string()]));
    }

    #[test]
    fn claude_settings_refuses_permissions_that_widen_or_are_malformed() {
        let rule = |n: usize| "R".repeat(n);
        let many = |n: usize| vec!["Read"; n];
        let refused = [
            json!({"permissions": {"defaultMode": "bypassPermissions"}}),
            json!({"permissions": {"defaultMode": "auto"}}),
            json!({"permissions": {"defaultMode": "unknownMode"}}),
            json!({"permissions": {"additionalDirectories": ["/"]}}),
            json!({"permissions": {"disableBypassPermissionsMode": "disable"}}),
            json!({"permissions": {"allow": "Read"}}),
            json!({"permissions": {"allow": [1]}}),
            json!({"permissions": {"deny": [""]}}),
            json!({"permissions": {"ask": [rule(257)]}}),
            json!({"permissions": {"allow": many(257)}}),
            json!({"permissions": {"allow": ["Read\nBash"]}}),
            json!({"permissions": ["Read"]}),
        ];
        for d in refused {
            let err = plan_settings(&Map::new(), &Map::new(), &obj(d.clone())).unwrap_err();
            assert_eq!(
                crate::contract::classify(&err),
                crate::contract::Kind::InvalidInput,
                "{d}: {err}"
            );
        }
        // Edges: 256 characters per rule and 256 rules per list are accepted.
        for d in [
            json!({"permissions": {"ask": [rule(256)]}}),
            json!({"permissions": {"allow": many(256)}}),
        ] {
            assert!(plan_settings(&Map::new(), &Map::new(), &obj(d)).is_ok());
        }
    }

    #[test]
    fn an_unknown_permissions_key_is_shown_without_a_split_token() {
        // an obviously fake token, split by a zero-width space; the permissions check itself
        // prints the key the way every refusal does, whoever calls it.
        let token = format!("ghp_{}", "x".repeat(36));
        let split = format!("ghp_{}\u{200B}{}", "x".repeat(18), "x".repeat(18));
        let mut map = Map::new();
        map.insert(split, json!(["Read"]));
        let err = check_permissions(&Value::Object(map)).unwrap_err();
        assert!(err.contains("unknown permissions key"), "{err}");
        assert!(err.contains("looks like a credential"), "{err}");
        assert!(!err.contains(&token) && !err.contains("ghp_"), "{err:?}");
    }

    // SETTINGS-PRESERVE: every case runs in a temporary project; no real settings are touched.
    fn project_with(settings: Option<&str>) -> tempfile::TempDir {
        let p = tempfile::TempDir::new().unwrap();
        if let Some(text) = settings {
            fs::create_dir(p.path().join(".claude")).unwrap();
            fs::write(p.path().join(SETTINGS_FILE), text).unwrap();
        }
        p
    }
    fn sha(p: &Path) -> Option<String> {
        fs::read(p).ok().map(|b| crate::digest(&b))
    }
    fn apply_now(p: &Path, desired: &Map<String, Value>) -> Result<Value> {
        let plan = settings_plan(p, desired)?;
        settings_apply(
            p,
            desired,
            plan["plan_digest"].as_str().unwrap(),
            "test-ref",
        )
    }
    const USER_FILE: &str = "{\n  \"model\": \"sonnet\",\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"user\": true\n      }\n    ]\n  },\n  \"zz-unknown\": 1\n}\n";

    #[test]
    fn claude_settings_apply_creates_preserves_and_is_idempotent() {
        // Created from nothing; the receipt owns what MoAI set.
        let p = project_with(None);
        let style = obj(json!({"outputStyle": "MoAI"}));
        let r = apply_now(p.path(), &style).unwrap();
        assert_eq!(r["files_created"], json!([SETTINGS_FILE]));
        assert_eq!(
            fs::read_to_string(p.path().join(SETTINGS_FILE)).unwrap(),
            "{\n  \"outputStyle\": \"MoAI\"\n}\n"
        );
        // An existing user file keeps every byte; the managed key is appended at the end.
        let p = project_with(Some(USER_FILE));
        let line = obj(json!({"statusLine": {"type": "command", "command": "moai-statusline"}}));
        let r = apply_now(p.path(), &line).unwrap();
        assert_eq!(r["state"], json!("applied"));
        assert_eq!(r["owned_keys"], json!(["statusLine"]));
        let after = fs::read_to_string(p.path().join(SETTINGS_FILE)).unwrap();
        let expected = USER_FILE.replacen(
            "  \"zz-unknown\": 1\n}",
            "  \"zz-unknown\": 1,\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"moai-statusline\"\n  }\n}",
            1,
        );
        assert_eq!(after, expected);
        // Re-running plans and writes nothing: same bytes, same receipt.
        let receipt = p
            .path()
            .join(crate::PROJECT_STATE_DIR)
            .join(SETTINGS_RECEIPT);
        let (s1, r1) = (sha(&p.path().join(SETTINGS_FILE)), sha(&receipt));
        assert_eq!(
            settings_plan(p.path(), &line).unwrap()["action"],
            json!("unchanged")
        );
        let again = apply_now(p.path(), &line).unwrap();
        assert_eq!(again["state"], json!("unchanged"));
        assert_eq!(
            (sha(&p.path().join(SETTINGS_FILE)), sha(&receipt)),
            (s1, r1)
        );
        // Dropping the key from `desired` removes only what MoAI owned.
        apply_now(p.path(), &Map::new()).unwrap();
        assert_eq!(
            fs::read_to_string(p.path().join(SETTINGS_FILE)).unwrap(),
            USER_FILE
        );
    }

    #[test]
    fn claude_settings_apply_refuses_conflicts_stale_plans_and_bad_targets() {
        // A user statusLine is a conflict; the file stays byte-identical.
        let user = "{\"statusLine\":{\"type\":\"command\",\"command\":\"orca\"}}";
        let p = project_with(Some(user));
        let path = p.path().join(SETTINGS_FILE);
        let before = sha(&path);
        let desired = obj(json!({"statusLine": {"type": "command", "command": "moai"}}));
        let plan = settings_plan(p.path(), &desired).unwrap();
        assert_eq!(plan["action"], json!("conflict"));
        let err = settings_apply(
            p.path(),
            &desired,
            plan["plan_digest"].as_str().unwrap(),
            "r",
        )
        .unwrap_err();
        assert_eq!(
            crate::contract::classify(&err),
            crate::contract::Kind::Conflict,
            "{err}"
        );
        assert_eq!(sha(&path), before);
        // A user edit after the preview makes the plan stale.
        let p = project_with(Some(USER_FILE));
        let style = obj(json!({"outputStyle": "MoAI"}));
        let plan = settings_plan(p.path(), &style).unwrap();
        fs::write(p.path().join(SETTINGS_FILE), "{\"model\":\"opus\"}\n").unwrap();
        let err = settings_apply(p.path(), &style, plan["plan_digest"].as_str().unwrap(), "r")
            .unwrap_err();
        assert_eq!(
            crate::contract::classify(&err),
            crate::contract::Kind::StalePlan
        );
        assert_eq!(
            fs::read_to_string(p.path().join(SETTINGS_FILE)).unwrap(),
            "{\"model\":\"opus\"}\n"
        );
        // An identical value the user already had is not adopted, and the file is untouched.
        let p = project_with(Some("{\"outputStyle\": \"MoAI\"}\n"));
        let r = apply_now(p.path(), &style).unwrap();
        assert_eq!(
            (r["state"].clone(), r["owned_keys"].clone()),
            (json!("unchanged"), json!([]))
        );
        // Placeholder permission, non-object JSON, and a symlinked settings file are refused.
        let p = project_with(Some("[1]"));
        let plan_err = settings_plan(p.path(), &style).unwrap_err();
        assert_eq!(
            crate::contract::classify(&plan_err),
            crate::contract::Kind::Conflict
        );
        let p = project_with(None);
        let plan = settings_plan(p.path(), &style).unwrap();
        let err = settings_apply(
            p.path(),
            &style,
            plan["plan_digest"].as_str().unwrap(),
            "placeholder",
        )
        .unwrap_err();
        assert_eq!(
            crate::contract::classify(&err),
            crate::contract::Kind::PermissionReferenceMissing
        );
        #[cfg(unix)]
        {
            let outside = tempfile::TempDir::new().unwrap();
            fs::write(outside.path().join("s.json"), "{}").unwrap();
            fs::create_dir(p.path().join(".claude")).unwrap();
            std::os::unix::fs::symlink(outside.path().join("s.json"), p.path().join(SETTINGS_FILE))
                .unwrap();
            assert!(settings_plan(p.path(), &style).is_err());
            assert_eq!(
                fs::read_to_string(outside.path().join("s.json")).unwrap(),
                "{}"
            );
        }
        assert!(!p.path().join(crate::PROJECT_STATE_DIR).exists());
    }

    /// Codex review #2044 (1): an apply interrupted between the settings write and the final
    /// receipt write is completed by a re-run, without losing or adopting ownership.
    #[test]
    fn claude_settings_interrupted_apply_resumes_from_the_pending_receipt() {
        let line = obj(json!({"statusLine": {"type": "command", "command": "moai-statusline"}}));
        let mut landed = obj(serde_json::from_str(USER_FILE).unwrap());
        landed.insert("statusLine".into(), line["statusLine"].clone());
        let mut landed_bytes = serde_json::to_vec_pretty(&landed).unwrap();
        landed_bytes.push(b'\n');
        let user_sha = crate::digest(USER_FILE.as_bytes());
        let pending = receipt_bytes(
            SETTINGS_FILE,
            &Map::new(),
            Some(&user_sha),
            Some((&line, &crate::digest(&landed_bytes))),
        );
        let setup = |settings: &[u8]| {
            let p = project_with(None);
            fs::create_dir_all(p.path().join(".claude")).unwrap();
            fs::write(p.path().join(SETTINGS_FILE), settings).unwrap();
            let receipt = p
                .path()
                .join(crate::PROJECT_STATE_DIR)
                .join(SETTINGS_RECEIPT);
            fs::create_dir_all(receipt.parent().unwrap()).unwrap();
            fs::write(&receipt, &pending).unwrap();
            (p, receipt)
        };
        // The settings write landed: the re-run only finishes the receipt and owns the key.
        let (p, receipt) = setup(&landed_bytes);
        let r = apply_now(p.path(), &line).unwrap();
        assert_eq!(r["state"], json!("unchanged"));
        assert_eq!(r["owned_keys"], json!(["statusLine"]));
        let done: Value = serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
        assert!(done.get("pending").is_none());
        // ... so removing the key later removes MoAI's value and restores the user's bytes.
        apply_now(p.path(), &Map::new()).unwrap();
        assert_eq!(
            fs::read_to_string(p.path().join(SETTINGS_FILE)).unwrap(),
            USER_FILE
        );
        // The settings write did not land: the re-run applies it as if for the first time.
        let (p, _) = setup(USER_FILE.as_bytes());
        let r = apply_now(p.path(), &line).unwrap();
        assert_eq!(
            (r["state"].clone(), r["owned_keys"].clone()),
            (json!("applied"), json!(["statusLine"]))
        );
        assert_eq!(
            fs::read(p.path().join(SETTINGS_FILE)).unwrap(),
            landed_bytes
        );
        // Neither side: someone else changed the file meanwhile; nothing is guessed.
        let (p, _) = setup(b"{\"model\":\"opus\"}\n");
        let err = settings_plan(p.path(), &line).unwrap_err();
        assert_eq!(
            crate::contract::classify(&err),
            crate::contract::Kind::Conflict,
            "{err}"
        );
    }

    /// Codex review #2044 (3): the planner offers nothing the writer would refuse.
    #[test]
    fn claude_settings_size_limit_matches_the_writer() {
        let big = format!("{{\"pad\":\"{}\"}}", "x".repeat(SETTINGS_LIMIT as usize));
        let p = project_with(Some(&big));
        let style = obj(json!({"outputStyle": "MoAI"}));
        assert!(settings_plan(p.path(), &style).is_err());
        let p = project_with(None);
        let huge = obj(
            json!({"statusLine": {"type": "command", "command": "x".repeat(SETTINGS_LIMIT as usize)}}),
        );
        let err = settings_plan(p.path(), &huge).unwrap_err();
        assert!(err.contains("256 KiB"), "{err}");
        assert!(!p.path().join(SETTINGS_FILE).exists());
    }

    #[test]
    fn projection_refuses_overrides_grants_and_bad_values() {
        let skills = tempfile::TempDir::new().unwrap();
        for (k, v, msg) in [
            (
                "name",
                json!("other"),
                "canonical frontmatter field override refused",
            ),
            (
                "description",
                json!("x"),
                "canonical frontmatter field override refused",
            ),
            (
                "allowed-tools",
                json!("Bash"),
                "unknown claude frontmatter field",
            ),
            ("hooks", json!("x"), "unknown claude frontmatter field"),
            ("effort", json!("ultra"), "invalid claude frontmatter value"),
            (
                "user-invocable",
                json!("yes"),
                "invalid claude frontmatter value",
            ),
            (
                "when_to_use",
                json!("two\nlines"),
                "invalid claude frontmatter value",
            ),
            ("model", json!(3), "invalid claude frontmatter value"),
        ] {
            let err = projection(&package(), skills.path(), &added(&[(k, v)])).unwrap_err();
            assert_eq!(err, msg, "{k}");
            assert_ne!(
                crate::contract::classify(&err),
                crate::contract::Kind::Internal
            );
        }
    }

    #[test]
    fn version_parsing_is_strict() {
        assert_eq!(parse_version("2.1.319 (Claude Code)\n"), Some((2, 1, 319)));
        assert_eq!(parse_version("2.1.277"), Some((2, 1, 277)));
        for bad in [
            "",
            "Claude Code 2.1.319",
            "2.1",
            "2.1.x",
            "2.1.3.4",
            "v2.1.300",
        ] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
        assert!(MIN_AGENTS_VERSION <= (2, 1, 277) && (2, 1, 276) < MIN_AGENTS_VERSION);
    }

    #[cfg(unix)]
    #[test]
    fn version_cleanup_does_not_acknowledge_a_failed_group_signal() {
        let tmp = tempfile::tempdir().unwrap();
        for program in [
            tmp.path().join("missing-kill"),
            PathBuf::from("/usr/bin/false"),
        ] {
            let mut cmd = Command::new("/bin/sleep");
            cmd.arg("25")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
            let mut child = cmd.spawn().unwrap();
            assert!(!stop_version_probe(&mut child, &program));
            assert!(
                child.try_wait().unwrap().is_some(),
                "the leader must be reaped"
            );
        }
    }
}
