//! `build-number` (SPEC-20261125-install-build-number): hands out the next install build number
//! and records it, so a person never picks a `MOAI_LOCAL_BUILD` by hand.
//!
//! The record is `<home>/.moai/projects/<project id>/build-number.log`, one line per number
//! handed out: `<number>\t<UTC stamp>\t<session id or ->\t<version>`, the version being the
//! `{head}.{yearweek}.{serial}` the number belongs to. A line of the earlier form without the
//! version still reads and counts for no version. The record is only ever appended to, under an
//! exclusive file lock, and a number is printed only after its line is on disk, so two runs never
//! see the same number and a number is never given twice within a version (the build counter only
//! goes up inside one version, also when the build that asked for the number failed).
//!
//! SPEC-20261212-dev-build-version: a development build carries the next release number of its
//! week, so a version is `{head}.{yearweek}.{serial}` with `serial` one above the highest
//! `moai-adk-v{head}.{yearweek}.*` tag of the remote `origin` (0 when there is none), and the
//! build number counts from 1 for each version. The next number of a version is one above the
//! larger of two things: the last number recorded for that version and the highest build number
//! of an installed version folder of that version (`<home>/.moai/versions/<head>.<yearweek>.
//! <serial>-dev.<build>`, the earlier `-dev+<build>`, or `<head>.<yearweek>.<build>-dev`, read as
//! serial 0). A record whose numbers do not strictly increase within a version, or that does not
//! end in a line break, is refused and left as it is.
//! When the remote tags cannot be read, nothing is recorded
//! and no number is given. The folder of the record is created by project registration and
//! never by this module; a link in its path is refused.

use crate::headver;
use serde_json::{json, Value};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Result<T> = std::result::Result<T, String>;

/// The record's file name inside the project's state folder.
pub const LOG_FILE: &str = "build-number.log";
/// The lock file beside it; the lock lives as long as the process holds the open file.
const LOCK_FILE: &str = "build-number.lock";
/// How long a run waits for another run's lock before it refuses.
const LOCK_WAIT: Duration = Duration::from_secs(10);

/// One line of the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub build: u32,
    pub at: String,
    pub session: String,
    /// The `{head}.{yearweek}.{serial}` the number belongs to; `None` for a line of the earlier
    /// form, which counts for no version.
    pub version: Option<Version>,
}

/// The version a development build number belongs to (SPEC-20261212-dev-build-version):
/// `{head}.{yearweek}.{serial}`, the third number being the next release number of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub head: u32,
    pub yearweek: u32,
    pub serial: u32,
}

impl Version {
    /// The text `{head}.{yearweek}.{serial}` (four digits for the yearweek).
    pub fn text(self) -> String {
        headver::version(self.head, self.yearweek, self.serial)
    }

    /// The version in `text`: three numbers joined by dots in plain decimal digits (0 or without
    /// a leading zero), the middle one four digits, each fitting `u32`.
    pub fn parse(text: &str) -> Option<Version> {
        let plain = |s: &str| {
            !s.is_empty()
                && s.bytes().all(|b| b.is_ascii_digit())
                && (s == "0" || !s.starts_with('0'))
        };
        let mut parts = text.split('.');
        let (Some(head), Some(yearweek), Some(serial), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return None;
        };
        if !(plain(head) && plain(serial)) || yearweek.len() != 4 {
            return None;
        }
        if !yearweek.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some(Version {
            head: head.parse().ok()?,
            yearweek: yearweek.parse().ok()?,
            serial: serial.parse().ok()?,
        })
    }
}

