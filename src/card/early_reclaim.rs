//! The proof that lets `card reclaim` take a reservation before its lease ends
//! (SPEC-20261120-reclaim-dead-holder). The user decision of 2026-11-20: a reservation whose
//! holder session is proven gone is reclaimed even while its lease runs, and only then.
//!
//! Three proofs, every one read-only, every one answering "proven" or a named reason:
//! 1. the liveness lookup of the holder session answers `launcher-exited`
//!    ([`crate::lane_registry::liveness_of_session`]; `alive` and `unknown` both refuse);
//! 2. the recorded worktree is gone, or clean (nothing uncommitted, nothing unpushed): the same
//!    gate every takeover passes ([`super::dispatch::worktree_gate`]); a reservation that records
//!    no worktree proves nothing about the work and is refused;
//! 3. no running process has the worktree, or a folder below it, as its working folder.
//!
//! Anything that cannot be read, a platform without a probe included, is "unproven": the lease
//! rule stays as it was. The proof writes nothing; the ledger transaction that uses it re-checks
//! the holder and the generation ([`crate::ledger::reservation::reclaim_early`]).
//!
//! The leader's release alone has one more proof, for a holder that recorded no host process:
//! the holder is absent from every place that would show it (SPEC-20261214-gone-holder-handover),
//! with the same worktree proofs behind the strict gate.

use super::dispatch::{worktree_gate_keeping_commits, worktree_gate_or_handover};
use crate::host_wake::{
    host_config_dir, host_process_of_session, host_records_of, process_state, HostProcess,
    HostRecord, ProcessState,
};
use crate::ledger::{self, reservation};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

/// The runtime state folder, relative to a state folder. Tools write their state and caches
/// there and rewrite them on their next run, so an untracked file left in it is no work
/// (SPEC-20261122-test-defects-session-reclaim REQ-3; it widens the one counts file of
/// SPEC-20261120-reclaim-dead-holder REQ-12 to the folder).
const RUNTIME_STATE: &str = "state";

/// The earlier (Go) generation's runtime state folder, which the statusline still reads.
const GO_RUNTIME_STATE: &str = ".moai/state/";

/// The build and tool output folder at the worktree root (SPEC-20261218-target-output-clean).
const TARGET_OUTPUT: &str = "target/";

/// The runtime state folder the worktree `root` uses now, relative and ending with a slash:
/// resolved once per check and handed to the two entry rules below.
pub(super) fn state_prefix(root: &Path) -> String {
    format!("{}/", crate::state_root::rel(root, RUNTIME_STATE))
}

/// True when one `git status --porcelain=v1 -z --untracked-files=all` entry is an untracked
/// file under the runtime state folder `state` (from [`state_prefix`]) or under the earlier
/// generation's. The entry is read as written: `-z` leaves a name with a space unquoted
/// (SPEC-20261122-test-defects-session-reclaim AC-9). A changed tracked file and an untracked
/// file outside the folder are never a cache: they stay work (REQ-4). An untracked file under
/// the root `target/` is the tool's own output (the `check affected` summaries, the landing
/// logs) in a project whose managed ignore list has no `target/` line, so it is no work either
/// (SPEC-20261218-target-output-clean REQ-1, REQ-2): only the root folder counts, never a name
/// that merely starts alike or a `target/` below another folder.
pub(super) fn is_tool_cache_entry(state: &str, line: &str) -> bool {
    line.strip_prefix("?? ").is_some_and(|path| {
        path.starts_with(state)
            || path.starts_with(GO_RUNTIME_STATE)
            || path.starts_with(TARGET_OUTPUT)
    })
}

/// A complete proof, about one holder.
#[derive(Debug)]
pub struct Proof {
    /// The holder session the proof is about; the ledger transaction refuses another one.
    pub holder: String,
    /// One short line for the reclaim reason.
    pub text: String,
    /// The same facts for the event payload.
    pub detail: Value,
}

/// What [`assess`] found.
#[derive(Debug)]
pub enum Early {
    /// The ordinary rules apply: the lease has ended, the caller is the holder, there is no
    /// held reservation, or the ledger cannot be read here (the ordinary path refuses it).
    NotNeeded,
    /// The lease is live and every proof holds.
    Proven(Proof),
    /// The lease is live and this proof is missing (the first one found).
    Unproven(String),
}

/// Looks at the card's current reservation and, when it is held by another session with a lease
/// that has not ended, collects the three proofs. Reads only.
pub fn assess(project: &Path, home: &Path, card_id: i64, to_holder: &str) -> Early {
    assess_with(project, home, card_id, to_holder, false)
}

/// [`assess`], and with `by_process` (the leader's release) a holder whose recorded host process
/// has exited may be proven gone without its registry entry (SPEC-20261206-lane-restart-takeover
/// REQ-6), and a holder with no recorded process may be proven absent
/// (SPEC-20261214-gone-holder-handover REQ-1); every other holder is judged by the proofs above
/// exactly as before (REQ-7).
pub fn assess_with(
    project: &Path,
    home: &Path,
    card_id: i64,
    to_holder: &str,
    by_process: bool,
) -> Early {
    let Ok(id) = crate::ledger::command::project_id_of(project) else {
        return Early::NotNeeded;
    };
    let Ok(ro) = ledger::open_read_only(home, &id) else {
        return Early::NotNeeded;
    };
    let Ok(Some(cur)) = reservation::current(ro.conn(), card_id) else {
        return Early::NotNeeded;
    };
    if cur.holder == to_holder || cur.status != "held" {
        return Early::NotNeeded;
    }
    let Ok(now) = ro
        .conn()
        .query_row("SELECT unixepoch()", [], |r| r.get::<_, i64>(0))
    else {
        return Early::NotNeeded;
    };
    if reservation::lease_ended(cur.lease_until, now) {
        return Early::NotNeeded;
    }
    let host = by_process
        .then(|| reservation::host_process_of(ro.conn(), card_id, cur.generation, &cur.holder))
        .flatten();
    match prove(project, &cur, now, host.as_ref()) {
        Ok(proof) => Early::Proven(proof),
        // With no recorded process nothing can be seen to exit, so the leader's release may still
        // find the holder absent (SPEC-20261214-gone-holder-handover REQ-1, REQ-5).
        Err(why) if by_process && host.is_none() => {
            match prove_absent(ro.conn(), project, &cur, now, to_holder) {
                Ok(proof) => Early::Proven(proof),
                Err(missing) => {
                    Early::Unproven(format!("{why}; nor is the holder proven absent: {missing}"))
                }
            }
        }
        Err(why) => Early::Unproven(why),
    }
}

