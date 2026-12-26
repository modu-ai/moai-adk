//! SPEC-20261127-launcher-session-names: names of launcher sessions that are unique on the whole
//! machine. A launcher that names a session (`-l`, `-a`, or a `--name` beside one of them) first
//! takes the exclusive lock of `<HOME>/.moai/session-names/<name>.live`, then the clone's own
//! `<name>.live` lock, and holds both while the host runs. The OS drops a lock when the launcher
//! or its host ends, however it ends, so no stale entry stays behind. The body of a lock file
//! (name, project, process id, time) is information for the refusal message only; the lock decides.
//!
//! The first claim of a name also writes a permanent ownership record `<name>.owner` beside the
//! lock, with the owning project and the recorded time and no path (D-7 of the SPEC). A record
//! naming another project is never overwritten: it gates the name for every other project on
//! this machine, whether its lock is live or not (SPEC-20261210-launcher-name-ownership REQ-4,
//! REQ-5). No release of an ownership record exists yet.
//!
//! A probe (`--dry-run`) asks for a shared lock and lets go at once: it creates no folder, no file
//! and no lock. The lock files stay (R-5 of the SPEC), one set per name ever claimed: the names
//! the launcher can give (its list, and the numbered forms of each up to
//! [`LAST_SUFFIX`](super::LAST_SUFFIX)), one leader name per project name and the names a person
//! gave beside a role flag. Each claimed name holds its `.live` lock and its `.owner` record, two
//! files per name (SPEC-20261210-launcher-name-ownership REQ-4).
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The folder of the machine-wide name locks under the home state folder.
const FOLDER: &str = "session-names";

/// Why a name was not given.
#[derive(Debug)]
pub enum Refusal {
    /// Another launcher holds the name, or the ownership record names another project, or the
    /// lock cannot be judged: the project that holds or owns it, when that could be read, with
    /// the process id and the start time the lock body names. `live_file` is the name's `.live`
    /// file, for a caller that asks whether a session holds it; `None` when the name's files
    /// cannot be judged.
    Held {
        project: Option<String>,
        pid: Option<String>,
        time: Option<u64>,
        live_file: Option<PathBuf>,
    },
    /// The folder or the lock file cannot be used: the reason.
    Unusable(String),
}

/// `<HOME>/.moai/session-names`.
pub fn folder(home: &Path) -> PathBuf {
    crate::home_workdir::root(home).join(FOLDER)
}

/// Whether the folder exists; a link or a thing that is not a folder is refused.
fn folder_exists(dir: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(dir) {
        Ok(m) if m.file_type().is_symlink() => Err(format!(
            "session names folder {} is a symlink; refused",
            dir.display()
        )),
        Ok(m) if !m.is_dir() => Err(format!(
            "session names folder {} is not a plain folder; refused",
            dir.display()
        )),
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        // The state folder is a file: there is no names folder. A probe passes here so that a
        // launch reaches `claim`, which refuses that HOME with the write check's own text.
        Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => Ok(false),
        Err(e) => Err(format!(
            "session names folder {} cannot be read: {e}",
            dir.display()
        )),
    }
}

/// The project a lock file says holds it: the `project=` line, reduced to the registry's
/// characters so that nothing but a plain name reaches a message.
fn holder_project(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let value = text
        .lines()
        .find_map(|l| l.strip_prefix("project="))?
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(64)
        .collect::<String>();
    (!value.is_empty()).then_some(value)
}

/// The lock body's `pid=` and `time=` lines, read the same filtered way as the project: the
/// process id reduced to its digits, the start time as the seconds of its epoch. A body that
/// cannot be read, or a line it does not name, leaves the field empty.
fn holder_pid_and_time(path: &Path) -> (Option<String>, Option<u64>) {
    let Ok(text) = fs::read_to_string(path) else {
        return (None, None);
    };
    let pid = text
        .lines()
        .find_map(|l| l.strip_prefix("pid="))
        .map(|l| {
            l.chars()
                .filter(|c| c.is_ascii_digit())
                .take(64)
                .collect::<String>()
        })
        .filter(|p| !p.is_empty());
    let time = text
        .lines()
        .find_map(|l| l.strip_prefix("time="))
        .and_then(|l| l.trim().parse::<u64>().ok());
    (pid, time)
}

