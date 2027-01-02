//! Background binary auto-update (SPEC-20261204-auto-install-update): the check the
//! `moai` run schedules at most once a day, in a detached child whose stdio is null, so
//! the user never waits on it.
//!
//! Decisions this module documents (the SPEC's D-1 to D-5 and the implementation picks the
//! task asks to record):
//!
//! - Off names (D-4, following the official `DISABLE_AUTOUPDATER` model): the environment
//!   variable `MOAI_AUTO_UPDATE` — `0`, `false`, `off` or `no` turns the automatic check
//!   off, `1`, `true`, `on` or `yes` turns it on over the profile setting, anything else is
//!   ignored — and the profile setting `<state>/config/auto-update.yaml`, the JSON-subset
//!   file the other `config` files use, whose `auto_update: false` turns it off (an absent
//!   key leaves it on; a key that is not a boolean counts as off, never as on; an absent
//!   file leaves it on).
//! - Local development builds (D-4, REQ-5): every non-release build's version ends in
//!   `-dev` (`<head>.<yearweek>.<serial>-dev.<build>`, `headver::build_numbered`, the local build
//!   counter included; the earlier `-dev+<build>` and `<head>.<yearweek>.<build>-dev` too), so a `-dev`
//!   running build never schedules a check, a `-dev` installed build is never updated, and
//!   a check that sees a non-empty `MOAI_LOCAL_BUILD` in its environment downloads nothing
//!   and changes nothing.
//! - Release source (D-2): the GitHub releases of this repository, tags `moai-adk-v<version>`.
//!   The base URL is a seam ([`Opts::base_url`], the hidden `--base-url` of the
//!   `auto-update-check` subcommand); the production default names the releases API. The
//!   metadata shape is the GitHub releases API subset: an array of releases, each with
//!   `tag_name`, `prerelease` and `assets` (`name`, `browser_download_url`). The binary
//!   asset is named `moai-<os>-<arch><exe suffix>` of `std::env::consts`, the checksum
//!   asset that name plus `.sha256`, and the checksum file one `sha256sum` line
//!   (`<64 hex>  <asset name>`). The built-in client speaks plain HTTP only, so a release
//!   flow that publishes over HTTPS is quietly waited for until a TLS client or a plain
//!   HTTP mirror exists; every failure stays quiet and retries in the next window (REQ-2).
//! - Input guard (SPEC-20261207-auto-update-version-guard): a release is used only when its tag
//!   version is `<head>.<yearweek>.<build>` with an optional `-dev` and its build number
//!   ([`version_allowed`]) and
//!   its asset URLs, like the base URL, are `https` or an `http` URL whose host is a loopback
//!   name ([`url_allowed`], the seam the tests use); any other release is skipped before a
//!   request. Signature verification is not part of it.
//! - Channel (D-5): the installed binary's version decides — a version that carries a
//!   pre-release suffix (any `-suffix` other than a development mark) follows the rc channel (newest
//!   release whose `prerelease` is true), every other version the release channel (newest
//!   release whose `prerelease` is false). `Opts::channel_override` exists for a later
//!   setting; nothing sets it today.
//! - Install (REQ-3): the verified bytes expand into `<state>/versions/<version>/bin/` by a
//!   write beside the final name and one rename, and the bin link `<state>/path/moai` is
//!   swapped by one rename of a link written beside it — never an in-place write of a
//!   running binary — so the previous version folder stays in place.
//! - What is checked ([`installed_build`]): the installed build is the one the bin link
//!   names. A `path/moai` that is not a link of the `../versions/<v>/bin/` shape means
//!   nothing is installed in this layout and the check is a quiet no-op — a developer's
//!   build outside the versions layout is never overwritten.
//!
//! Every path this module writes sits under the `state`, `config`, `versions` and `path`
//! top-level names of [`moai_cli::home_layout`]; it refuses a symlink on any component it
//! writes through, and it never touches the user's real HOME in a test (tests run it under
//! temporary HOMEs against a local listener).