/// The proof for a holder that no recorded process stands for (SPEC-20261214-gone-holder-handover
/// REQ-2, REQ-3): [`no_recorded_process`] and [`holder_absent`], then the worktree proofs behind
/// the strict gate, so an uncommitted change is never handed over. `leader` is the calling
/// session.
fn prove_absent(
    conn: &Connection,
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
    leader: &str,
) -> Result<Proof, String> {
    let Some(worktree) = cur.worktree.as_deref().filter(|w| !w.is_empty()) else {
        return Err("the reservation records no worktree".to_string());
    };
    no_recorded_process(conn, cur)?;
    holder_absent(project, cur, now, leader)?;
    worktree_proofs(project, cur, worktree, None, None)
}

/// Whether the ledger holds no host process at all for the reservation of `cur` (REQ-1).
/// [`reservation::host_process_of`] answers `None` also for a query that fails, for a value that
/// cannot be used and for a blank record behind which an older one stands; each of those refuses
/// here. The events read are the ones it reads.
fn no_recorded_process(conn: &Connection, cur: &reservation::Reservation) -> Result<(), String> {
    let held: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM event \
             WHERE card_id = ?1 AND kind IN ('reserve', 'card.adopt', 'card.reclaim', 'renew') \
               AND json_extract(payload, '$.generation') = ?2 \
               AND json_extract(payload, '$.holder') = ?3 \
               AND json_type(payload, '$.host_process') <> 'null'",
            params![cur.card_id, cur.generation, cur.holder],
            |r| r.get(0),
        )
        .map_err(|e| format!("the recorded host process cannot be read: {e}"))?;
    if held > 0 {
        return Err(
            "the ledger holds a host process for the holder that does not show it exited"
                .to_string(),
        );
    }
    Ok(())
}

/// Whether nothing shows the holder of `cur` (REQ-2). Every part is required and one that cannot
/// be read refuses.
///
/// @cc:careful this ends a live reservation because nothing was found, so each part guards
/// against reading "nothing found" where nothing could have been found; keep all of them.
fn holder_absent(
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
    leader: &str,
) -> Result<(), String> {
    let holder = cur.holder.as_str();
    // Only a host session id is written into host records and registry entries as a session.
    if !crate::session_current::well_formed(holder) {
        return Err(
            "the holder is not shaped like a host session id, so no host record could name it"
                .to_string(),
        );
    }
    // The leader's own record shows that the host records its sessions in this config folder.
    let config = host_config_dir();
    if host_process_of_session(&config, leader).is_none() {
        return Err(
            "no host record of this leader session names a running process, so a missing record \
             of the holder shows nothing"
                .to_string(),
        );
    }
    holder_not_running(&config, holder)?;
    // The strict reader: an entry that cannot be read is an error, never "no entry".
    let entries = crate::lane_registry::session_entries(project)?;
    let named = entries.iter().find(|e| {
        e.session.as_deref() == Some(holder)
            || (e.lease_until > now && e.previous_sessions.iter().any(|s| s == holder))
    });
    match named {
        Some(entry) => Err(format!(
            "the registry entry {} names the holder session",
            entry.name
        )),
        None => Ok(()),
    }
}

/// Whether no host session record in `config` stands for a running process of `holder` (REQ-2):
/// the absent proof of the leader's release and the process proof of `card adopt` ask it.
/// [`host_records_of`] skips an entry it cannot read, so [`all_records_readable`] comes first.
pub(super) fn holder_not_running(config: &Path, holder: &str) -> Result<(), String> {
    all_records_readable(config, holder)?;
    let records = host_records_of(config, holder)
        .map_err(|e| format!("the host session records cannot be read: {e}"))?;
    if any_record_runs(&records) {
        return Err(
            "a host session record names the holder for a process that runs or cannot be compared"
                .to_string(),
        );
    }
    Ok(())
}

/// The most a host session record may be, the limit [`host_records_of`] reads by.
const MAX_HOST_RECORD_BYTES: u64 = 64 * 1024;

/// Every `*.json` entry of the host session folder can be read and parsed, and one that names
/// `holder` carries a usable pid. An entry that cannot may be the record of a live holder, so it
/// is never counted as "no record". A missing folder holds no entry.
fn all_records_readable(config: &Path, holder: &str) -> Result<(), String> {
    let folder = |e: std::io::Error| format!("the host session records cannot be read: {e}");
    let entries = match std::fs::read_dir(config.join("sessions")) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(folder(e)),
    };
    for entry in entries {
        let path = entry.map_err(folder)?.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let unread = |why: String| {
            format!(
                "a host session record cannot be read, and it may be the holder's: {}: {why}",
                path.display()
            )
        };
        let meta = std::fs::symlink_metadata(&path).map_err(|e| unread(e.to_string()))?;
        if !meta.is_file() || meta.len() > MAX_HOST_RECORD_BYTES {
            return Err(unread("not a regular file within the size limit".into()));
        }
        let text = std::fs::read_to_string(&path).map_err(|e| unread(e.to_string()))?;
        let value: Value = serde_json::from_str(&text).map_err(|e| unread(e.to_string()))?;
        let usable_pid = value["pid"]
            .as_u64()
            .and_then(|p| u32::try_from(p).ok())
            .is_some_and(|p| p > 0);
        if value["sessionId"].as_str() == Some(holder) && !usable_pid {
            return Err(
                "a host session record names the holder with no process id to compare".to_string(),
            );
        }
    }
    Ok(())
}