/// The whole record text as entries. Every line must be `<number>\t<UTC stamp>\t<session>` with
/// a fourth field `<version>` for a line written since SPEC-20261212-dev-build-version, the
/// numbers strictly increasing from 1 within one version (the lines of the earlier form are one
/// group of their own), and the text must end with a line break (a torn last line is refused). An
/// empty text is an empty record.
pub fn parse_log(text: &str) -> std::result::Result<Vec<Entry>, String> {
    if !text.is_empty() && !text.ends_with('\n') {
        return Err("its last line is cut off (no line break at the end)".to_string());
    }
    let mut entries: Vec<Entry> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let mut parts = line.split('\t');
        let (Some(number), Some(at), Some(session), version, None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(format!(
                "line {n} is not `<number> <UTC time> <session>` with an optional `<version>`"
            ));
        };
        let version = match version {
            None => None,
            Some(text) => Some(
                Version::parse(text)
                    .ok_or_else(|| format!("line {n} has no version like 4.2650.1"))?,
            ),
        };
        let build = crate::local_build::number_of("build number", Some(number))
            .ok()
            .flatten()
            .ok_or_else(|| format!("line {n} has no build number from 1 in plain digits"))?;
        if !crate::state_root::utc_stamp(at) {
            return Err(format!("line {n} has no UTC time like 20261125T093000Z"));
        }
        if session.is_empty() || session.chars().any(char::is_whitespace) {
            return Err(format!("line {n} has no session id (or `-`)"));
        }
        // The numbers go up inside one version: the last line of the same version (or of the
        // earlier form, for a line with no version) is the one to pass.
        if last_of(&entries, version).is_some_and(|last| build <= last) {
            return Err(format!(
                "line {n} does not go above the number before it for its version"
            ));
        }
        entries.push(Entry {
            build,
            at: at.to_string(),
            session: session.to_string(),
            version,
        });
    }
    Ok(entries)
}

/// The highest number the record holds for `version` (`None` for the lines of the earlier
/// form); the numbers go up inside a version, so it is the last such line's.
pub fn last_of(entries: &[Entry], version: Option<Version>) -> Option<u32> {
    entries
        .iter()
        .rev()
        .find(|entry| entry.version == version)
        .map(|entry| entry.build)
}

/// The highest build number among the folder names of this `version` (SPEC-20261212-dev-build-
/// version): the development form `<head>.<yearweek>.<serial>-dev.<build>`, the earlier
/// `-dev+<build>`, and the earliest form `<head>.<yearweek>.<build>-dev`, whose own third number
/// is read as 0 like the comparison does (SPEC-20261208-headver-build-week REQ-9); 0 when
/// none. A release folder, a name of another
/// version and anything else in the list is ignored.
pub fn installed_floor<'a>(version: Version, names: impl IntoIterator<Item = &'a str>) -> u32 {
    names
        .into_iter()
        .filter_map(|name| {
            let plain = |s: &str| {
                !s.is_empty()
                    && s.bytes().all(|b| b.is_ascii_digit())
                    && (s == "0" || !s.starts_with('0'))
            };
            // The folder of a development build is `<numbers>-dev.<build>`, `<numbers>-dev+<build>`
            // or `<numbers>-dev`; every other shape is no development build of this counter.
            let (numbers, build) = match name.split_once("-dev") {
                Some((numbers, "")) => (numbers, None),
                Some((numbers, mark)) => {
                    let build = mark.strip_prefix(['.', '+']).filter(|b| plain(b))?;
                    (numbers, Some(build))
                }
                None => return None,
            };
            let found = Version::parse(numbers)?;
            match build {
                // The build number follows `.` or `+`, the serial is the third number.
                Some(build) => (found == version).then(|| build.parse::<u32>().ok())?,
                // The earlier form: the third number is the build number and the serial is 0.
                None => {
                    let as_build = found.serial;
                    let read = Version { serial: 0, ..found };
                    (read == version).then_some(as_build)
                }
            }
        })
        .max()
        .unwrap_or(0)
}

/// The number after `last` and `floor`, or why there is none.
pub fn after(last: u32, floor: u32) -> Result<u32> {
    last.max(floor).checked_add(1).ok_or_else(|| {
        format!(
            "the build numbers are used up: {} is the largest a build can have",
            crate::local_build::MAX
        )
    })
}

/// The serial of the development builds of `head` and `yearweek` (SPEC-20261212-dev-build-
/// version REQ-3): one above the highest serial a tag `moai-adk-v{head}.{yearweek}.{serial}`
/// uses, 0 when no tag does. `tags` are tag names without `refs/tags/`. A tag of that head and
/// week with another shape than a serial from 0 without a leading zero is refused, not skipped,
/// the way the release plan treats it.
pub fn serial_from_tags<'a>(
    head: u32,
    yearweek: u32,
    tags: impl IntoIterator<Item = &'a str>,
) -> Result<u32> {
    let prefix = format!("moai-adk-v{head}.{yearweek:04}.");
    let mut highest: Option<u32> = None;
    for tag in tags {
        let Some(rest) = tag.strip_prefix(&prefix) else {
            continue;
        };
        let plain = !rest.is_empty()
            && rest.bytes().all(|b| b.is_ascii_digit())
            && (rest == "0" || !rest.starts_with('0'));
        let serial = if plain {
            rest.parse::<u32>().ok()
        } else {
            None
        };
        let Some(serial) = serial else {
            return Err(format!(
                "the tag {tag} does not spell moai-adk-v{{head}}.{{yearweek}}.{{serial}}: the \
                 serial is 0 or from 1 without a leading zero and fits {}",
                crate::local_build::MAX
            ));
        };
        highest = Some(highest.map_or(serial, |h| h.max(serial)));
    }
    match highest {
        None => Ok(0),
        Some(h) => h.checked_add(1).ok_or_else(|| {
            format!(
                "the serials of the tags moai-adk-v{head}.{yearweek:04}.* are used up: {h} is the \
                 largest a version can have"
            )
        }),
    }
}