use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How the check answered; nothing here is printed — the answer is read from disk (the
/// version folders, the bin link and the markers).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to do: the reason names the gate that skipped the check.
    Skipped(&'static str),
    /// The check ran; the channel's newest release is not newer.
    Current,
    /// The check ran and installed this version; the pending marker names it.
    Installed(String),
    /// The check ran and a step failed; nothing changed.
    Failed(&'static str),
}

/// The release channel a version follows (D-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Release,
    Rc,
}

/// One check request. `home` is the HOME whose state folder holds the installation;
/// `base_url` replaces the production release source (the test seam); `channel_override`
/// is unset today (D-5).
#[derive(Debug, Clone)]
pub struct Opts {
    pub home: PathBuf,
    pub base_url: Option<String>,
    pub channel_override: Option<Channel>,
}

/// The production release source: the GitHub releases API of this repository (D-2).
pub const DEFAULT_BASE_URL: &str = "https://api.github.com/repos/modu-ai/moai-adk/releases";

/// The once-a-day window (REQ-1): a last-check marker younger than this skips the check.
const WINDOW_SECS: u64 = 86_400;
/// Largest metadata read; a larger answer is a failure, not a truncation.
const METADATA_CAP: usize = 4 * 1024 * 1024;
/// A release binary may legitimately be tens of MiB; this only refuses absurd answers
/// (the same bound as the binary hashing of `install`).
const BINARY_CAP: usize = 512 * 1024 * 1024;
/// Largest checksum file read.
const CHECKSUM_CAP: usize = 64 * 1024;
/// The client's connect and write bound; a slow server consumes the window, never the
/// user's command.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// The client's read bound per `read` call.
const READ_TIMEOUT: Duration = Duration::from_secs(15);
/// Largest HTTP head read before the answer is judged malformed.
const HEAD_CAP: usize = 64 * 1024;
/// The environment variable of the off switch (D-4; the names are documented in the
/// module comment and the release notes).
const OFF_ENV: &str = "MOAI_AUTO_UPDATE";

/// Whether a check is due: the last-check marker is missing, unreadable or older than a
/// day (REQ-1). Reads at most one small file and never creates the state folder.
pub fn should_check(home: &Path) -> bool {
    let file = moai_cli::update::last_check_file(home);
    let Ok(meta) = std::fs::symlink_metadata(&file) else {
        return true;
    };
    if !meta.is_file() || meta.len() > 64 {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(&file) else {
        return true;
    };
    match text.trim().parse::<u64>() {
        Ok(last) => now_secs().saturating_sub(last) >= WINDOW_SECS,
        Err(_) => true,
    }
}

/// The gate the running `moai` applies before it schedules a child (REQ-5): a development
/// build of the running binary never schedules anything. Every non-release build ends in
/// `-dev` (`headver::build_numbered`), the local build counter included: `<head>.<yearweek>.<serial>-dev.
/// <build>`, or the earlier `-dev+<build>` and `<head>.<yearweek>.<build>-dev`.
pub fn running_build_is_dev() -> bool {
    moai_cli::headver::is_dev(moai_cli::BUILD_VERSION)
}

/// Runs the check and stays quiet whatever it answers; the hidden `auto-update-check`
/// subcommand calls this in the scheduled child.
pub fn run_check(opts: &Opts) -> Outcome {
    check(opts)
}

/// The check itself: off gates, the once-a-day window, the release metadata, the download,
/// the checksum verify, the expand and the link swap. Any failure leaves the installation
/// exactly as it was (REQ-2) and answers [`Outcome::Failed`].
pub fn check(opts: &Opts) -> Outcome {
    let home = opts.home.as_path();
    // Off gates first: they touch nothing on disk and reach nothing on the network (REQ-5).
    if local_build_env() {
        return Outcome::Skipped("local build counter");
    }
    match env_switch() {
        Switch::Off => return Outcome::Skipped("environment variable"),
        Switch::Unset if off_by_setting(home) => return Outcome::Skipped("profile setting"),
        _ => {}
    }
    if moai_cli::home_write::check(home).is_err() {
        return Outcome::Skipped("home refuses writes");
    }
    let Some((version, channel, _link)) = installed_build(home) else {
        return Outcome::Skipped("no installed layout");
    };
    if moai_cli::headver::is_dev(&version) {
        return Outcome::Skipped("development build");
    }
    if !should_check(home) {
        return Outcome::Skipped("window");
    }
    // The window is consumed first: a failed or slow check retries in the next window
    // (the SPEC's risks), never on every command.
    if write_last_check(home).is_err() {
        return Outcome::Failed("last-check marker");
    }
    let base = opts
        .base_url
        .clone()
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
    let channel = opts.channel_override.unwrap_or(channel);
    let Ok(metadata) = fetch_bytes(&base, METADATA_CAP) else {
        return Outcome::Failed("release metadata");
    };
    let Ok(metadata) = serde_json::from_slice::<serde_json::Value>(&metadata) else {
        return Outcome::Failed("release metadata");
    };
    let Some((newest, binary_url, checksum_url)) = newest_of_channel(&metadata, channel) else {
        return Outcome::Current;
    };
    if !moai_cli::headver::is_newer(&newest, &version) {
        return Outcome::Current;
    }
    let Some(checksum_url) = checksum_url else {
        return Outcome::Failed("checksum asset missing");
    };
    let Ok(bytes) = fetch_bytes(&binary_url, BINARY_CAP) else {
        return Outcome::Failed("binary download");
    };
    let Ok(checksum) = fetch_bytes(&checksum_url, CHECKSUM_CAP) else {
        return Outcome::Failed("checksum asset missing");
    };
    let Some(expected) = parse_checksum(&checksum) else {
        return Outcome::Failed("checksum format");
    };
    if expected != sha256_hex(&bytes) {
        return Outcome::Failed("checksum mismatch");
    }
    match install(home, &newest, &bytes) {
        Ok(()) => {
            let _ = write_pending(home, &newest);
            Outcome::Installed(newest)
        }
        Err(()) => Outcome::Failed("install"),
    }
}

/// The installed build the bin link of `home` names, when it sits in the versions layout:
/// its version, its channel and the link file. Reads only.
pub fn installed_build(home: &Path) -> Option<(String, Channel, PathBuf)> {
    let state = moai_cli::home_root::path(home);
    let link = state.join("path").join(launcher_name());
    let meta = std::fs::symlink_metadata(&link).ok()?;
    if !meta.file_type().is_symlink() {
        return None;
    }
    let target = std::fs::read_link(&link).ok()?;
    let version = version_of_link_target(&target)?;
    Some((version.clone(), channel_of(&version), link))
}

/// The version a bin link target of the shape `../versions/<v>/bin/<launcher>` names.
fn version_of_link_target(target: &Path) -> Option<String> {
    use Component::{Normal, ParentDir};
    let mut parts = target.components();
    if !matches!(parts.next(), Some(ParentDir)) {
        return None;
    }
    if !matches!(parts.next(), Some(Normal(name)) if name == "versions") {
        return None;
    }
    let version = match parts.next() {
        Some(Normal(v)) => v.to_str()?.to_string(),
        _ => return None,
    };
    let plain =
        !version.is_empty() && version.len() <= 64 && !version.chars().any(char::is_control);
    if !plain {
        return None;
    }
    if !matches!(parts.next(), Some(Normal(name)) if name == "bin") {
        return None;
    }
    if !matches!(parts.next(), Some(Normal(name)) if name.to_str() == Some(launcher_name().as_str()))
    {
        return None;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(version)
}

/// The channel a version follows (D-5): a pre-release suffix that is not `dev` is rc
/// (`-dev` and `-dev.<build>` are development marks, whose builds are never checked).
pub fn channel_of(version: &str) -> Channel {
    // A development build of the `-dev.{build}` form carries its number in the pre-release
    // part, so it is read by its shape before the suffix is looked at.
    if moai_cli::headver::is_dev(version) {
        return Channel::Release;
    }
    let core = version.split('+').next().unwrap_or(version);
    match core.split_once('-') {
        Some((_, pre)) if pre != "dev" => Channel::Rc,
        _ => Channel::Release,
    }
}

/// The launcher name inside a version folder's `bin/` (bin_names).
fn launcher_name() -> String {
    format!("moai{}", std::env::consts::EXE_SUFFIX)
}

/// The binary asset name the release flow attaches (D-2), from `std::env::consts`.
fn binary_asset_name() -> String {
    format!(
        "moai-{}-{}{}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::consts::EXE_SUFFIX
    )
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The local build counter in the check's environment: any non-empty value marks the
/// context as a development one (REQ-5).
fn local_build_env() -> bool {
    std::env::var(moai_cli::local_build::ENV)
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

/// What `MOAI_AUTO_UPDATE` says (D-4): `off`, `on`, or unset/ignored.
enum Switch {
    Off,
    On,
    Unset,
}

fn env_switch() -> Switch {
    let Some(value) = std::env::var(OFF_ENV).ok().filter(|v| !v.is_empty()) else {
        return Switch::Unset;
    };
    match value.to_ascii_lowercase().as_str() {
        "0" | "false" | "off" | "no" => Switch::Off,
        "1" | "true" | "on" | "yes" => Switch::On,
        _ => Switch::Unset,
    }
}

/// The profile setting of `home` (`<state>/config/auto-update.yaml`): `auto_update: false`
/// is off; an absent key or file leaves it on; a key that is not a boolean counts as off,
/// never as on.
fn off_by_setting(home: &Path) -> bool {
    let file = moai_cli::home_root::path(home)
        .join("config")
        .join("auto-update.yaml");
    let Ok(meta) = std::fs::symlink_metadata(&file) else {
        return false;
    };
    if !meta.is_file() || meta.len() > 4096 {
        return true;
    }
    let Ok(bytes) = std::fs::read(&file) else {
        return true;
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return true;
    };
    match value.get("auto_update") {
        None => false,
        Some(serde_json::Value::Bool(false)) => true,
        Some(serde_json::Value::Bool(true)) => false,
        Some(_) => true,
    }
}

/// The newest release of `channel` in the metadata: `(version, binary asset URL, checksum
/// asset URL)`. Entries without a `moai-adk-v` tag, without this platform's binary asset,
/// or on the other side of the pre-release line are skipped; ties and unparseable versions
/// are ordered by `headver::compare` and never guess.
fn newest_of_channel(
    metadata: &serde_json::Value,
    channel: Channel,
) -> Option<(String, String, Option<String>)> {
    let releases = metadata.as_array()?;
    let want_prerelease = channel == Channel::Rc;
    let checksum_name = format!("{}.sha256", binary_asset_name());
    let mut best: Option<(String, String, Option<String>)> = None;
    for release in releases {
        let tag = release
            .get("tag_name")
            .and_then(|t| t.as_str())
            .unwrap_or("");
        let Some(version) = tag.strip_prefix("moai-adk-v") else {
            continue;
        };
        // The version names an install folder and a link target: only the HeadVer shape goes
        // on, the first candidate included (SPEC-20261207-auto-update-version-guard REQ-1..3).
        if !version_allowed(version) {
            continue;
        }
        let prerelease = release
            .get("prerelease")
            .and_then(|p| p.as_bool())
            .unwrap_or(false);
        if prerelease != want_prerelease {
            continue;
        }
        let assets = release.get("assets").and_then(|a| a.as_array());
        let Some(assets) = assets else {
            continue;
        };
        let mut binary_url = None;
        let mut checksum_url = None;
        for asset in assets {
            let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if name == binary_asset_name() && !url.is_empty() {
                binary_url = Some(url.to_string());
            }
            if name == checksum_name && !url.is_empty() {
                checksum_url = Some(url.to_string());
            }
        }
        // A plain `http` URL on a host that is not a loopback name skips the release before any
        // request (REQ-4, REQ-5); a checksum URL that is refused leaves the release without a
        // checksum, which the install already refuses.
        if !binary_url.as_deref().is_some_and(url_allowed) {
            continue;
        }
        if !checksum_url.as_deref().is_none_or(url_allowed) {
            continue;
        }
        let Some(binary_url) = binary_url else {
            continue;
        };
        let newer = match &best {
            None => true,
            Some((best_version, _, _)) => moai_cli::headver::is_newer(version, best_version),
        };
        if newer {
            best = Some((version.to_string(), binary_url, checksum_url));
        }
    }
    best
}

/// Whether a release tag's version may name an install folder and a link target
/// (SPEC-20261207-auto-update-version-guard REQ-1): `<head>.<yearweek>.<build>` with an
/// optional `-dev`, `-dev.<build>` or the earlier `-dev+<build>`. A development build number is
/// 1-9 digits (after `-dev.` without a leading zero, SPEC-20261212-dev-build-version REQ-16), on
/// a third number that is `0` or has no leading zero: that number is the next release number of
/// the week (SPEC-20261208-headver-build-week REQ-12). Digits only: head 1-4 digits, yearweek
/// 4 digits whose week is 1-53, third number 1-9 digits. Anything else — a path character, a
/// space, another suffix, a `+` part on anything but `-dev`, the earlier `YYYY.M.P[-rc.N]`
/// scheme — is refused, so a tag never reaches a path or a link target.
fn version_allowed(version: &str) -> bool {
    let digits = |s: &str, min: usize, max: usize| {
        (min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    // The third number of a development build is `0` or has no leading zero.
    let plain_third = |core: &str| {
        core.rsplit('.')
            .next()
            .is_some_and(|third| third == "0" || !third.starts_with('0'))
    };
    let core = match (version.split_once("-dev."), version.split_once('+')) {
        (Some((numbers, build)), _) => {
            let canonical = build == "0" || !build.starts_with('0');
            if !(digits(build, 1, 9) && canonical && plain_third(numbers)) {
                return false;
            }
            numbers
        }
        (None, Some((numbers, plus))) => match numbers.strip_suffix("-dev") {
            Some(core) if digits(plus, 1, 9) && plain_third(core) => core,
            _ => return false,
        },
        (None, None) => version.strip_suffix("-dev").unwrap_or(version),
    };
    let mut parts = core.split('.');
    let (Some(head), Some(yearweek), Some(build), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    digits(head, 1, 4)
        && digits(yearweek, 4, 4)
        && digits(build, 1, 9)
        && matches!(yearweek[2..].parse::<u32>(), Ok(1..=53))
}

/// Whether a metadata, binary or checksum URL may be fetched (REQ-4 to REQ-6): `https`, or
/// `http` whose host is a loopback name (the seam the tests use). The authority is cut where
/// [`parse_url`] cuts it, at the first `/`, and a character that could make the two readings
/// differ (`@`, `#`, `?`, `\`, white space) refuses the URL.
fn url_allowed(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority
        .chars()
        .any(|c| matches!(c, '@' | '#' | '?' | '\\') || c.is_whitespace())
    {
        return false;
    }
    // `host` and the rest (`:<port>` or nothing): a bracketed host ends at `]`, any other at
    // the first `:`.
    let (host, port) = if authority.starts_with('[') {
        match authority.find(']') {
            Some(i) => authority.split_at(i + 1),
            None => return false,
        }
    } else {
        match authority.find(':') {
            Some(i) => authority.split_at(i),
            None => (authority, ""),
        }
    };
    let port_ok = port.is_empty()
        || port
            .strip_prefix(':')
            .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    port_ok && (host == "[::1]" || host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    moai_cli::digest(bytes)
        .strip_prefix("sha256:")
        .unwrap_or_default()
        .to_string()
}

/// The first hex digest of a `sha256sum`-shaped checksum file, lower-cased.
fn parse_checksum(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    let line = text.lines().next()?;
    let hex = line.split_whitespace().next()?;
    let shaped = hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    shaped.then(|| hex.to_ascii_lowercase())
}

// ---- the writes: window marker, pending marker, expand, link swap ----

/// Writes `bytes` to a new file beside the final `file`, then one rename over it, and
/// syncs the folder: a marker never appears half-written.
fn write_marker(file: &Path, bytes: &[u8]) -> Result<(), ()> {
    let dir = file.parent().ok_or(())?;
    std::fs::create_dir_all(dir).map_err(|_| ())?;
    let temp = dir.join(format!(".moai.marker-{}", std::process::id()));
    if std::fs::symlink_metadata(&temp).is_ok() {
        return Err(());
    }
    write_new(&temp, bytes)?;
    if std::fs::rename(&temp, file).is_err() {
        let _ = std::fs::remove_file(&temp);
        return Err(());
    }
    sync_dir(dir);
    Ok(())
}

fn write_last_check(home: &Path) -> Result<(), ()> {
    write_marker(
        &moai_cli::update::last_check_file(home),
        format!("{}\n", now_secs()).as_bytes(),
    )
}

fn write_pending(home: &Path, version: &str) -> Result<(), ()> {
    let body = serde_json::json!({
        "schema_version": moai_cli::update::AUTO_UPDATE_PENDING_SCHEMA,
        "version": version,
    });
    write_marker(
        &moai_cli::update::installed_pending_file(home),
        body.to_string().as_bytes(),
    )
}

/// Writes `bytes` to a file that must not exist yet, flushed to disk (the umask decides
/// the mode; the executable write sets its own below).
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), ()> {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| ())?;
    file.write_all(bytes).map_err(|_| ())?;
    file.sync_all().map_err(|_| ())
}

fn sync_dir(dir: &Path) {
    if let Ok(handle) = std::fs::File::open(dir) {
        let _ = handle.sync_all();
    }
}

/// Every existing component from the state folder down through `parts` refuses a symlink:
/// a link anywhere on the way would hand the write to bytes outside the state folder.
fn refuse_symlinked_components(state: &Path, parts: &[&str]) -> Result<(), ()> {
    let mut cursor = state.to_path_buf();
    if let Ok(meta) = std::fs::symlink_metadata(&cursor) {
        if meta.file_type().is_symlink() {
            return Err(());
        }
    }
    for part in parts {
        cursor.push(part);
        if let Ok(meta) = std::fs::symlink_metadata(&cursor) {
            if meta.file_type().is_symlink() {
                return Err(());
            }
        }
    }
    Ok(())
}

/// The link, made under a name that must not exist yet.
#[cfg(unix)]
fn make_link(target: &str, temp: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, temp)
}

#[cfg(not(unix))]
/// The backstop: this generation's installed layout is a symbolic link on Unix; elsewhere
/// the auto-update installs nothing (quietly, like every other failure).
fn make_link(_target: &str, _temp: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("no symbolic links here"))
}

/// Expands the verified bytes into the version folder and swaps the bin link, in that
/// order, each step atomic and read back. Every condition is checked before the first
/// write; a failed step leaves the installed build exactly as it was (REQ-2, REQ-3).
fn install(home: &Path, version: &str, bytes: &[u8]) -> Result<(), ()> {
    let state = moai_cli::home_root::path(home);
    let bin_dir = state.join("versions").join(version).join("bin");
    let exe = bin_dir.join(launcher_name());
    let path_dir = state.join("path");
    let link = path_dir.join(launcher_name());
    let target = format!("../versions/{version}/bin/{}", launcher_name());
    // Every check, before any write.
    if let Ok(meta) = std::fs::symlink_metadata(&state) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(());
        }
    }
    for parts in [
        vec!["versions"],
        vec!["versions", version],
        vec!["versions", version, "bin"],
        vec!["path"],
    ] {
        refuse_symlinked_components(&state, &parts)?;
    }
    if let Ok(meta) = std::fs::symlink_metadata(&bin_dir) {
        if !meta.is_dir() {
            return Err(());
        }
    }
    // A link or a special file at the launcher name is refused, never replaced or followed.
    if let Ok(meta) = std::fs::symlink_metadata(&exe) {
        if !meta.is_file() {
            return Err(());
        }
    }
    if !std::fs::symlink_metadata(&path_dir).is_ok_and(|m| m.is_dir()) {
        return Err(());
    }
    if !std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(());
    }
    let temp = bin_dir.join(format!(".moai.expand-{}", std::process::id()));
    let temp_link = path_dir.join(format!(".moai.link-{}", std::process::id()));
    if std::fs::symlink_metadata(&temp).is_ok() || std::fs::symlink_metadata(&temp_link).is_ok() {
        return Err(());
    }
    // The first write: the verified bytes beside their final name. Whether this run creates the
    // version folder is read before it does, so a failure removes only what this run made.
    let version_dir = state.join("versions").join(version);
    let created_version_folder = std::fs::symlink_metadata(&version_dir).is_err();
    std::fs::create_dir_all(&bin_dir).map_err(|_| ())?;
    write_new(&temp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755));
    }
    if std::fs::read(&temp).map_err(|_| ())?.as_slice() != bytes {
        let _ = std::fs::remove_file(&temp);
        return Err(());
    }
    if std::fs::rename(&temp, &exe).is_err() {
        let _ = std::fs::remove_file(&temp);
        return Err(());
    }
    // The whole version before the link (SPEC-20261207-upgrade-path-v3 REQ-6): the written
    // binary lays out the package it carries and reads it back; only an exit 0 lets the link
    // switch. A failed or timed out check leaves the link as it was and removes the version
    // folder this run created (REQ-7), nothing else.
    if !package_check(&exe) {
        if created_version_folder {
            let _ = std::fs::remove_dir_all(&version_dir);
        }
        return Err(());
    }
    // The target the link names now, read before the swap so a failed read-back can put it back.
    let previous = std::fs::read_link(&link).map_err(|_| ())?;
    // The link swap: made beside, renamed over, so the name never goes missing and no
    // running binary is written in place.
    if make_link(&target, &temp_link).is_err() {
        let _ = std::fs::remove_file(&temp_link);
        return Err(());
    }
    // Still the link this swap is about, right before the replace.
    if !std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()) {
        let _ = std::fs::remove_file(&temp_link);
        return Err(());
    }
    if std::fs::rename(&temp_link, &link).is_err() {
        let _ = std::fs::remove_file(&temp_link);
        return Err(());
    }
    sync_dir(&bin_dir);
    sync_dir(&path_dir);
    // Read back: the link names the new version; any other answer puts the previous target
    // back (REQ-8).
    match std::fs::read_link(&link) {
        Ok(read) if read.to_str().is_some_and(|read| read == target) => Ok(()),
        _ => {
            restore_link(&link, &temp_link, &previous);
            Err(())
        }
    }
}