/// The three proofs for one live reservation, in the order the refusal names them. `now` is the
/// ledger's clock, the one the reservation lease is read against.
fn prove(
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
    host: Option<&HostProcess>,
) -> Result<Proof, String> {
    let Some(worktree) = cur.worktree.as_deref().filter(|w| !w.is_empty()) else {
        return Err(
            "the reservation records no worktree, so nothing shows that no work is \
                    left there"
                .to_string(),
        );
    };
    let gone = holder_gone(project, cur, now, host)?;
    worktree_proofs(project, cur, worktree, Some(&gone.name), gone.exited)
}

/// What shows the holder gone: the registry entry name of a holder whose launcher exited, or
/// the recorded host process that exited.
struct Gone<'a> {
    name: String,
    exited: Option<&'a HostProcess>,
}

/// The liveness half of [`prove`], with no look at the worktree. The holder's recorded host
/// process has exited: the launcher proofs are not read at all. Everything else, a process that
/// still runs included, is judged by them as before.
fn holder_gone<'a>(
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
    host: Option<&'a HostProcess>,
) -> Result<Gone<'a>, String> {
    let exited = host.filter(|h| process_exit_proven(project, cur, now, h));
    let name = match exited {
        Some(_) => String::new(),
        None => launcher_proofs(project, cur, now)?,
    };
    Ok(Gone { name, exited })
}

/// The proof that the holder of `cur` is gone, as the event detail: the same two shapes the early
/// reclaim and the leader's release record (`launcher-exited` or `host-process-exited`), with no
/// word about the worktree. `card rescue` asks for it while the lease runs, since the worktree is
/// what it is about to read and change (SPEC-20261209-card-rescue-wip REQ-2). `Err` names the
/// first missing part.
pub(super) fn holder_gone_detail(
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
    host: Option<&HostProcess>,
) -> Result<Value, String> {
    let gone = holder_gone(project, cur, now, host)?;
    Ok(match gone.exited {
        Some(host) => json!({
            "liveness": "host-process-exited",
            "host_process": host.to_json(),
        }),
        None => json!({
            "liveness": "launcher-exited",
            "session_name": gone.name,
            "live_file": true,
            "registry_lease_ended": true,
        }),
    })
}

/// Whether the host process the holder recorded has exited and nothing else shows the holder
/// alive (SPEC-20261206-lane-restart-takeover REQ-6, REQ-7): the recorded pid no longer runs
/// with its recorded start, no readable host session record names the holder session for a
/// process that runs (or whose start cannot be compared), and no registry entry that names the
/// holder session runs. A host session folder that exists and cannot be read proves nothing.
fn process_exit_proven(
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
    host: &HostProcess,
) -> bool {
    if process_state(host.pid, &host.start) != ProcessState::Exited {
        return false;
    }
    let Ok(records) = host_records_of(&host_config_dir(), &cur.holder) else {
        return false;
    };
    !any_record_runs(&records)
        && crate::lane_registry::running_entry_of_session(project, &cur.holder, now).is_none()
}

/// Whether one of the host records of a session stands for a process that runs, or whose start
/// cannot be compared.
fn any_record_runs(records: &[HostRecord]) -> bool {
    records.iter().any(|r| {
        r.start
            .as_deref()
            .is_none_or(|start| process_state(r.pid, start) != ProcessState::Exited)
    })
}

/// The launcher proofs of [`prove`]: the liveness lookup, the `.live` file and the registry lease.
/// `Ok` names the registry entry of the holder session.
fn launcher_proofs(
    project: &Path,
    cur: &reservation::Reservation,
    now: i64,
) -> Result<String, String> {
    holder_launcher_proof(project, &cur.holder, now)
}

/// The launcher-exit proof about the session `holder` alone: the liveness lookup answers
/// `launcher-exited` and the launcher lock file (`.live`) exists. The registry lease is not
/// looked at (SPEC-20261209-lane-name-resume D-1: a restart happens inside the lease, so the
/// launcher exit alone is the proof the resume pick judges). `Ok` names the holder's registry
/// entry and carries the trace, so a caller that also needs the lease end reads it once.
/// Every part that is missing, unknown or unreadable is an `Err` naming it.
pub(super) fn holder_launcher_exit_proof(
    project: &Path,
    holder: &str,
) -> Result<(String, crate::lane_registry::LauncherTrace), String> {
    let (live, why) = crate::lane_registry::liveness_of_session(project, holder);
    let name = why["name"].as_str().unwrap_or("").to_string();
    match live {
        crate::lane_registry::Liveness::LauncherExited => {}
        crate::lane_registry::Liveness::Alive => {
            return Err("the holder session's launcher is still running".to_string());
        }
        crate::lane_registry::Liveness::Unknown => {
            let reason = why["reason"].as_str().unwrap_or("no reason given");
            return Err(format!(
                "the holder session's liveness is unknown, never a proof: {reason}"
            ));
        }
    }
    // The host process the session runs now keeps the proof off (REQ-3,
    // SPEC-20261210-lane-start-many-ended-holders), the way [`process_exit_proven`] reads it:
    // a readable record whose pid runs — or whose start cannot be compared — is a session
    // that did not end. A records folder that cannot be read proves nothing (the safe side),
    // so it is an `Err` too.
    let records =
        crate::host_wake::host_records_of(&crate::host_wake::host_config_dir(), holder)
            .map_err(|e| format!("the host session records cannot be read, never a proof: {e}"))?;
    if records.iter().any(|r| {
        r.start
            .as_deref()
            .is_none_or(|start| process_state(r.pid, start) != ProcessState::Exited)
    }) {
        return Err(format!(
            "the holder session {name}'s host process is still running"
        ));
    }
    // The lookup above answers `launcher-exited` for every session that has no `.live` file:
    // one registered with `session-register` alone (a pane of a session manager, a plain `claude`) never had a
    // launcher, and is not gone for that. The launcher counts only when its lock file exists
    // (and nobody holds it, the answer above); the lease end rides along on the trace.
    let trace = crate::lane_registry::launcher_trace_of_session(project, holder).map_err(|e| {
        format!("the holder session's launcher record cannot be read, never a proof: {e}")
    })?;
    if !trace.live_file {
        return Err(format!(
            "the holder session {name} has no launcher lock file (.live), so nothing shows that a \
             launcher ever ran for it; a session registered with session-register alone is never \
             proven gone"
        ));
    }
    Ok((name, trace))
}