/// The variable `build.rs` reads as the clock of a build (whole seconds since 1970-01-01 UTC).
const SOURCE_DATE_EPOCH: &str = "SOURCE_DATE_EPOCH";

/// How long the read of the remote tags may take: 30 seconds, or the whole seconds (1 to 120)
/// of `MOAI_BUILD_NUMBER_REMOTE_SECS`.
const REMOTE_WAIT_ENV: &str = "MOAI_BUILD_NUMBER_REMOTE_SECS";
const REMOTE_WAIT_DEFAULT: Duration = Duration::from_secs(30);

fn remote_wait() -> Result<Duration> {
    match std::env::var(REMOTE_WAIT_ENV) {
        Err(_) => Ok(REMOTE_WAIT_DEFAULT),
        Ok(raw) if raw.is_empty() => Ok(REMOTE_WAIT_DEFAULT),
        Ok(raw) => match raw.parse::<u64>() {
            Ok(secs) if (1..=120).contains(&secs) && !raw.starts_with('0') => {
                Ok(Duration::from_secs(secs))
            }
            _ => Err(format!(
                "{REMOTE_WAIT_ENV}={raw:?} refused: use whole seconds from 1 to 120"
            )),
        },
    }
}

/// The names of the tags `moai-adk-v{head}.{yearweek}.*` of the remote `origin` of `project`,
/// read with one `git ls-remote --tags origin` that is stopped after [`remote_wait`]. It only
/// reads. Why it could not be read is the error (no `origin`, no answer, a read that ran out of
/// time).
fn remote_tags(project: &Path, head: u32, yearweek: u32) -> Result<Vec<String>> {
    use std::io::Read as _;
    use std::process::{Command, Stdio};
    let wait = remote_wait()?;
    let pattern = format!("refs/tags/moai-adk-v{head}.{yearweek:04}.*");
    let mut command = Command::new(crate::program::resolve("git"));
    command
        .args(["ls-remote", "--tags", "origin"])
        .arg(&pattern)
        .current_dir(project)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // The caller's git environment never steers this read (#2337); a prompt for a password
    // would hang the read, so none is allowed.
    crate::identity::scrub_git_env(&mut command);
    command.env("GIT_TERMINAL_PROMPT", "0");
    let mut child = command
        .spawn()
        .map_err(|e| format!("the remote tags could not be read: git did not start ({e})"))?;
    let mut out = child.stdout.take().expect("piped stdout");
    let mut err = child.stderr.take().expect("piped stderr");
    // The names are read as bytes: text that is not UTF-8 must not read as "no tags".
    let out_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        out.read_to_end(&mut bytes).map(|_| bytes)
    });
    let err_reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = err.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + wait;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "the remote tags could not be read: origin gave no answer within {} seconds",
                    wait.as_secs()
                ));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("the remote tags could not be read: {e}"));
            }
        }
    };
    let bytes = out_reader.join();
    let why = err_reader.join().unwrap_or_default();
    if !status.success() {
        let first = why
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("git failed");
        return Err(format!(
            "the remote tags could not be read: `git ls-remote --tags origin` said: {}",
            first.trim()
        ));
    }
    let bytes = match bytes {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(e)) => return Err(format!("the remote tags could not be read: {e}")),
        Err(_) => return Err("the remote tags could not be read: the read stopped".to_string()),
    };
    let text = String::from_utf8(bytes).map_err(|_| {
        "the remote tags could not be read: `git ls-remote --tags origin` gave a name that is not UTF-8 text"
            .to_string()
    })?;
    let mut names: Vec<String> = text
        .lines()
        .filter_map(|line| line.split_once('\t').map(|(_, name)| name))
        .filter_map(|name| name.strip_prefix("refs/tags/"))
        .map(|name| name.strip_suffix("^{}").unwrap_or(name).to_string())
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// `YYYYMMDDTHHMMSSZ` for a time in seconds since 1970-01-01 UTC.
fn stamp(epoch_secs: i64) -> String {
    let days = epoch_secs.div_euclid(86_400);
    let secs = epoch_secs.rem_euclid(86_400);
    let (y, m, d) = headver::civil_from_days(days);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Where everything is for one project: its head, its state folder and the record's path.
struct Place {
    head: u32,
    dir: PathBuf,
    log: PathBuf,
    versions: PathBuf,
}

fn place(project: &Path, home: &Path) -> Result<Place> {
    let id = crate::ledger::command::project_id_of(project)?;
    crate::ledger::folders::refuse_links(home, &id).map_err(|e| e.to_string())?;
    let dir = crate::ledger::location::project_dir(home, &id).map_err(|e| e.to_string())?;
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => {}
        _ => {
            return Err(format!(
                "build-number refused: the project's state folder {} does not exist; register \
                 the project first (ledger-register-plan); nothing was written",
                dir.display()
            ))
        }
    }
    let head_text = fs::read_to_string(project.join(headver::HEAD_FILE)).map_err(|_| {
        format!(
            "build-number refused: {} is missing in {}; the project does not use HeadVer",
            headver::HEAD_FILE,
            project.display()
        )
    })?;
    let head = headver::parse_head(&head_text)?;
    Ok(Place {
        head,
        log: dir.join(LOG_FILE),
        dir,
        versions: crate::home_workdir::root(home).join("versions"),
    })
}

