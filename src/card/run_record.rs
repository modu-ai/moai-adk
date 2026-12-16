//! The record of one remote run (SPEC-20261215-lane-status-line REQ-6, REQ-7).
//!
//! `card ci-check` and the landing gate write one file per remote run they start, in
//! `<HOME>/.moai/projects/<project_id>/run-records/`: the cards, the run id and its link, the
//! process that waits, the start and the last poll. It is closed when the wait ends. A record
//! that is still open names a process that may still be waiting, or one that died while it did.
//!
//! The record is evidence for `card status` and never part of a check's answer: a record that
//! cannot be written prints one warning and nothing else changes (REQ-7). HOME is an argument,
//! never read from the environment here.

use crate::card::ci_check::pick_run;
use crate::forge::policy::Clock;
use crate::forge::transport::{HttpRequest, HttpResponse, Transport};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// The folder of the records below the project's home folder.
const DIR: &str = "run-records";

/// The most bytes read of one record file; a larger file is no record.
const MAX_BYTES: u64 = 64 * 1024;

/// The `kind` of a record written by `card ci-check`.
pub const CI_CHECK: &str = "ci-check";
/// The `kind` of a record written by `card ci-check --os`.
pub const CI_CHECK_OS: &str = "ci-check-os";
/// The `kind` of a record written by the landing gate.
pub const LAND_GATE: &str = "land-gate";

/// One remote run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub kind: String,
    /// The cards the run checks: one for `ci-check`, the cards of the join for the gate, none
    /// for a merge that belongs to no card.
    pub cards: Vec<String>,
    /// The full commit id the run checks.
    pub head: String,
    /// Unknown until a poll of the run list shows the run.
    pub run_id: Option<u64>,
    pub link: Option<String>,
    /// The process that waits for the run.
    pub pid: u32,
    pub started_at: i64,
    pub last_poll_at: i64,
    /// Set when the wait ended.
    pub closed_at: Option<i64>,
    /// How the wait ended, set with `closed_at`.
    pub outcome: Option<String>,
}

/// The folder of the records of `project_id`. Builds a path; touches nothing.
pub fn dir(home: &Path, project_id: &str) -> Result<PathBuf, String> {
    crate::ledger::location::project_dir(home, project_id)
        .map(|d| d.join(DIR))
        .map_err(|e| e.to_string())
}

/// The file name of the record of one kind and head: a rerun on the same head replaces it.
fn file_name(kind: &str, head: &str) -> String {
    format!("{kind}-{}.json", head.get(..12).unwrap_or(head))
}

/// What a read of the record folder found.
#[derive(Debug, Default)]
pub struct Records {
    pub records: Vec<RunRecord>,
    /// The files that are there and cannot be read as a record, by path.
    pub unreadable: Vec<String>,
}

/// Every record of `project_id`, open and closed, in file name order. A folder that does not
/// exist holds no record; a folder that cannot be listed is an error, never "no record".
pub fn read_all(home: &Path, project_id: &str) -> Result<Records, String> {
    let dir = dir(home, project_id)?;
    let listed = match std::fs::read_dir(&dir) {
        Ok(listed) => listed,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Records::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", dir.display())),
    };
    let mut paths = Vec::new();
    for entry in listed {
        let path = entry
            .map_err(|e| format!("cannot read {}: {e}", dir.display()))?
            .path();
        if path.extension().is_some_and(|e| e == "json") {
            paths.push(path);
        }
    }
    paths.sort();
    let mut found = Records::default();
    for path in paths {
        match read_one(&path) {
            Some(record) => found.records.push(record),
            None => found.unreadable.push(path.to_string_lossy().into_owned()),
        }
    }
    Ok(found)
}

/// The record at `path`, when it is a regular file of a record's size and shape.
fn read_one(path: &Path) -> Option<RunRecord> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Writes `record`: a new temporary file, then a rename over the record's name, so a reader sees
/// the old record or the new one and a link at that name is replaced, not followed. The
/// project's home folder is made by `register` only, so a project without one has no record.
fn write(home: &Path, project_id: &str, record: &RunRecord) -> Result<(), String> {
    use std::io::Write;
    crate::home_write::check(home).map_err(|r| r.text(crate::ui_text::Lang::En))?;
    let dir = dir(home, project_id)?;
    let Some(project_dir) = dir.parent().filter(|p| p.is_dir()) else {
        return Err("the project has no home state folder".to_string());
    };
    if let Some(root) = project_dir.parent().and_then(Path::parent) {
        crate::layout::refuse_linked_home_path(root, &dir)?;
    }
    let why = |e: std::io::Error| format!("cannot write below {}: {e}", dir.display());
    match std::fs::create_dir(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && dir.is_dir() => {}
        Err(e) => return Err(why(e)),
    }
    let name = file_name(&record.kind, &record.head);
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let bytes = serde_json::to_vec(record).map_err(|e| e.to_string())?;
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .and_then(|mut file| file.write_all(&bytes))
        .and_then(|()| std::fs::rename(&temp, dir.join(&name)));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written.map_err(why)
}