/// The launcher proofs about the session `holder` alone: the same three facts [`launcher_proofs`]
/// reads, for a caller that has no reservation in hand. The work limit leaves a card out of its
/// count only on this proof (SPEC-20261206-dead-session-blockers REQ-1, REQ-2): the
/// [`holder_launcher_exit_proof`] above with the registry-lease check layered on top of it
/// (SPEC-20261120-reclaim-dead-holder REQ-1; audit of the early reclaim, B1). `Err` names the
/// first missing part.
pub(super) fn holder_launcher_proof(
    project: &Path,
    holder: &str,
    now: i64,
) -> Result<String, String> {
    let (name, trace) = holder_launcher_exit_proof(project, holder)?;
    if trace.lease_until > now {
        return Err(format!(
            "the registry lease of the holder session {name} has not ended ({} s left)",
            trace.lease_until - now
        ));
    }
    Ok(name)
}

/// The worktree proofs of [`prove`] and the proof itself; `name` is the holder's registry entry
/// (`None`: the holder is absent, [`prove_absent`]), and `exited` the recorded host process when
/// that is what showed the holder gone.
fn worktree_proofs(
    project: &Path,
    cur: &reservation::Reservation,
    worktree: &str,
    name: Option<&str>,
    exited: Option<&HostProcess>,
) -> Result<Proof, String> {
    // The gate every takeover passes: a path that exists with uncommitted work, or that cannot be
    // told apart from "gone", is refused.
    // A holder whose recorded process exited hands its uncommitted changes and unpushed commits
    // over in place (SPEC-20261206-lane-restart-takeover REQ-8). A holder whose launcher exited
    // hands over its unpushed commits in place, which a lane never pushes, and still refuses an
    // uncommitted change: `card rescue` commits it first (SPEC-20261209-card-rescue-wip REQ-11,
    // REQ-12). An absent holder is judged the same way: nothing showed that its work ended, so no
    // uncommitted change is handed over (SPEC-20261214-gone-holder-handover D-4). The takeover of
    // `card take` keeps the strict gate.
    let handover = if exited.is_some() {
        worktree_gate_or_handover(project, Some(worktree))
    } else {
        worktree_gate_keeping_commits(project, Some(worktree))
    }
    .map_err(|e| e.replace("card conflict in ", ""))?;
    let path = Path::new(worktree);
    let gone = !path.try_exists().unwrap_or(true);
    let shape = match (gone, &handover) {
        (true, _) => "gone",
        (false, Some(_)) => "handed over",
        (false, None) => "clean",
    };
    let mut handed = None;
    if !gone {
        if handover.is_some() {
            // Work on another branch is not the card's work as the reservation names it.
            on_reserved_branch(path, cur.branch.as_deref())?;
        }
        // A live lease makes a missed draft cost more than an expired one does, so the early
        // path also counts what the takeover gate leaves out (REQ-3): a stash entry, the
        // reserved branch and an ignored draft. A handover keeps its unpushed commits.
        remaining_work(project, path, cur.branch.as_deref(), handover.is_some())?;
        // The absent proof counts a stash of the reserved branch even when HEAD has left it
        // (SPEC-20261214-gone-holder-handover REQ-3).
        if let (None, Some(own)) = (name, cur.branch.as_deref().filter(|b| !b.is_empty())) {
            let held = stash_entries(path, own)?;
            if held > 0 {
                return Err(format!(
                    "the worktree holds {held} stash entr(ies) of the reserved branch {own}, which \
                     a release would orphan"
                ));
            }
        }
        let here = processes_in(path)?;
        if here > 0 {
            return Err(format!(
                "{here} running process(es) have the worktree as their working folder"
            ));
        }
        handed = handover.as_ref().map(|h| {
            json!({
                "worktree": worktree,
                "branch": cur.branch,
                "uncommitted": h.uncommitted,
                "unpushed": h.unpushed,
            })
        });
    }
    if let Some(host) = exited {
        let mut detail = json!({
            "liveness": "host-process-exited",
            "host_process": host.to_json(),
            "worktree": shape,
            "processes_in_worktree": 0,
        });
        if let Some(handed) = handed {
            detail["handover"] = handed;
        }
        return Ok(Proof {
            holder: cur.holder.clone(),
            text: format!(
                "early release: host process {} of the holder exited; worktree {shape}; no \
                 process in it",
                host.pid
            ),
            detail,
        });
    }
    let Some(name) = name else {
        let mut detail = json!({
            "liveness": "host-session-absent",
            "worktree": shape,
            "processes_in_worktree": 0,
        });
        if let Some(handed) = handed {
            detail["handover"] = handed;
        }
        return Ok(Proof {
            holder: cur.holder.clone(),
            text: format!(
                "early release: no host session record or registry entry shows the holder; \
                 worktree {shape}; no process in it"
            ),
            detail,
        });
    };
    let mut detail = json!({
        "liveness": "launcher-exited",
        "session_name": name,
        "live_file": true,
        "registry_lease_ended": true,
        "worktree": shape,
        "processes_in_worktree": 0,
    });
    // Commits that stay in the worktree are named, and the release marks the worktree and branch
    // as handed over (SPEC-20261209-card-rescue-wip REQ-11).
    if let Some(handed) = handed {
        detail["handover"] = handed;
    }
    Ok(Proof {
        holder: cur.holder.clone(),
        text: format!(
            "early reclaim: launcher exited (session {name}); worktree {shape}; no process in it"
        ),
        detail,
    })
}