/// A machine-wide lock held until it is dropped.
#[derive(Debug)]
pub struct Claim {
    _file: File,
}

/// Takes the exclusive machine-wide lock of `name` for the launcher of `project` (REQ-4, REQ-6,
/// REQ-7) and writes or reads the ownership record of `name` (SPEC-20261210 REQ-4, REQ-5). The
/// folder and the files are made when absent; a link, or anything that is not a plain folder or
/// file, is refused before it is opened.
pub fn claim(home: &Path, name: &str, project: &str) -> Result<Claim, Refusal> {
    if !crate::lane_registry::valid_name(name) {
        return Err(Refusal::Unusable(
            "session name is invalid: use 1 to 64 of A-Z a-z 0-9 . _ -".into(),
        ));
    }
    crate::home_write::check(home).map_err(|refused| Refusal::Unusable(refused.to_string()))?;
    let dir = folder(home);
    folder_exists(&dir).map_err(Refusal::Unusable)?;
    fs::create_dir_all(&dir).map_err(|e| {
        Refusal::Unusable(format!(
            "session names folder {} cannot be made: {e}",
            dir.display()
        ))
    })?;
    let path = dir.join(format!("{name}.live"));
    super::refuse_unless_regular(&path).map_err(Refusal::Unusable)?;
    let owner = dir.join(format!("{name}.owner"));
    super::refuse_unless_regular(&owner).map_err(Refusal::Unusable)?;
    let unusable =
        || Refusal::Unusable(format!("session name lock {} unavailable", path.display()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|_| unusable())?;
    match file.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            let (pid, time) = holder_pid_and_time(&path);
            return Err(Refusal::Held {
                project: holder_project(&path),
                pid,
                time,
                live_file: Some(path.clone()),
            });
        }
        Err(fs::TryLockError::Error(_)) => return Err(unusable()),
    }
    // @cc:careful this gate must stay under the exclusive lock it follows: the lock serializes
    // the claims of one name, so the first claim of a name is the one that takes the ownership
    // and a record naming another project is never overwritten. SPEC-20261210 REQ-5: the
    // ownership record is the gate, not information — the claim refuses with the owning
    // project named, before the launch goes on.
    if let Some(other) = holder_project(&owner).filter(|other| other.as_str() != project) {
        let (pid, time) = holder_pid_and_time(&path);
        return Err(Refusal::Held {
            project: Some(other),
            pid,
            time,
            live_file: Some(path.clone()),
        });
    }
    // An absent, empty or same-project record is written or refreshed, with the same time the
    // body gets (REQ-4). A failed owner write is information only, as the body write below:
    // the lock is held and the launch goes on.
    // @cc:later no release or transfer of an ownership record exists yet (a non-goal of the
    // SPEC); until one lands a record gates its name for every other project for good.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Ok(mut owner_file) = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&owner)
    {
        let _ = owner_file.write_all(format!("project={project}\ntime={secs}\n").as_bytes());
    }
    // REQ-6: information only. A failed write leaves the lock held and the launch goes on.
    let body = format!(
        "name={name}\nproject={project}\npid={}\ntime={secs}\n",
        std::process::id()
    );
    let mut f = &file;
    let _ = file.set_len(0);
    let _ = f.seek(SeekFrom::Start(0));
    let _ = f.write_all(body.as_bytes());
    Ok(Claim { _file: file })
}