/// The record of the run a process is waiting for.
pub struct Writer {
    /// `None` once there is nowhere to write: no HOME was given, or a write failed.
    place: Option<(PathBuf, String)>,
    record: RunRecord,
}

impl Writer {
    /// Opens the record of a run that was just started. With `home` `None` nothing is written.
    pub fn open(
        project: &Path,
        home: Option<&Path>,
        kind: &str,
        cards: &[String],
        head: &str,
        now: i64,
    ) -> Writer {
        let record = RunRecord {
            kind: kind.to_string(),
            cards: cards.to_vec(),
            head: head.to_string(),
            run_id: None,
            link: None,
            pid: std::process::id(),
            started_at: now,
            last_poll_at: now,
            closed_at: None,
            outcome: None,
        };
        let mut writer = Writer {
            place: None,
            record,
        };
        if let Some(home) = home {
            match crate::ledger::command::project_id_of(project) {
                Ok(id) => writer.place = Some((home.to_path_buf(), id)),
                Err(why) => warn(&why.to_string()),
            }
        }
        writer.save();
        writer
    }

    /// One poll of the run source; `run` is the matching run it showed, if any.
    pub fn poll(&mut self, run: Option<(u64, String)>, now: i64) {
        if let Some((id, link)) = run {
            self.record.run_id = Some(id);
            self.record.link = Some(link);
        }
        self.record.last_poll_at = now;
        self.save();
    }

    /// The wait ended as `outcome`.
    pub fn close(&mut self, outcome: &str, now: i64) {
        self.record.closed_at = Some(now);
        self.record.outcome = Some(outcome.to_string());
        self.save();
    }

    /// Writes the record; the first failure warns once and ends the writing.
    fn save(&mut self) {
        let Some((home, id)) = &self.place else {
            return;
        };
        if let Err(why) = write(home, id, &self.record) {
            warn(&why);
            self.place = None;
        }
    }
}

fn warn(why: &str) {
    eprintln!("moai: warning: the run record cannot be written ({why}); the check goes on");
}

/// The transport of a wait that records its run: each answer of the run list is one poll. The
/// answers pass through unchanged.
pub struct Tracked<'a, T: Transport> {
    pub inner: &'a T,
    pub writer: &'a RefCell<Writer>,
    pub clock: &'a dyn Clock,
    /// The run name and the workflow file of the run that is waited for.
    pub workflow: (&'a str, &'a str),
}

impl<T: Transport> Transport for Tracked<'_, T> {
    fn send(&self, req: &HttpRequest) -> Result<HttpResponse, String> {
        let answer = self.inner.send(req);
        if let Some((repo_url, _)) = req.url.split_once("/actions/runs?") {
            let run = answer
                .as_ref()
                .ok()
                .filter(|r| r.status == 200)
                .and_then(|r| r.body.as_ref())
                .and_then(|b| b.get("workflow_runs"))
                .and_then(Value::as_array)
                .and_then(|runs| pick_run(runs, self.workflow.0, self.workflow.1))
                .and_then(|run| {
                    let id = run["id"].as_u64()?;
                    let link = run["html_url"].as_str().map_or_else(
                        || {
                            let web = repo_url.replace("api.github.com/repos", "github.com");
                            format!("{web}/actions/runs/{id}")
                        },
                        str::to_string,
                    );
                    Some((id, link))
                });
            self.writer.borrow_mut().poll(run, self.clock.now());
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    fn sample() -> RunRecord {
        RunRecord {
            kind: LAND_GATE.to_string(),
            cards: vec!["C-1".to_string(), "C-2".to_string()],
            head: HEAD.to_string(),
            run_id: Some(7),
            link: Some("https://github.com/o/r/actions/runs/7".to_string()),
            pid: 42,
            started_at: 10,
            last_poll_at: 20,
            closed_at: None,
            outcome: None,
        }
    }

    #[test]
    fn run_records_read_back_as_written_and_a_broken_file_is_named() {
        let home = tempfile::tempdir().unwrap();
        crate::ledger::register(home.path(), "demo").unwrap();
        write(home.path(), "demo", &sample()).unwrap();
        let folder = dir(home.path(), "demo").unwrap();
        std::fs::write(folder.join("broken.json"), "{").unwrap();
        let found = read_all(home.path(), "demo").unwrap();
        assert_eq!(found.records, vec![sample()]);
        assert_eq!(found.unreadable.len(), 1, "{:?}", found.unreadable);
    }

    #[test]
    fn run_records_are_not_written_without_a_project_home_folder() {
        let home = tempfile::tempdir().unwrap();
        assert!(write(home.path(), "demo", &sample()).is_err());
        assert!(read_all(home.path(), "demo").unwrap().records.is_empty());
        assert!(!dir(home.path(), "demo").unwrap().exists());
    }
}