fn read_log(path: &Path) -> Result<Vec<Entry>> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{LOG_FILE} could not be read: {e}")),
    };
    parse_log(&text).map_err(|why| {
        format!("{LOG_FILE} is refused: {why}; nothing was recorded (the file is left as it is)")
    })
}

fn installed(place: &Place, version: Version) -> Result<u32> {
    let names = match fs::read_dir(&place.versions) {
        Ok(rd) => rd
            .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
            .collect::<std::io::Result<Vec<String>>>()
            .map_err(|e| format!("the installed version folders could not be listed: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            return Err(format!(
                "the installed version folders could not be listed: {e}"
            ))
        }
    };
    Ok(installed_floor(version, names.iter().map(String::as_str)))
}

/// The version a build made at `epoch_secs` gets, from the remote tags of the project: its head,
/// the ISO week of that time and the serial [`serial_from_tags`] reads (SPEC-20261212-dev-build-
/// version REQ-3, REQ-4). It reads the network, so it runs before any lock or write.
fn version_at(place: &Place, project: &Path, epoch_secs: i64) -> Result<Version> {
    let (y, m, d) = headver::civil_from_days(epoch_secs.div_euclid(86_400));
    let yearweek = headver::yearweek(y, m, d);
    let tags = remote_tags(project, place.head, yearweek)?;
    let serial = serial_from_tags(place.head, yearweek, tags.iter().map(String::as_str))?;
    Ok(Version {
        head: place.head,
        yearweek,
        serial,
    })
}

/// Takes the exclusive lock of the record, waiting at most [`LOCK_WAIT`]. The lock is released
/// when the returned file is dropped, also when the process ends in any way.
fn lock(dir: &Path) -> Result<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_FILE))
        .map_err(|e| format!("the build-number lock could not be opened: {e}"))?;
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "another build-number run held the lock for {} seconds; nothing was recorded",
                    LOCK_WAIT.as_secs()
                ))
            }
            Err(fs::TryLockError::Error(e)) => {
                return Err(format!("the build-number lock could not be taken: {e}"))
            }
        }
    }
}

/// `build-number next`: records the next install build number and returns it.
pub fn next(project: &Path, home: &Path, session: Option<&str>) -> Result<Value> {
    next_at(project, home, session, now_secs())
}