/// Ignored entries of the worktree `root` that a tool rebuilds by itself, so one left behind is
/// no draft: the log folder, the runtime state folder (the one `root` uses now and the earlier
/// generation's; SPEC-20261122-test-defects-session-reclaim REQ-5), the cargo output folder and
/// a Python bytecode folder. Every other ignored entry is a file somebody chose to keep out of
/// git, so it counts as work. `entry` is a folder entry of `git status` (it ends with a slash)
/// or a single file below one; a folder name counts as a whole component, so `my__pycache__/`
/// and `src/target/` are not on the list. `state` is the worktree's [`state_prefix`].
fn is_regenerable_ignored(state: &str, entry: &str) -> bool {
    entry.starts_with(".moai/logs/")
        || entry.starts_with(state)
        || entry.starts_with(GO_RUNTIME_STATE)
        || entry.starts_with("target/")
        || entry.starts_with("__pycache__/")
        || entry.contains("/__pycache__/")
}

/// Whether the worktree `path` is on the branch the reservation names: a handover is only made
/// for work on that branch. `Err` names what is missing or could not be read.
pub(super) fn on_reserved_branch(path: &Path, reserved: Option<&str>) -> Result<(), String> {
    let Some(reserved) = reserved.filter(|b| !b.is_empty()) else {
        return Err(
            "the reservation records no branch, so the work in the worktree cannot be tied to \
             the card's branch"
                .to_string(),
        );
    };
    let head = super::dispatch::git_output(path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .ok_or_else(|| "git could not read the branch of the worktree".to_string())?;
    let head = head.trim();
    if head != reserved {
        let on = if head == "HEAD" { "no branch" } else { head };
        return Err(format!(
            "the worktree is not on the reserved branch {reserved} (it is on {on}); work on \
             another branch is never handed over"
        ));
    }
    Ok(())
}

/// How many stash entries of the clone of the worktree `path` were made on `branch`. `Err` when
/// git cannot read the list: unreadable is unproven, never "none".
fn stash_entries(path: &Path, branch: &str) -> Result<usize, String> {
    let list = super::dispatch::git_output(path, &["stash", "list", "--format=%gs"])
        .ok_or_else(|| "git could not read the stash list of the worktree".to_string())?;
    Ok(list
        .lines()
        .filter(|l| {
            l.strip_prefix("WIP on ")
                .or_else(|| l.strip_prefix("On "))
                .is_some_and(|rest| {
                    rest.strip_prefix(branch)
                        .is_some_and(|r| r.starts_with(':'))
                })
        })
        .count())
}

/// What the early reclaim counts as work beyond the takeover gate (REQ-3): a stash entry of the
/// worktree's own branch, unpushed commits on the branch the reservation names (HEAD's are the
/// gate's; every other local branch of the clone belongs to nobody here and is not counted), and
/// an ignored entry that is not on the regenerable list. A commit that is in the local
/// integration branch of an m-flow project is not unpushed (REQ-13). `Err` names the first one
/// found, or what could not be read: unreadable is unproven, never "none". With `keep_commits`
/// (a handover) the unpushed commits of the reserved branch stay where they are and are not
/// counted; the stash and the ignored entries still are.
fn remaining_work(
    project: &Path,
    path: &Path,
    reserved_branch: Option<&str>,
    keep_commits: bool,
) -> Result<(), String> {
    let unreadable = |what: &str| format!("git could not read {what} of the worktree");
    let git = |args: &[&str], what: &str| {
        super::dispatch::git_output(path, args).ok_or_else(|| unreadable(what))
    };
    // The file lists: names unquoted (`-z`) and a warning is unreadable, not "nothing there"
    // (REQ-9), with the line git wrote beside the refusal (REQ-18).
    let listed = |args: &[&str], what: &str| {
        super::dispatch::git_entries(path, args)
            .map_err(|why| format!("{}: {why}", unreadable(what)))
    };
    let state = state_prefix(path);
    let head = git(&["rev-parse", "--abbrev-ref", "HEAD"], "its branch")?;
    let head = head.trim();
    let branch = if head == "HEAD" { "(no branch)" } else { head };
    let stashes = stash_entries(path, branch)?;
    if stashes > 0 {
        return Err(format!(
            "the worktree holds {stashes} stash entr(ies) of branch {branch}, which a reclaim \
             would orphan"
        ));
    }
    // The reservation's own branch, when this clone has it: it may not be the one HEAD is on.
    if let Some(own) = reserved_branch.filter(|b| !b.is_empty() && !keep_commits) {
        let full = format!("refs/heads/{own}");
        if super::dispatch::git_output(path, &["rev-parse", "--verify", "--quiet", &full]).is_some()
        {
            let integration = super::dispatch::integration_ref(project, path);
            let ahead = super::dispatch::unpushed_commits(path, &full, integration.as_deref())
                .ok_or_else(|| unreadable("the reserved branch"))?;
            if ahead > 0 {
                return Err(format!(
                    "the reservation's branch {own} holds {ahead} unpushed commit(s), which a \
                     reclaim would orphan"
                ));
            }
        }
    }
    let ignored = listed(
        &["status", "--porcelain=v1", "-z", "--ignored=traditional"],
        "the ignored files",
    )?;
    for entry in ignored.iter().filter_map(|l| l.strip_prefix("!! ")) {
        if is_regenerable_ignored(&state, entry) {
            continue;
        }
        // git folds a folder that holds nothing but ignored files into one entry (`.moai/` when
        // only its log folder is ignored); look inside it, file by file, before calling it work.
        let draft = if entry.ends_with('/') {
            let files = listed(
                &[
                    "ls-files",
                    "-z",
                    "--others",
                    "--ignored",
                    "--exclude-standard",
                    "--",
                    entry,
                ],
                "the ignored files",
            )?;
            files
                .into_iter()
                .find(|f| !is_regenerable_ignored(&state, f))
        } else {
            Some(entry.to_string())
        };
        if let Some(draft) = draft {
            return Err(format!(
                "the worktree holds an ignored entry that may be a draft ({draft}), which a \
                 reclaim would orphan"
            ));
        }
    }
    Ok(())
}

/// How many running processes have `dir`, or a folder below it, as their working folder.
/// `Err` when the platform has no probe or the probe cannot answer: that is "unproven", never
/// "none". Only whole path components match, so `/w/tree-2` is not inside `/w/tree`.
pub fn processes_in(dir: &Path) -> Result<usize, String> {
    processes_in_with(dir, test_skips_unreadable())
}

/// [`processes_in`] with the choice made for a process of this user whose working folder cannot
/// be read on Linux: `false` (the product) makes the answer unproven, `true` skips it, as `lsof`
/// on macOS always does. Only a test chooses `true`, through [`test_skips_unreadable`].
fn processes_in_with(dir: &Path, skip_unreadable: bool) -> Result<usize, String> {
    let dir = std::fs::canonicalize(dir)
        .map_err(|e| format!("the worktree cannot be resolved for the process check: {e}"))?;
    let cwds = working_folders(skip_unreadable)?;
    Ok(cwds.iter().filter(|c| c.starts_with(&dir)).count())
}

/// Test seam (C-873): `MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE=1` makes a debug build skip a
/// process it cannot read instead of answering unproven, so a runner's own helper process (a
/// hosted Linux runner has one of this user's that `/proc` refuses) does not decide a fixture's
/// answer. A build without debug assertions never reads the variable, so the product's rule
/// (an unreadable process of this user is unproven, never none) is the same everywhere. A test
/// that calls this library inside its own process asks the same for its own thread with
/// [`skip_unreadable_in_this_thread`], which changes no process-wide state.
fn test_skips_unreadable() -> bool {
    #[cfg(debug_assertions)]
    {
        SKIP_UNREADABLE_HERE.with(std::cell::Cell::get)
            || std::env::var("MOAI_TEST_PROCESS_CHECK_SKIP_UNREADABLE").as_deref() == Ok("1")
    }
    #[cfg(not(debug_assertions))]
    {
        false
    }
}

#[cfg(debug_assertions)]
thread_local! {
    static SKIP_UNREADABLE_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Test seam (C-873): the process check run on the calling thread skips a process it cannot
/// read, as the environment variable above does for a child. Only a build with debug assertions
/// reacts; elsewhere the call does nothing.
#[doc(hidden)]
pub fn skip_unreadable_in_this_thread() {
    #[cfg(debug_assertions)]
    SKIP_UNREADABLE_HERE.with(|here| here.set(true));
}

/// One `/proc/<pid>/cwd` read of a process of this user: its folder, `None` when it is gone or
/// (with `skip_unreadable`, test only) cannot be read, else the unproven answer.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn cwd_of_process(
    read: std::io::Result<std::path::PathBuf>,
    pid: &str,
    skip_unreadable: bool,
) -> Result<Option<std::path::PathBuf>, String> {
    match read {
        Ok(p) => Ok(Some(p)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) if skip_unreadable => Ok(None),
        Err(e) => Err(format!(
            "the process check cannot read the working folder of process {pid}: {e}"
        )),
    }
}

/// How long the process check waits for `lsof`: a wedged `lsof` (it can stall on a hung network
/// mount) must make the answer "unproven", never hang `card reclaim`.
#[cfg(target_os = "macos")]
const LSOF_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The standard output of `cmd`, or `Err` when it cannot start or has not ended within `limit`
/// (it is killed then). The output is read on a thread of its own so a long answer never fills
/// the pipe and looks like a hang; the exit code is not looked at, as `lsof`'s is no answer.
/// The macOS process probe and the command-line lookup of `card adopt` call it.
#[cfg(unix)]
pub(super) fn stdout_within(
    mut cmd: std::process::Command,
    limit: std::time::Duration,
) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = child.stdout.take().ok_or("no output pipe")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    });
    let deadline = std::time::Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(format!("it did not end within {} s", limit.as_secs_f32()));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    reader
        .join()
        .map_err(|_| "its output could not be read".to_string())
}