/// How long the written binary may take to lay out and read back its package.
const PACKAGE_CHECK_LIMIT: Duration = Duration::from_secs(60);

/// Runs the binary at `exe` once as `package-ensure`, quiet, with the automatic check off so it
/// schedules nothing, and answers whether it exited 0 within [`PACKAGE_CHECK_LIMIT`]. A binary
/// that cannot start, exits otherwise or runs over the limit (killed) is a failed check.
fn package_check(exe: &Path) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(exe)
        .arg("package-ensure")
        .env(OFF_ENV, "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let deadline = std::time::Instant::now() + PACKAGE_CHECK_LIMIT;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Puts `previous` back as the target of `link`: made beside at `temp_link`, renamed over, so
/// the name never goes missing. Quiet on failure; the caller already answers `Err`.
fn restore_link(link: &Path, temp_link: &Path, previous: &Path) {
    let Some(previous) = previous.to_str() else {
        return;
    };
    let _ = std::fs::remove_file(temp_link);
    if make_link(previous, temp_link).is_err() {
        let _ = std::fs::remove_file(temp_link);
        return;
    }
    if std::fs::rename(temp_link, link).is_err() {
        let _ = std::fs::remove_file(temp_link);
    }
}

// ---- scheduling ----

/// Schedules the check from a user-facing run (REQ-1): a development build of the running
/// binary never schedules (REQ-5), and only a check the once-a-day window is due for
/// starts a child. Never waits on the caller.
pub fn maybe_schedule(home: &Path) {
    if running_build_is_dev() || !should_check(home) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = spawn_detached(&exe);
}

/// Spawns the detached check child (REQ-1): the same binary, the hidden subcommand, stdio
/// null, its own process group. Answers whether a child was started.
pub fn spawn_detached(exe: &Path) -> bool {
    use std::process::{Command, Stdio};
    let mut command = Command::new(exe);
    command
        .arg("auto-update-check")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        let _ = command.process_group(0);
    }
    command.spawn().is_ok()
}