/// Whether `name` could be claimed now by `project`, without making anything (REQ-8). An
/// ownership record of another project (SPEC-20261210 REQ-6), or a lock file or record that
/// cannot be judged, answers `Held`; a folder it cannot use answers `Unusable`.
pub fn probe(home: &Path, name: &str, project: &str) -> Result<(), Refusal> {
    let dir = folder(home);
    if !folder_exists(&dir).map_err(Refusal::Unusable)? {
        return Ok(());
    }
    let path = dir.join(format!("{name}.live"));
    let taken = || Refusal::Held {
        project: None,
        pid: None,
        time: None,
        live_file: None,
    };
    if super::refuse_unless_regular(&path).is_err() {
        return Err(taken());
    }
    // SPEC-20261210 REQ-6: the ownership record gates the name whether its lock is live or
    // not. A record that names another project answers Held with that project; a record that
    // cannot be judged answers Held like a lock that cannot be judged, and is never read (a
    // link is not followed).
    let owner = dir.join(format!("{name}.owner"));
    let owner_guard = super::refuse_unless_regular(&owner);
    let foreign = if owner_guard.is_ok() {
        holder_project(&owner).filter(|other| other.as_str() != project)
    } else {
        None
    };
    if foreign.is_some() || owner_guard.is_err() {
        let (pid, time) = holder_pid_and_time(&path);
        return Err(Refusal::Held {
            project: foreign,
            pid,
            time,
            live_file: owner_guard.is_ok().then_some(path),
        });
    }
    let file = match OpenOptions::new().read(true).open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(taken()),
    };
    match file.try_lock_shared() {
        Ok(()) => Ok(()),
        Err(fs::TryLockError::WouldBlock) => {
            let (pid, time) = holder_pid_and_time(&path);
            Err(Refusal::Held {
                project: holder_project(&path),
                pid,
                time,
                live_file: Some(path),
            })
        }
        Err(fs::TryLockError::Error(_)) => Err(taken()),
    }
}