/// The working folder of every process this user can see.
#[cfg(target_os = "macos")]
fn working_folders(_skip_unreadable: bool) -> Result<Vec<std::path::PathBuf>, String> {
    // `lsof` has a fixed home on macOS; a child without a PATH must still find it.
    let mut cmd = std::process::Command::new("/usr/sbin/lsof");
    cmd.args(["-a", "-d", "cwd", "-Fn"]);
    let stdout = stdout_within(cmd, LSOF_LIMIT)
        .map_err(|e| format!("the process check could not run lsof: {e}"))?;
    let text = String::from_utf8_lossy(&stdout);
    // `-Fn` prints one `n<path>` line for every cwd it could read; a process it may not read
    // (another user's) is skipped by lsof itself and makes it exit 1, so the exit code alone
    // is no answer. An empty answer cannot be right: this very process has a folder.
    let folders: Vec<std::path::PathBuf> = text
        .lines()
        .filter_map(|l| l.strip_prefix('n'))
        .map(std::path::PathBuf::from)
        .collect();
    if folders.is_empty() {
        return Err("the process check got no answer from lsof".to_string());
    }
    Ok(folders)
}

/// The working folder of every process of this user, read from `/proc`. A process of another
/// user cannot hold an agent's worktree and may not be readable; one of this user that cannot
/// be read makes the answer unproven.
#[cfg(target_os = "linux")]
fn working_folders(skip_unreadable: bool) -> Result<Vec<std::path::PathBuf>, String> {
    use std::os::unix::fs::MetadataExt;
    let me = std::fs::metadata("/proc/self")
        .map_err(|e| format!("the process check cannot read /proc: {e}"))?
        .uid();
    let mut folders = Vec::new();
    for entry in std::fs::read_dir("/proc")
        .map_err(|e| format!("the process check cannot read /proc: {e}"))?
        .flatten()
    {
        let name = entry.file_name();
        if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue; // the process ended while the list was read
        };
        if meta.uid() != me {
            continue;
        }
        let read = std::fs::read_link(entry.path().join("cwd"));
        if let Some(p) = cwd_of_process(read, &name.to_string_lossy(), skip_unreadable)? {
            folders.push(p);
        }
    }
    Ok(folders)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn working_folders(_skip_unreadable: bool) -> Result<Vec<std::path::PathBuf>, String> {
    Err("this platform has no process check, so no early reclaim".to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    fn sleeper(dir: &Path) -> Child {
        Command::new("sleep")
            .arg("30")
            .current_dir(dir)
            .stdin(Stdio::null())
            .spawn()
            .expect("start sleep")
    }

    /// AC-4 (REQ-4): a process inside the folder is counted, one in a subfolder too, and a
    /// sibling whose name only starts like the folder is not.
    #[test]
    fn processes_in_counts_whole_components_only() {
        let base = tempfile::tempdir().unwrap();
        let tree = base.path().join("tree");
        let sub = tree.join("sub");
        let sibling = base.path().join("tree-2");
        for d in [&sub, &sibling] {
            std::fs::create_dir_all(d).unwrap();
        }
        assert_eq!(
            processes_in_with(&tree, true).unwrap(),
            0,
            "nobody is in it yet"
        );
        let mut in_sibling = sleeper(&sibling);
        assert_eq!(
            processes_in_with(&tree, true).unwrap(),
            0,
            "a name that only starts alike is not inside"
        );
        let mut in_tree = sleeper(&tree);
        let mut in_sub = sleeper(&sub);
        assert_eq!(
            processes_in_with(&tree, true).unwrap(),
            2,
            "the folder and a folder below it count"
        );
        for c in [&mut in_tree, &mut in_sub, &mut in_sibling] {
            let _ = c.kill();
            let _ = c.wait();
        }
        assert_eq!(processes_in_with(&tree, true).unwrap(), 0, "after they end");
    }

    /// N3 of the audit (REQ-4): a command that does not end within the limit is killed and the
    /// answer is an error (unproven), a command that ends in time gives its whole output, even
    /// when it is longer than a pipe holds.
    #[test]
    fn stdout_within_kills_a_command_that_overruns() {
        use std::time::{Duration, Instant};
        let started = Instant::now();
        let mut slow = Command::new("sleep");
        slow.arg("30");
        let err = stdout_within(slow, Duration::from_millis(300)).unwrap_err();
        assert!(err.contains("did not end within"), "{err}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the command was not stopped at the limit"
        );
        let mut echo = Command::new("echo");
        echo.arg("hi");
        assert_eq!(
            stdout_within(echo, Duration::from_secs(20)).unwrap(),
            b"hi\n"
        );
        let mut long = Command::new("head");
        long.args(["-c", "300000", "/dev/zero"]);
        assert_eq!(
            stdout_within(long, Duration::from_secs(20)).unwrap().len(),
            300_000,
            "a long answer filled the pipe"
        );
        let missing = Command::new("/nonexistent/moai-probe");
        assert!(stdout_within(missing, Duration::from_secs(1)).is_err());
    }

    /// REQ-3: only the named regenerable entries are not drafts; the runtime state folder of the
    /// worktree and of the earlier generation joined them (SPEC-20261122-test-defects-session-
    /// reclaim REQ-5, REQ-6). The folder name the worktree uses comes from its own state root.
    #[test]
    fn only_listed_ignored_entries_are_regenerable() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = crate::state_root::rel(root, "state");
        let go = format!("{}/state", crate::state_root::MOAI_DIR);
        let regenerable = |entry: &str| is_regenerable_ignored(&super::state_prefix(root), entry);
        for ok in [
            ".moai/logs/".to_string(),
            "target/".to_string(),
            "tests/__pycache__/".to_string(),
            "__pycache__/".to_string(),
            ".moai/logs/a.log".to_string(),
            "target/debug/moai".to_string(),
            "tools/__pycache__/x.pyc".to_string(),
            format!("{state}/"),
            format!("{state}/github/counts.json"),
            format!("{go}/"),
            format!("{go}/earlier.json"),
        ] {
            assert!(regenerable(&ok), "{ok}");
        }
        for work in [
            "scratch/".to_string(),
            "draft.md".to_string(),
            "target".to_string(),
            ".moai/".to_string(),
            ".moai/other.txt".to_string(),
            ".moai/logs".to_string(),
            "src/target/".to_string(),
            "my__pycache__/".to_string(),
            "notes/__pycache__".to_string(),
            state.clone(),
            format!("{state}man/x.json"),
            format!("sub/{state}/x.json"),
        ] {
            assert!(!regenerable(&work), "{work}");
        }
    }

    /// C-873: a process of this user that `/proc` refuses is unproven for the product and skipped
    /// only when a test asks; a process that is gone is no process either way.
    #[test]
    fn an_unreadable_working_folder_is_unproven_unless_a_test_skips_it() {
        use std::io::{Error, ErrorKind};
        use std::path::PathBuf;
        let denied = || Err(Error::from(ErrorKind::PermissionDenied));
        let gone = || Err(Error::from(ErrorKind::NotFound));
        let seen = || Ok(PathBuf::from("/w/tree"));
        let unproven = cwd_of_process(denied(), "1112", false).unwrap_err();
        assert!(
            unproven.contains("cannot read the working folder of process 1112"),
            "{unproven}"
        );
        assert_eq!(cwd_of_process(denied(), "1112", true), Ok(None));
        assert_eq!(cwd_of_process(gone(), "7", false), Ok(None));
        assert_eq!(cwd_of_process(gone(), "7", true), Ok(None));
        assert_eq!(
            cwd_of_process(seen(), "9", false),
            Ok(Some(PathBuf::from("/w/tree")))
        );
    }

    #[test]
    fn processes_in_a_missing_folder_is_unproven_not_zero() {
        let base = tempfile::tempdir().unwrap();
        let gone = base.path().join("gone");
        assert!(
            processes_in(&gone).is_err(),
            "a folder that cannot be resolved gives no answer"
        );
    }
}