// ---- the plain-HTTP fetch the seam speaks ----

/// A parsed `http://` URL of the shape the release source names. `https://` is not
/// supported by this client (the module comment says why) and answers `None`.
struct Url {
    host: String,
    port: u16,
    path: String,
}

fn parse_url(url: &str) -> Option<Url> {
    let rest = url.strip_prefix("http://")?;
    // A URL without a path names the root (a bare `http://host:port` seam).
    let (hostport, path) = match rest.split_once('/') {
        Some(split) => split,
        None => (rest, ""),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok()?),
        None => (hostport, 80),
    };
    if host.is_empty() || host.contains('/') || host.contains('@') {
        return None;
    }
    Some(Url {
        host: host.to_string(),
        port,
        path: format!("/{path}"),
    })
}

/// GETs `url` and answers the body, bounded by `cap`; anything but a 200 answer with a
/// body that fits is a failure.
fn fetch_bytes(url: &str, cap: usize) -> Result<Vec<u8>, ()> {
    use std::io::{Read as _, Write as _};
    // The one choke point of every request, the base URL included (REQ-6).
    if !url_allowed(url) {
        return Err(());
    }
    let url = parse_url(url).ok_or(())?;
    let addr = (url.host.as_str(), url.port)
        .to_socket_addrs()
        .map_err(|_| ())?
        .next()
        .ok_or(())?;
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT).map_err(|_| ())?;
    stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|_| ())?;
    stream
        .set_write_timeout(Some(CONNECT_TIMEOUT))
        .map_err(|_| ())?;
    write!(
        stream,
        "GET {} HTTP/1.1\r\nhost: {}\r\nuser-agent: moai\r\naccept: */*\r\nconnection: close\r\n\r\n",
        url.path, url.host
    )
    .map_err(|_| ())?;
    let mut head = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = stream.read(&mut chunk).map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        head.extend_from_slice(&chunk[..n]);
        if let Some(at) = find_head_end(&head) {
            let body = head[at + 4..].to_vec();
            head.truncate(at);
            return read_body(&stream, &head, body, cap);
        }
        if head.len() > HEAD_CAP {
            return Err(());
        }
    }
}