/// The seconds of an epoch as an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ`), by the
/// civil-from-days calendar reckoning; no time-zone database is read, so the stamp is the same
/// on every machine and the epoch in the body decides it.
fn iso8601_utc(secs: u64) -> String {
    let (hour, min, sec) = ((secs / 3_600) % 24, (secs / 60) % 60, secs % 60);
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if month <= 2 { y + 1 } else { y };
    format!("{y:04}-{month:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

/// The refusal text of a name another launcher holds or another project owns (REQ-9): the
/// project the lock body or the ownership record names, with the process id and the start time
/// the body names when it has them, and both ways past it in the text — stopping that session,
/// or resuming under another registry name, which changes the registry name and leaves the
/// card reservation alone.
pub fn held_message(
    name: &str,
    project: Option<&str>,
    pid: Option<&str>,
    time: Option<u64>,
) -> String {
    let who = project.map_or_else(
        || "another session".to_string(),
        |p| format!("a session of project {p}"),
    );
    let facts = match (pid, time) {
        (Some(pid), Some(time)) => format!(" (pid {pid}, started {})", iso8601_utc(time)),
        (Some(pid), None) => format!(" (pid {pid})"),
        (None, Some(time)) => format!(" (started {})", iso8601_utc(time)),
        (None, None) => String::new(),
    };
    format!(
        "{name} is already held by {who} on this machine{facts}: stop that session, or resume \
         yours with `--name agent-<other>` (the registry name changes, the card reservation \
         stays)"
    )
}

/// How many numbers above [`LAST_SUFFIX`](super::LAST_SUFFIX) the refusal tries for its
/// `--name` example.
const EXAMPLE_TRIES: u32 = 100;

/// Where a probed name counts in [`used_up_message`]: `Some(true)` when a running session holds
/// its `.live` lock, `Some(false)` when it is only bound to another project, `None` when it is
/// free or its files cannot be judged. Only the message asks this, since asking takes a shared
/// lock that [`probe`] does not take on a name another project owns.
fn held_by_a_session(probed: Result<(), Refusal>) -> Option<bool> {
    let Err(Refusal::Held {
        project,
        live_file: Some(file),
        ..
    }) = probed
    else {
        return None;
    };
    match super::live_lock_held(&file) {
        Ok(true) => Some(true),
        Ok(false) => project.map(|_| false),
        Err(_) => None,
    }
}

/// The text of a pick with no name left (REQ-2). Every name the launcher can give is probed now:
/// the names running sessions hold are counted apart from those only bound to another project.
/// The `--name` shown passes [`probe`] and is free in the clone at `here`; a registry that cannot
/// be scanned leaves the example to [`probe`] alone.
pub fn used_up_message(home: &Path, here: &Path, project: &str) -> String {
    let listed = super::AGENT_NAMES.iter().map(|n| format!("agent-{n}"));
    let numbered = (2..=super::LAST_SUFFIX).flat_map(|k| {
        super::AGENT_NAMES
            .iter()
            .map(move |n| format!("agent-{n}-{k}"))
    });
    let (mut total, mut live, mut bound) = (0, 0, 0);
    for name in listed.chain(numbered) {
        total += 1;
        match held_by_a_session(probe(home, &name, project)) {
            Some(true) => live += 1,
            Some(false) => bound += 1,
            None => {}
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let taken_here = super::names_taken_here(here, now).unwrap_or_default();
    let example = (super::LAST_SUFFIX + 1..=super::LAST_SUFFIX + EXAMPLE_TRIES)
        .map(|k| format!("agent-{}-{k}", super::AGENT_NAMES[0]))
        .find(|name| !taken_here.contains(name) && probe(home, name, project).is_ok())
        .unwrap_or_else(|| "<name>".to_string());
    format!(
        "none of the launcher's {total} names is free for this project on this machine: {live} are held by running sessions and {bound} belong to other projects; name this session with `--name {example}`"
    )
}

/// The name a launch will use and the names to go on to when the first is taken in the meantime.
#[derive(Debug)]
pub struct Plan {
    pub name: String,
    pub alternatives: Vec<String>,
}

fn refusal_text(name: &str, why: Refusal) -> String {
    match why {
        Refusal::Held {
            project, pid, time, ..
        } => held_message(name, project.as_deref(), pid.as_deref(), time),
        Refusal::Unusable(reason) => reason,
    }
}

/// A name that is fixed (`-l`, or `--name` beside a role flag): refused when another launcher
/// holds it, or when the ownership record names another project (SPEC-20261210 REQ-8) — no
/// live lock is needed for that refusal. A name the registry rejects is left to the launcher's
/// own check (REQ-5, D-3).
pub fn plan_fixed(home: &Path, here: &Path, name: &str) -> Result<Plan, String> {
    if crate::lane_registry::valid_name(name) {
        let project = super::project_name(here);
        probe(home, name, &project).map_err(|why| refusal_text(name, why))?;
    }
    Ok(Plan {
        name: name.to_string(),
        alternatives: Vec::new(),
    })
}

/// `candidates` without the names of lanes that hold a card: those whose registry entry lists as
/// its session or a previous session the holder of a `held` reservation, so a lane started
/// fresh never takes the name a restarted lane is looked up by (SPEC-20261206-lane-restart-
/// takeover REQ-11). The order is kept. When the registry or the ledger cannot be read, the
/// candidates are returned as they are and one line on stderr names what could not be read
/// (REQ-12). Reads only. Every name left out is an error that names `--name`.
pub fn without_holder_names(here: &Path, candidates: Vec<String>) -> Result<Vec<String>, String> {
    let held = match crate::lane_registry::held_lane_names(here) {
        Ok(held) => held,
        Err(why) => {
            let line = why.lines().next().unwrap_or_default();
            eprintln!("moai: lane names that hold a card are not skipped: {line}");
            return Ok(candidates);
        }
    };
    let count = candidates.len();
    let free: Vec<String> = candidates
        .into_iter()
        .filter(|name| !held.contains(name))
        .collect();
    if free.is_empty() && count > 0 {
        return Err(format!(
            "every name the launcher can give ({count} names) belongs to a lane that holds a card: name this session with `--name <name>`"
        ));
    }
    Ok(free)
}

/// A lane name chosen from `candidates` (in the launcher's seeded order): the first that no
/// launcher of the machine holds and that no other project owns (SPEC-20261210 REQ-6); the
/// ones after it are kept for a race at the claim (REQ-1, REQ-2).
pub fn plan_lane(home: &Path, here: &Path, candidates: Vec<String>) -> Result<Plan, String> {
    let project = super::project_name(here);
    let mut free: Vec<String> = Vec::new();
    for name in candidates {
        match probe(home, &name, &project) {
            Ok(()) => free.push(name),
            Err(Refusal::Held { .. }) => {}
            Err(Refusal::Unusable(reason)) => return Err(reason),
        }
    }
    if free.is_empty() {
        return Err(used_up_message(home, here, &project));
    }
    let name = free.remove(0);
    Ok(Plan {
        name,
        alternatives: free,
    })
}

/// The old name of a resumed lane that another project owns or another launcher holds
/// (SPEC-20261212-lane-resume-new-name): the name, and the project that holds it when that
/// could be read.
#[derive(Debug)]
pub struct Moved {
    pub old: String,
    pub by: Option<String>,
}

/// The name of a lane resumed by its session id, where the caller gave no name and the old one
/// came from the card ledger or the registry (SPEC-20261212-lane-resume-new-name REQ-1). A
/// name no other project owns and no other launcher holds is the plan as in [`plan_fixed`]. A
/// name that is owned or held is not refused: `fresh` lists the lane planner's candidates and
/// [`plan_lane`] picks a new name from them, with the old name and its holder returned so the
/// caller can tell the person (REQ-4); a planner with no free name refuses (REQ-2). A folder
/// or lock file that cannot be used still refuses, as before.
pub fn plan_resumed(
    home: &Path,
    here: &Path,
    old: &str,
    fresh: impl FnOnce() -> Result<Vec<String>, String>,
) -> Result<(Plan, Option<Moved>), String> {
    if crate::lane_registry::valid_name(old) {
        let project = super::project_name(here);
        match probe(home, old, &project) {
            Ok(()) => {}
            Err(Refusal::Held { project: by, .. }) => {
                let plan = plan_lane(home, here, fresh()?)?;
                let moved = Moved {
                    old: old.to_string(),
                    by,
                };
                return Ok((plan, Some(moved)));
            }
            Err(Refusal::Unusable(reason)) => return Err(reason),
        }
    }
    let plan = Plan {
        name: old.to_string(),
        alternatives: Vec::new(),
    };
    Ok((plan, None))
}

/// The one stderr line of a resume under a new name (REQ-4): the old name, who holds it, the
/// new name, and that the card reservation stays.
pub fn moved_message(moved: &Moved, new: &str) -> String {
    let who = moved
        .by
        .as_deref()
        .map_or_else(|| "another session".to_string(), |p| format!("project {p}"));
    format!(
        "moai: {} is held by {who}; resuming as {new} (the card reservation stays)",
        moved.old
    )
}

/// What a launch holds while its host runs: the machine-wide claim, then the clone's lock.
#[derive(Debug)]
pub struct Held {
    _machine: Option<Claim>,
    _clone: Option<File>,
}

/// Takes the locks of a launch, machine-wide first when `machine` is set (a role flag) and then the
/// clone's own (REQ-4). The clone's lock is let go together with the machine-wide one when the
/// second cannot be taken. A name that is taken in the meantime goes on to the next of
/// `alternatives`; the last name's refusal is the answer. Outside a git repository there is no
/// sessions folder and only the machine-wide claim is made. Returns the name that was claimed.
pub fn hold(
    here: &Path,
    home: Option<&Path>,
    name: &str,
    alternatives: &[String],
    machine: bool,
) -> Result<(String, Held), String> {
    let project = machine.then(|| super::project_name(here));
    let mut names: Vec<&str> = vec![name];
    names.extend(alternatives.iter().map(String::as_str));
    let last = names.len() - 1;
    for (i, cand) in names.into_iter().enumerate() {
        let fail = |why: String| format!("cannot start {cand}: {why}");
        let machine_claim = match (&project, home) {
            (Some(project), Some(home)) => match claim(home, cand, project) {
                Ok(c) => Some(c),
                Err(Refusal::Held { .. }) if i < last => continue,
                Err(why) => return Err(fail(refusal_text(cand, why))),
            },
            (Some(_), None) => return Err(fail("the home folder cannot be resolved".into())),
            (None, _) => None,
        };
        let clone_lock = match super::agent_seq_dir(here) {
            Ok(dir) => match super::try_lock_named_live(&dir, cand) {
                Ok(f) => Some(f),
                Err(super::LiveLockError::Held(_)) if i < last => continue,
                Err(super::LiveLockError::Held(why) | super::LiveLockError::Other(why)) => {
                    return Err(fail(why))
                }
            },
            // No sessions folder (not a git repository): no clone lock, the lookup stays unknown.
            Err(_) => None,
        };
        return Ok((
            cand.to_string(),
            Held {
                _machine: machine_claim,
                _clone: clone_lock,
            },
        ));
    }
    Err("no session name to start".into())
}
