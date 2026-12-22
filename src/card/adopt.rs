//! `moai card adopt` (SPEC-20261123-lane-continues-card): after a `/clear` or a restart the same
//! lane — the same registered name, the same git worktree, a new host session id — takes its own
//! card over at the next generation, with no wait for the lease and none of the proofs of an
//! early reclaim.
//!
//! The proofs are read before anything is written (REQ-10). The same lane is shown by the session
//! registry (the running session's entry lists the holder session in `previous_sessions`), or
//! else by the host process of the running session (SPEC-20261214-gone-holder-handover REQ-7): it
//! is the process recorded for the holder, or its command line resumes the holder
//! (`not_same_lane` when neither holds). The process proof also asks that no host record shows the
//! holder running. Either way no entry still names the holder (`holder_registered`), and the
//! worktree the reservation records is the one of the running folder (`other_worktree`); by the
//! registry proof the entry records a worktree, which may be another one. The card's state, the
//! worktree's changes and processes and the `.live` lock are never read (REQ-12): the same lane
//! in the same tree is the one who has the work, and the write fence stops a mistaken adoption
//! from writing. The write is one ledger transaction (`ledger::adopt`) that re-checks the holder
//! the proofs were read for.

use super::command::open_for_write;
use super::dispatch::{reservation_json, DEFAULT_LEASE_SECS};
use super::early_reclaim;
use super::input::{self, CardRef};
use crate::host_wake::{host_config_dir, host_process_of_session, HostProcess};
use crate::lane_registry::{self, SessionEntry};
use crate::ledger::adopt::{self as ledger_adopt, AdoptProof};
use crate::ledger::reservation::{self, ReclaimError};
use crate::ledger::{self};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// What `card adopt` was given.
pub struct AdoptRequest<'a> {
    /// The new holder: this session's own id.
    pub to_holder: &'a str,
    /// The generation the caller saw as the card's current one.
    pub generation: i64,
    /// Lease of the new reservation in seconds (default [`DEFAULT_LEASE_SECS`]).
    pub lease_secs: Option<i64>,
    /// The running folder, whose git worktree is the one the lane continues in.
    pub running_dir: &'a Path,
}