fn find_head_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

/// Frames the body by the head: chunked, content-length, or the connection close.
fn read_body(
    mut stream: &TcpStream,
    head: &[u8],
    body: Vec<u8>,
    cap: usize,
) -> Result<Vec<u8>, ()> {
    use std::io::Read as _;
    let head = std::str::from_utf8(head).map_err(|_| ())?;
    let lower = head.to_ascii_lowercase();
    if !lower.starts_with("http/1.1 200") && !lower.starts_with("http/1.0 200") {
        return Err(());
    }
    let header = |name: &str| {
        lower.lines().find_map(|line| {
            line.strip_prefix(name)
                .and_then(|rest| rest.strip_prefix(':'))
                .map(str::trim)
                .map(str::to_string)
        })
    };
    if header("transfer-encoding").as_deref() == Some("chunked") {
        let mut pending = body;
        return decode_chunked(stream, &mut pending, cap);
    }
    match header("content-length").and_then(|v| v.parse::<usize>().ok()) {
        Some(len) => {
            if len > cap {
                return Err(());
            }
            let mut body = body;
            while body.len() < len {
                let mut chunk = [0u8; 16384];
                let n = stream.read(&mut chunk).map_err(|_| ())?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..n]);
                if body.len() > len {
                    return Err(());
                }
            }
            (body.len() == len).then_some(body).ok_or(())
        }
        None => {
            // Connection close frames the rest.
            let mut body = body;
            let mut chunk = [0u8; 16384];
            loop {
                let n = stream.read(&mut chunk).map_err(|_| ())?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..n]);
                if body.len() > cap {
                    return Err(());
                }
            }
            Ok(body)
        }
    }
}