/// [`next`] at a given time (seconds since 1970-01-01 UTC), for tests.
pub fn next_at(
    project: &Path,
    home: &Path,
    session: Option<&str>,
    epoch_secs: i64,
) -> Result<Value> {
    crate::home_write::check(home)?;
    let place = place(project, home)?;
    // The remote tags are read first, outside the lock: a read that fails or runs out of time
    // records nothing and gives no number, never a number of the serial 0 (REQ-4).
    let version = version_at(&place, project, epoch_secs)?;
    let _lock = lock(&place.dir)?;
    // The record is read under the lock, so the number below is above every line another run
    // wrote before this one got the lock.
    let entries = read_log(&place.log)?;
    let last = last_of(&entries, Some(version)).unwrap_or(0);
    let floor = installed(&place, version)?;
    let build = after(last, floor)?;
    let session = session
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_whitespace))
        .unwrap_or("-");
    let line = format!(
        "{build}\t{}\t{session}\t{}\n",
        stamp(epoch_secs),
        version.text()
    );
    append(&place.log, &line)?;
    Ok(json!({
        "build": build,
        "serial": version.serial,
        // The variables the build needs: the build number, the third number of the version and
        // the clock the version was read at, so the build names the week the serial belongs to
        // even when it starts after midnight of the week's last day (`build.rs` reads
        // `SOURCE_DATE_EPOCH` as its clock).
        "env": format!(
            "{}={build} {}={} {SOURCE_DATE_EPOCH}={epoch_secs}",
            crate::local_build::ENV,
            crate::local_build::SERIAL_ENV,
            version.serial
        ),
        "version": headver::dev_version_at(version.head, version.yearweek, version.serial, build),
        "recorded": true,
        "previous": last,
        "installed_floor": floor,
    }))
}

/// Appends one line and forces it to disk before the caller prints the number.
fn append(path: &Path, line: &str) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|e| format!("{LOG_FILE} could not be opened: {e}; nothing was recorded"))?;
    file.write_all(line.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("{LOG_FILE} could not be written: {e}; the number was not given out"))
}

/// `build-number show`: the version a build made now would get (from the remote tags), the last
/// number recorded for it and the one the next run would give. Writes nothing, and takes no lock.
pub fn show(project: &Path, home: &Path) -> Result<Value> {
    show_at(project, home, now_secs())
}