#[cfg(test)]
mod cache_tests {
    use super::is_tool_cache_entry;

    /// SPEC-20261122-test-defects-session-reclaim REQ-3, REQ-4: every untracked file under the
    /// runtime state folder is tool state, in the folder the worktree uses now and in the earlier
    /// generation's; a changed tracked file, a file beside the folder, a name that only starts
    /// like it and a path below another folder are work. The folder name the worktree uses
    /// comes from its own state root, here a worktree with no marker.
    #[test]
    fn only_an_untracked_state_folder_file_is_a_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let state = crate::state_root::rel(root, "state");
        let is = |line: &str| is_tool_cache_entry(&super::state_prefix(root), line);
        assert!(is(&format!("?? {state}/github/counts.json")));
        assert!(is(&format!("?? {state}/github/other.json")));
        assert!(is(&format!("?? {state}/deep/er/inner.txt")));
        assert!(is("?? .moai/state/github/counts.json"));
        assert!(is("?? .moai/state/earlier.json"));
        // A changed tracked file of the same name is work.
        assert!(!is(&format!(" M {state}/github/counts.json")));
        assert!(!is(&format!("A  {state}/github/counts.json")));
        // A file beside the folder, a name that only starts alike, a path below another
        // folder and a line that is empty are work.
        assert!(!is(&format!(
            "?? {}/other.json",
            crate::state_root::dir(root)
        )));
        assert!(!is(&format!("?? {state}man/x.json")));
        assert!(!is(&format!("?? sub/{state}/github/counts.json")));
        assert!(!is(""));
    }

    /// SPEC-20261218-target-output-clean AC-1 (REQ-1, REQ-2): an untracked file under the root
    /// `target/` is the tool's own output; a changed tracked file there, a file outside it, a
    /// name that only starts like it and a `target/` below another folder are work.
    #[test]
    fn an_untracked_target_file_is_a_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let is = |line: &str| is_tool_cache_entry(&super::state_prefix(root), line);
        assert!(is("?? target/check-affected-abc123def456/summary.txt"));
        assert!(is("?? target/land-batch/x.log"));
        assert!(!is(" M target/x"));
        assert!(!is("A  target/x"));
        assert!(!is("?? src/a.rs"));
        assert!(!is("?? target-x/a"));
        assert!(!is("?? sub/target/a"));
        assert!(!is("?? target"));
    }

    /// AC-4 (REQ-3): in a worktree on the earlier project layout the current state folder is that
    /// layout's, so the rule for the current folder and the rule for the earlier generation's
    /// folder are two different prefixes and each decides on its own. The layout is built
    /// through the resolver's constant for the earlier project folder (D-4).
    #[test]
    fn an_old_layout_runtime_state_folder_is_not_work() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let earlier = root.join(".moai-cli");
        std::fs::create_dir_all(&earlier).unwrap();
        std::fs::write(earlier.join("project.yaml"), "schema_version: 2\n").unwrap();
        let state = crate::state_root::rel(root, "state");
        assert_eq!(
            state,
            format!("{}/state", crate::state_root::EARLIER_PROJECT_DIR),
            "the resolver picks the earlier layout"
        );
        let go = format!("{}/state", crate::state_root::MOAI_DIR);
        assert_ne!(state, go);
        let is = |line: &str| is_tool_cache_entry(&super::state_prefix(root), line);
        assert!(is(&format!("?? {state}/github/counts.json")));
        assert!(is(&format!("?? {go}/github/counts.json")));
        assert!(!is(&format!(
            "?? {}/other.json",
            crate::state_root::EARLIER_PROJECT_DIR
        )));
        // The ignored-entry rule takes the same two folders, and each on its own (REQ-5).
        let regenerable =
            |entry: &str| super::is_regenerable_ignored(&super::state_prefix(root), entry);
        assert!(regenerable(&format!("{state}/")));
        assert!(regenerable(&format!("{state}/github/counts.json")));
        assert!(regenerable(&format!("{go}/earlier.json")));
        assert!(!regenerable(&format!(
            "{}/other.json",
            crate::PROJECT_STATE_DIR
        )));
    }
}