/// Decodes a chunked body: hex sizes, one CRLF after each chunk, zero size ends it.
fn decode_chunked(
    mut stream: &TcpStream,
    pending: &mut Vec<u8>,
    cap: usize,
) -> Result<Vec<u8>, ()> {
    use std::io::Read as _;
    let mut out = Vec::new();
    loop {
        let line = read_line(pending, stream)?;
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16).map_err(|_| ())?;
        if size == 0 {
            loop {
                if read_line(pending, stream)?.is_empty() {
                    break;
                }
            }
            return Ok(out);
        }
        if out.len() + size > cap {
            return Err(());
        }
        while pending.len() < size + 2 {
            let mut chunk = [0u8; 16384];
            let n = stream.read(chunk.as_mut()).map_err(|_| ())?;
            if n == 0 {
                return Err(());
            }
            pending.extend_from_slice(&chunk[..n]);
        }
        out.extend_from_slice(&pending[..size]);
        pending.drain(..size);
        if pending.starts_with(b"\r\n") {
            pending.drain(..2);
        } else {
            return Err(());
        }
    }
}

/// One CRLF-terminated line of the stream, from bytes already read and more as needed.
fn read_line(pending: &mut Vec<u8>, mut stream: &TcpStream) -> Result<String, ()> {
    use std::io::Read as _;
    loop {
        if let Some(at) = pending.iter().position(|&b| b == b'\n') {
            let mut line: Vec<u8> = pending.drain(..=at).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return String::from_utf8(line).map_err(|_| ());
        }
        let mut chunk = [0u8; 4096];
        let n = stream.read(chunk.as_mut()).map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        pending.extend_from_slice(&chunk[..n]);
        if pending.len() > HEAD_CAP {
            return Err(());
        }
    }
}