/// [`show`] at a given time (seconds since 1970-01-01 UTC), for tests.
pub fn show_at(project: &Path, home: &Path, epoch_secs: i64) -> Result<Value> {
    let place = place(project, home)?;
    let version = version_at(&place, project, epoch_secs)?;
    let entries = read_log(&place.log)?;
    let last = entries
        .iter()
        .rev()
        .find(|entry| entry.version == Some(version));
    let floor = installed(&place, version)?;
    let next = after(last.map_or(0, |e| e.build), floor)?;
    Ok(json!({
        "last": last.map(|e| json!({"build": e.build, "at": e.at, "session": e.session})),
        "next": next,
        "serial": version.serial,
        "version": headver::dev_version_at(version.head, version.yearweek, version.serial, next),
        "installed_floor": floor,
        "recorded": entries.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_parses_into_entries_and_an_empty_one_is_empty() {
        assert_eq!(parse_log("").unwrap(), []);
        let text = "1\t20261125T000000Z\t-\n7\t20261125T000100Z\tabc-123\n";
        let entries = parse_log(text).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].build, 7);
        assert_eq!(entries[1].session, "abc-123");
    }

    #[test]
    fn a_broken_record_is_refused_with_its_line() {
        for bad in [
            "1\t20261125T000000Z\t-",
            "x\t20261125T000000Z\t-\n",
            "1\t20261125T000000Z\n",
            "1\t20261125T000000Z\t-\textra\n",
            "1\tnot-a-time\t-\n",
            "2\t20261125T000000Z\t-\n2\t20261125T000001Z\t-\n",
        ] {
            assert!(parse_log(bad).is_err(), "{bad:?}");
        }
        assert!(parse_log("1\t20261125T000000Z\t-\nx\n")
            .unwrap_err()
            .contains("line 2"));
    }

    fn version(head: u32, yearweek: u32, serial: u32) -> Version {
        Version {
            head,
            yearweek,
            serial,
        }
    }

    #[test]
    fn a_version_reads_three_plain_numbers_with_a_four_digit_week() {
        assert_eq!(Version::parse("4.2650.1"), Some(version(4, 2650, 1)));
        assert_eq!(Version::parse("4.2650.0"), Some(version(4, 2650, 0)));
        assert_eq!(version(4, 2650, 1).text(), "4.2650.1");
        for bad in [
            "",
            "4.2650",
            "4.2650.1.2",
            "04.2650.1",
            "4.265.1",
            "4.02650.1",
            "4.2650.01",
            "4.2650.x",
            "4.2650.-1",
            "4.2650.4294967296",
            "4.2650.1-dev",
            "v4.2650.1",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    /// SPEC-20261212-dev-build-version REQ-7, REQ-8: a line of four fields names its version, a
    /// line of three fields (the earlier form) still reads and counts for no version.
    #[test]
    fn a_record_line_may_name_its_version_and_the_earlier_form_still_reads() {
        let text = "1\t20261125T000000Z\t-\n2\t20261125T000100Z\t-\n\
                    1\t20261212T000000Z\tabc\t4.2650.1\n\
                    2\t20261212T000100Z\tabc\t4.2650.1\n\
                    1\t20261212T000200Z\tabc\t4.2650.2\n";
        let entries = parse_log(text).unwrap();
        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].version, None);
        assert_eq!(entries[2].version, Some(version(4, 2650, 1)));
        // The numbers go up inside a version: each group has its own last number.
        assert_eq!(last_of(&entries, None), Some(2));
        assert_eq!(last_of(&entries, Some(version(4, 2650, 1))), Some(2));
        assert_eq!(last_of(&entries, Some(version(4, 2650, 2))), Some(1));
        assert_eq!(last_of(&entries, Some(version(4, 2650, 3))), None);
    }

    /// REQ-9: inside one version the numbers must strictly increase; another version may restart
    /// at 1; a version that is not three numbers is a broken line.
    #[test]
    fn the_numbers_must_go_up_inside_a_version_only() {
        for bad in [
            "1\t20261212T000000Z\t-\t4.2650.1\n1\t20261212T000100Z\t-\t4.2650.1\n",
            "2\t20261212T000000Z\t-\t4.2650.1\n1\t20261212T000100Z\t-\t4.2650.1\n",
            "1\t20261212T000000Z\t-\t4.2650\n",
            "1\t20261212T000000Z\t-\t4.2650.1\textra\n",
            "1\t20261212T000000Z\t-\t\n",
        ] {
            assert!(parse_log(bad).is_err(), "{bad:?}");
        }
        assert!(parse_log(
            "1\t20261212T000000Z\t-\t4.2650.1\n2\t20261212T000100Z\t-\t4.2650.1\n\
             1\t20261212T000200Z\t-\t4.2650.2\n"
        )
        .is_ok());
        // A version of an earlier time can come back later, still above its own last number.
        assert!(parse_log(
            "1\t20261212T000000Z\t-\t4.2650.1\n1\t20261212T000100Z\t-\t4.2650.2\n\
             2\t20261212T000200Z\t-\t4.2650.1\n"
        )
        .is_ok());
    }

    /// REQ-5: the floor of a version is the highest build of an installed folder of that version,
    /// in either dev form; a release folder and the folders of other versions do not count.
    #[test]
    fn the_floor_is_the_highest_build_of_the_same_version() {
        let names = [
            "4.2650.1-dev+41",
            "4.2650.1-dev+7",
            "4.2650.1-dev+041",
            "4.2650.1-dev+x",
            "4.2650.1-dev+",
            "4.2650.1+90",
            "4.2650.1-dev+4294967296",
            "4.2650.1",
            "4.2650.2-dev+77",
            "5.2650.1-dev+88",
            "4.2651.1-dev+99",
            "latest",
        ];
        assert_eq!(installed_floor(version(4, 2650, 1), names), 41);
        assert_eq!(installed_floor(version(4, 2650, 2), names), 77);
        assert_eq!(installed_floor(version(5, 2650, 1), names), 88);
        assert_eq!(installed_floor(version(4, 2651, 1), names), 99);
        assert_eq!(installed_floor(version(4, 2650, 3), names), 0);
        assert_eq!(installed_floor(version(4, 2650, 1), []), 0);
    }

    /// SPEC-20261212-dev-build-version revision 2, REQ-5: the folders of all three development
    /// forms set the floor, and a malformed `.{build}` part counts for nothing.
    #[test]
    fn the_floor_reads_the_dot_form_beside_the_earlier_ones() {
        let names = [
            "4.2650.1-dev.41",
            "4.2650.1-dev+40",
            "4.2650.1-dev.041",
            "4.2650.1-dev.x",
            "4.2650.1-dev.",
            "4.2650.1-dev.4294967296",
            "4.2650.1-dev.1.2",
            "4.2650.1-devx.90",
            "4.2650.2-dev.77",
        ];
        assert_eq!(installed_floor(version(4, 2650, 1), names), 41);
        assert_eq!(installed_floor(version(4, 2650, 2), names), 77);
        assert_eq!(
            installed_floor(version(4, 2653, 0), ["4.2653.0-dev+1", "4.2653.0-dev.2"]),
            2
        );
        assert_eq!(
            installed_floor(version(4, 2653, 0), ["4.2653.0-dev.1", "4.2653.5-dev"]),
            5
        );
    }

    /// The earlier form `<head>.<yearweek>.<build>-dev` is a build of serial 0 of its week.
    #[test]
    fn the_floor_reads_the_earlier_dev_form_as_serial_zero() {
        let names = [
            "4.2648.36-dev",
            "4.2648.040-dev",
            "4.2648.40-rc",
            "4.648.90-dev",
        ];
        assert_eq!(installed_floor(version(4, 2648, 0), names), 36);
        assert_eq!(installed_floor(version(4, 2648, 1), names), 0);
        assert_eq!(
            installed_floor(version(4, 2648, 0), ["4.2648.36-dev", "4.2648.0-dev+40"]),
            40
        );
    }

    /// REQ-3: the serial is one above the highest tag serial of the head and week, 0 when none;
    /// only the tags of that head and week count.
    #[test]
    fn the_serial_is_one_above_the_highest_tag_of_the_head_and_week() {
        let serial = |tags: &[&str]| serial_from_tags(4, 2650, tags.iter().copied());
        assert_eq!(serial(&[]).unwrap(), 0);
        assert_eq!(serial(&["moai-adk-v4.2650.0"]).unwrap(), 1);
        assert_eq!(
            serial(&["moai-adk-v4.2650.0", "moai-adk-v4.2650.2"]).unwrap(),
            3
        );
        assert_eq!(
            serial(&["moai-adk-v4.2650.9", "moai-adk-v4.2650.10"]).unwrap(),
            11
        );
        assert_eq!(
            serial(&[
                "moai-adk-v4.2649.7",
                "moai-adk-v4.2651.3",
                "moai-adk-v5.2650.4",
                "moai-adk-v44.2650.4",
                "something-else",
            ])
            .unwrap(),
            0
        );
    }

    /// REQ-4: a tag of the head and week with another shape stops the read, and the last serial
    /// that fits is refused instead of wrapping.
    #[test]
    fn a_tag_of_another_shape_or_a_used_up_serial_is_refused() {
        for bad in [
            "moai-adk-v4.2650.",
            "moai-adk-v4.2650.01",
            "moai-adk-v4.2650.x",
            "moai-adk-v4.2650.1-rc1",
            "moai-adk-v4.2650.4294967296",
        ] {
            let err = serial_from_tags(4, 2650, ["moai-adk-v4.2650.0", bad]).unwrap_err();
            assert!(err.contains(bad), "{bad}: {err}");
        }
        let used_up = serial_from_tags(4, 2650, ["moai-adk-v4.2650.4294967295"]).unwrap_err();
        assert!(used_up.contains("used up"), "{used_up}");
        assert_eq!(
            serial_from_tags(4, 2650, ["moai-adk-v4.2650.4294967294"]).unwrap(),
            u32::MAX
        );
    }

    #[test]
    fn the_remote_wait_is_thirty_seconds_or_a_set_number_of_seconds() {
        assert_eq!(REMOTE_WAIT_DEFAULT, Duration::from_secs(30));
    }

    #[test]
    fn the_next_number_is_above_both_and_stops_at_the_largest() {
        assert_eq!(after(0, 0).unwrap(), 1);
        assert_eq!(after(5, 36).unwrap(), 37);
        assert_eq!(after(40, 36).unwrap(), 41);
        assert!(after(u32::MAX, 0).is_err());
        assert_eq!(after(u32::MAX - 1, 0).unwrap(), u32::MAX);
    }

    #[test]
    fn a_time_is_written_as_a_utc_stamp() {
        assert_eq!(stamp(0), "19700101T000000Z");
        assert_eq!(stamp(1_795_606_084), "20261125T112804Z");
        assert!(crate::state_root::utc_stamp(&stamp(now_secs())));
    }
}