/// A refusal that names the proof that failed. The `conflict in` wording keeps
/// `contract::classify` honest: it is a `conflict`.
fn refuse(code: &str, why: impl std::fmt::Display) -> String {
    format!("card conflict in {code}: {why}")
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `card adopt C-n --generation G`: see the module text. A card that cannot be taken over for
/// its state is refused with the answer `card reclaim` gives for the same state; every refusal
/// writes nothing.
pub fn adopt(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &AdoptRequest<'_>,
) -> Result<Value> {
    let card_id =
        match input::parse_ref(reference).map_err(|e| format!("card adopt refused: {e}"))? {
            CardRef::Id(n) => n,
            CardRef::SourceNumber(_) => {
                return Err(
                    "card adopt refused: name the card by its C-number (`card show #N` finds it)"
                        .to_string(),
                )
            }
        };
    // The state first, on a connection that cannot write: the holder and worktree the proofs
    // are read for come from the reservation as it is now.
    let id = crate::ledger::command::project_id_of(project)
        .map_err(|e| format!("card adopt refused: {e}"))?;
    let (old, recorded) = match ledger::open_read_only(home, &id) {
        Ok(ro) => {
            let old = ledger_adopt::peek(ro.conn(), card_id, req.generation)
                .map_err(|e| e.to_string())?;
            let recorded =
                reservation::host_process_of(ro.conn(), card_id, req.generation, &old.holder);
            (old, recorded)
        }
        Err(_) => {
            // The ledger's own refusal (absent, foreign, newer) is the answer.
            open_for_write(project, home)?;
            return Err("card adopt refused: the ledger cannot be read".to_string());
        }
    };
    let holder = old.holder.clone();

    let proofs = Proofs::read(
        project,
        req,
        &holder,
        old.worktree.as_deref(),
        recorded.as_ref(),
    )?;

    let (id, mut ledger) = open_for_write(project, home)?;
    let lease_secs = req.lease_secs.unwrap_or(DEFAULT_LEASE_SECS);
    let adopted = ledger_adopt::adopt(
        &mut ledger,
        card_id,
        req.to_holder,
        req.generation,
        lease_secs,
        &AdoptProof {
            holder: &holder,
            lane: &proofs.lane,
            worktree: &proofs.worktree,
            previous_sessions: &proofs.previous_sessions,
            proof: proofs.proof,
        },
    )
    .map_err(|e| match e {
        ReclaimError::HolderChanged { proven, current } => refuse(
            "holder_changed",
            format!(
                "the proofs were read while session {proven} held the card, but session \
                 {current} holds it now"
            ),
        ),
        other => other.to_string(),
    })?;
    Ok(json!({
        "action": "adopt", "project_id": id,
        "reservation": reservation_json(&adopted.reservation),
        "previous": reservation_json(&adopted.previous),
        "lane": proofs.lane, "worktree": proofs.worktree,
        "previous_sessions": proofs.previous_sessions,
        "state": adopted.card_state,
        "events": 1, "writes": true,
    }))
}

/// The proof word of the session registry: this session's entry lists the holder.
const BY_REGISTRY: &str = "previous-sessions";

/// What the proofs found: the lane's name, the canonical worktree, the ids the entry lists and
/// which proof showed the same lane (the `proof` of the event).
struct Proofs {
    lane: String,
    worktree: String,
    previous_sessions: Vec<String>,
    proof: &'static str,
}

/// The registry proof (REQ-5): this session's entry, with a live lease, lists the holder among
/// its previous sessions. `Err` names what is missing.
fn listed_by(mine: Option<&SessionEntry>, holder: &str, now: i64) -> Result<()> {
    let Some(mine) = mine else {
        return Err("this session has no entry in the session registry; run \
                    `session-register --continue` for the lane first"
            .to_string());
    };
    if mine.lease_until <= now {
        return Err(format!(
            "the registry entry `{}` of this session has ended its lease; run \
             `session-register --continue` again",
            mine.name
        ));
    }
    if !mine.previous_sessions.iter().any(|s| s == holder) {
        return Err(format!(
            "the registry entry `{}` of this session does not list the holder session of the \
             card among its previous sessions",
            mine.name
        ));
    }
    Ok(())
}

/// How long the command-line lookup waits for `ps`: one that does not answer proves nothing.
#[cfg(unix)]
const PS_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The command line of process `pid`, as `ps` shows it, within [`PS_LIMIT`].
#[cfg(unix)]
fn command_line(pid: u32) -> Result<String> {
    let mut cmd = std::process::Command::new("ps");
    cmd.args(["-ww", "-p", &pid.to_string(), "-o", "command="]);
    let out = early_reclaim::stdout_within(cmd, PS_LIMIT)?;
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// A platform without `ps` shows no command line.
#[cfg(not(unix))]
fn command_line(_pid: u32) -> Result<String> {
    Err("this platform has no command-line lookup".to_string())
}

/// Whether `command_line` was started to resume the session `holder`: `--resume <holder>`,
/// `--resume=<holder>` or `-r <holder>`, each id compared whole.
fn resumes(command_line: &str, holder: &str) -> bool {
    let mut words = command_line.split_whitespace().peekable();
    while let Some(word) = words.next() {
        let named = match word {
            "--resume" | "-r" => words.peek().copied(),
            _ => word.strip_prefix("--resume="),
        };
        if named == Some(holder) {
            return true;
        }
    }
    false
}

/// The process proof (SPEC-20261214-gone-holder-handover REQ-7): the host process of the session
/// `caller` is the one recorded for the holder (pid and start), or was started to resume the
/// holder. `Ok` names which; `Err` what is missing.
fn same_process(
    caller: &str,
    holder: &str,
    recorded: Option<&HostProcess>,
) -> Result<&'static str> {
    let own = host_process_of_session(&host_config_dir(), caller)
        .ok_or("no host record of this session names a running process")?;
    if recorded == Some(&own) {
        return Ok("host-process");
    }
    let line = command_line(own.pid)
        .map_err(|e| format!("the command line of this session's process cannot be read: {e}"))?;
    if !resumes(&line, holder) {
        return Err(
            "its process is not the one recorded for the holder and its command line does not \
             resume the holder"
                .to_string(),
        );
    }
    Ok("resume-argument")
}

impl Proofs {
    /// The same lane, then the holder gone, then the worktree; each is read only.
    fn read(
        project: &Path,
        req: &AdoptRequest<'_>,
        holder: &str,
        reserved_worktree: Option<&str>,
        recorded: Option<&HostProcess>,
    ) -> Result<Proofs> {
        let entries = lane_registry::session_entries(project).map_err(|why| {
            refuse(
                "not_same_lane",
                format!("the session registry cannot be read: {why}"),
            )
        })?;
        let now = now_secs();
        let mine: Option<&SessionEntry> = entries
            .iter()
            .filter(|e| e.session.as_deref() == Some(req.to_holder))
            .max_by_key(|e| e.lease_until);
        let proof = match listed_by(mine, holder, now) {
            Ok(()) => BY_REGISTRY,
            Err(unlisted) => same_process(req.to_holder, holder, recorded).map_err(|why| {
                refuse(
                    "not_same_lane",
                    format!("{unlisted}; nor does the host process show the same lane: {why}"),
                )
            })?,
        };
        // The process proof alone says nothing about where the holder is now (REQ-8).
        if proof != BY_REGISTRY {
            early_reclaim::holder_not_running(&host_config_dir(), holder)
                .map_err(|why| refuse("holder_registered", why))?;
        }
        // REQ-6: nothing still registers the holder, under any lane name or lease state.
        if let Some(other) = entries
            .iter()
            .find(|e| e.session.as_deref() == Some(holder))
        {
            return Err(refuse(
                "holder_registered",
                format!(
                    "the lane `{}` still registers the holder session of the card; the holder \
                     is not gone",
                    other.name
                ),
            ));
        }
        // REQ-7: the reservation and the running folder name one worktree; the registry proof
        // also asks that the entry records one.
        let Some(reserved) = reserved_worktree.filter(|w| !w.is_empty()) else {
            return Err(refuse(
                "other_worktree",
                "the reservation records no worktree",
            ));
        };
        let Some(running) = lane_registry::worktree_of(req.running_dir) else {
            return Err(refuse(
                "other_worktree",
                "the running folder is not inside a git worktree",
            ));
        };
        if let Some(mine) = mine.filter(|m| proof == BY_REGISTRY && m.worktree.is_none()) {
            return Err(refuse(
                "other_worktree",
                format!("the registry entry `{}` records no worktree", mine.name),
            ));
        }
        // The recorded path is resolved and compared with the running one through the one
        // path comparison (SPEC-20261221-adopt-windows-path REQ-3, REQ-4).
        let same = lane_registry::resolves_to(reserved, &running).map_err(|e| {
            refuse(
                "other_worktree",
                format!("the worktree the reservation records cannot be resolved: {e}"),
            )
        })?;
        if !same {
            return Err(refuse(
                "other_worktree",
                "the reservation records another worktree than the running one",
            ));
        }
        // A resumed session may have no entry of its own: its session id names it then.
        Ok(Proofs {
            lane: mine.map_or_else(|| req.to_holder.to_string(), |m| m.name.clone()),
            worktree: running,
            previous_sessions: mine
                .map(|m| m.previous_sessions.clone())
                .unwrap_or_default(),
            proof,
        })
    }
}