#[cfg(test)]
mod guard_tests {
    use super::{channel_of, url_allowed, version_allowed, Channel};

    /// SPEC-20261207-auto-update-version-guard REQ-1: a version names an install folder only
    /// as `<head>.<yearweek>.<build>` with an optional `-dev`.
    #[test]
    fn a_headver_version_is_allowed() {
        for v in [
            "4.2650.0",
            "4.2650.12-dev",
            // SPEC-20261208-headver-build-week REQ-12: the development form with its build.
            "4.2650.0-dev+123",
            "4.2650.0-dev+0",
            "4.2650.0-dev+123456789",
            // SPEC-20261212-dev-build-version REQ-12: a development build of the next release.
            "4.2650.1-dev+1",
            "4.2651.0-dev+1",
            "4.2650.5-dev+3",
            "4.2650.12-dev+0",
            // SPEC-20261212-dev-build-version revision 2, REQ-12: the `.{build}` form.
            "4.2653.0-dev.1",
            "4.2653.0-dev.0",
            "4.2650.5-dev.123456789",
            "0.2601.1",
            "9999.2653.999999999",
        ] {
            assert!(version_allowed(v), "{v:?} is a HeadVer version");
        }
    }

    /// SPEC-20261212-dev-build-version revision 2, REQ-12: a development build of the `.{build}`
    /// form is not read as a release candidate.
    #[test]
    fn a_dot_development_build_is_not_on_the_rc_channel() {
        for v in [
            "4.2653.0-dev.1",
            "4.2653.0-dev+1",
            "4.2650.12-dev",
            "4.2701.0",
        ] {
            assert_eq!(channel_of(v), Channel::Release, "{v}");
        }
        for v in ["2026.11.0-rc.1", "4.2653.0-rc.1", "4.2653.0-devx.1"] {
            assert_eq!(channel_of(v), Channel::Rc, "{v}");
        }
    }

    /// REQ-2: every other shape is refused: path characters, spaces, other suffixes, the
    /// earlier `YYYY.M.P[-rc.N]` scheme, a wrong week, missing or extra parts.
    #[test]
    fn every_other_version_shape_is_refused() {
        for v in [
            "",
            "4.2650",
            "4.2650.0.1",
            "4.265.0",
            "4.26500.0",
            "4.2600.0",
            "4.2654.0",
            "4.2650.0-rc.1",
            "4.2650.0-DEV",
            "4.2650.0-dev-x",
            // A `+` part is the build number of the development form and nothing else.
            "4.2650.0+123",
            "4.2650.0-dev+",
            "4.2650.0-dev+x",
            // The development form's third number is `0` or has no leading zero.
            "4.2650.00-dev+1",
            "4.2650.01-dev+1",
            "4.2650.0-dev+1+2",
            "4.2650.0-dev+1234567890",
            "4.2650.0-dev+1/..",
            "4.2650.0-dev+ 1",
            "4.2650.0-dev+-1",
            // REQ-16: after `-dev.` only 1 to 9 digits without a leading zero name a build.
            "4.2653.0-dev.",
            "4.2653.0-dev.01",
            "4.2653.0-dev.x",
            "4.2653.0-dev.1.2",
            "4.2653.0-dev.1234567890",
            "4.2653.0-dev.1+2",
            "4.2653.00-dev.1",
            "4.2653.0-dev.1/..",
            "4.2653.0-devx.1",
            "4.2650.0-rc.1+1",
            "4.2650.0-DEV+1",
            "4.2650.0/..",
            "../4.2650.0",
            "4.2650.1/../../x",
            "4.2650.0 ",
            " 4.2650.0",
            "4.2650.-1",
            "4.2650.",
            "a.2650.0",
            "4.2650.1234567890",
            "12345.2650.0",
            "2026.11.0-rc.1",
            "..",
        ] {
            assert!(!version_allowed(v), "{v:?} must be refused");
        }
    }

    /// REQ-4: `https` and a loopback `http` are fetched.
    #[test]
    fn an_https_or_loopback_http_url_is_allowed() {
        for u in [
            "https://api.github.com/repos/o/r/releases",
            "https://example.com/x",
            "http://127.0.0.1:8080/releases",
            "http://127.0.0.1/x",
            "http://localhost/x",
            "http://LOCALHOST:9/x",
            "http://[::1]:9/x",
        ] {
            assert!(url_allowed(u), "{u:?} is allowed");
        }
    }

    /// REQ-5 and REQ-6: any other scheme or host is refused, a userinfo that fakes a loopback
    /// host included.
    #[test]
    fn every_other_url_is_refused() {
        for u in [
            "",
            "http://example.com/x",
            "http://127.0.0.1.evil.example/x",
            "http://127.0.0.1@evil.example/x",
            "http://evil.example#@127.0.0.1/x",
            "http://127.0.0.1#.evil.example/x",
            "http://127.0.0.1?.evil.example/x",
            "http://127.0.0.1:80:90/x",
            "http://127.0.0.1:port/x",
            "http://127.0.0.1 .evil.example/x",
            "http://[::1]x/x",
            "http://0.0.0.0:80/x",
            "http://localhost.evil.example/x",
            "ftp://127.0.0.1/x",
            "file:///etc/passwd",
            "//127.0.0.1/x",
            "127.0.0.1/x",
        ] {
            assert!(!url_allowed(u), "{u:?} must be refused");
        }
    }
}

#[cfg(test)]
mod tests {
    // The only test is unix-only (it makes a symbolic link), so the import is too: a Windows
    // build of the test target has nothing that uses it.
    #[cfg(unix)]
    use super::*;

    /// AC-8 (REQ-8): when the link read back after the swap names another target, the previous
    /// target is put back and no temporary link is left.
    #[cfg(unix)]
    #[test]
    fn link_readback_mismatch_restores_the_previous_target() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("moai");
        let temp_link = dir.path().join(".moai.link-1");
        std::os::unix::fs::symlink("../versions/new/bin/moai", &link).unwrap();
        restore_link(&link, &temp_link, Path::new("../versions/old/bin/moai"));
        assert_eq!(
            std::fs::read_link(&link).unwrap(),
            Path::new("../versions/old/bin/moai")
        );
        assert!(
            std::fs::symlink_metadata(&temp_link).is_err(),
            "no temporary link is left"
        );
    }
}
