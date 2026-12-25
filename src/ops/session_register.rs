//! `session-register` (#2592 S-C): the lane name registry; the logic is
//! `moai_cli::lane_registry`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use moai_cli::host_wake::{named_records_of, record_state, ProcessState};

/// Register this session's lane name
///
/// Register this session's lane name in the clone's registry (one entry file per session under
/// `<clone common dir>/.moai-cli/sessions/`, named by the host session id, or `<name>.json` for
/// a session without a usable id) before claiming (#2592 S-C). A name another instance holds
/// under a live lease is refused (`conflict`); the first call returns a fresh `instance`, and
/// later calls with `--instance` renew the lease. `--release` frees the name before the
/// session is cleared. Without `--continue`, a registration that would drop the id of a session
/// that still holds a card in an existing worktree is refused, also when the card ledger cannot
/// be read. `--show` reads the holder without writing and may leave PROJECT out (the
/// clone of the current folder is read; #3015 C3); the leader then releases
/// that instance with `--release --by leader` (#2902 O3a). `--mode leader|agent` records the
/// session's mode for the statusline tag (#2928).
#[derive(clap::Args)]
pub struct Args {
    /// Any checkout of the repository (the primary one or a worktree). Only `--show` may leave
    /// it out: it then reads the clone of the current folder.
    project: Option<PathBuf>,
    /// The lane's name, as in its claim comments (`agent-8`). Required unless `--liveness-of`
    /// is given (the lookup answers a session id and needs no name).
    #[arg(long)]
    name: Option<String>,
    /// A holder session id to answer liveness for (read-only, BOARD 03 (가),
    /// SPEC-20261120-launcher-liveness REQ-2): `alive` (the name's `.live` lock is held),
    /// `launcher-exited` (the lock is free) or `unknown` (no entry names the id, or the lock
    /// cannot be probed). A leader entry with no `.live` lock file is `alive` while its lease
    /// runs (evidence basis `registry_lease`). Writes nothing. Reads the clone of the current
    /// folder unless PROJECT is given, exactly as `--show` does.
    #[arg(long, conflicts_with_all = ["instance", "release", "show", "mode", "name"])]
    liveness_of: Option<String>,
    /// Read-only (SPEC-20261125-session-names-project-prefix REQ-7, REQ-8): whether the session
    /// name NAME is a lane of this clone's registry, the check a leader runs before it sends a
    /// message. `lane` when the name's `.live` lock is held (`basis` `live_lock`) or its entry has
    /// a running lease (`registry_lease`); `not_lane` with the reason in every other case. A
    /// `lane` answer also carries `host_session`: `listed` when the host's session folder lists a
    /// running process of the session the entry records, `absent` (with a one-line `hint`, also
    /// printed) when it lists none, `unknown` when that cannot be told. Writes nothing and makes
    /// no folder; reads the clone of the current folder unless PROJECT is given.
    #[arg(long, value_name = "NAME", conflicts_with_all = ["instance", "release", "show", "mode", "name", "liveness_of", "continue_session", "names"])]
    lane_check: Option<String>,
    /// Read-only (REQ-12): print the project name the launcher uses, the leader session name and
    /// the agent name prefix of this project (`<project name>-leader`, `<project name>-agent-`).
    /// An error outside a git repository. Reads the clone of the current folder unless PROJECT
    /// is given.
    #[arg(long, conflicts_with_all = ["instance", "release", "show", "mode", "name", "liveness_of", "continue_session"])]
    names: bool,
    /// Read-only (C-314): list every entry of this clone's registry (name, `held` or `ended`,
    /// lease end, mode, host session, whether a launcher holds the name's lock) without a name;
    /// the `instance` of an entry is not printed, `--show` gives it for one name. Writes nothing
    /// and makes no folder; reads the clone of the current folder unless PROJECT is given.
    #[arg(long, conflicts_with_all = ["instance", "release", "show", "mode", "name", "liveness_of", "lane_check", "names", "continue_session"])]
    list: bool,
    /// The `instance` a previous registration of this session returned; absent on the first.
    #[arg(long)]
    instance: Option<String>,
    /// Lease length in seconds, 60 to 86400 (default 14400, four hours).
    #[arg(long, default_value_t = moai_cli::lane_registry::DEFAULT_LEASE_SECS)]
    lease_secs: u64,
    /// Free the name held by `--instance` instead of registering it.
    #[arg(long, requires = "instance")]
    release: bool,
    /// Who releases for the lane: only `leader`, with the instance `--show` printed.
    #[arg(long, requires = "release", value_parser = ["leader"])]
    by: Option<String>,
    /// Print the current holder's `instance`, lease end and host `session` (when it has one), or
    /// `free`; writes nothing.
    #[arg(long, conflicts_with_all = ["instance", "release"])]
    show: bool,
    /// The session's mode, `leader` or `agent`, kept in the entry for the statusline (#2928);
    /// stored only when given, so pass it again with every renewal. `leader` is the coordination
    /// window: it needs the host session id (refused without), is refused while another leader
    /// entry holds a live lease, and is renewed only from the session it names.
    #[arg(long, conflicts_with_all = ["show", "release"], value_parser = moai_cli::lane_registry::MODES.to_vec())]
    mode: Option<String>,
    /// After a `/clear` or a restart: take over the entry of this name when it names another
    /// host session in the same git worktree, or in a worktree that a held card of that session
    /// or of a previous one records — or, when the entry's lease has ended and its mode is
    /// `agent`, from any worktree of this clone (SPEC-20261217-session-registry-cleanup REQ-9;
    /// a `leader` entry keeps the worktree condition even when ended, its name carrying the
    /// `--by leader` authority, REQ-11). A `leader` entry whose lease has not ended is refused
    /// (SPEC-20261218-continue-keeps-mode REQ-1), and a live `agent` entry whose recorded host
    /// session is gone (`--lane-check` says `host_session: absent`) is taken over from any
    /// worktree (REQ-4); a host session that is present or unreadable keeps the worktree
    /// condition (REQ-5). The resumed entry keeps its mode (REQ-10, REQ-2), and a `--mode` that
    /// differs from it is refused (REQ-3). The entry
    /// then lists the replaced session id first
    /// in `previous_sessions` and gets a fresh `instance` (`continued`); `card adopt` reads that
    /// list. Refused, with the missing proof named and the entry left as it was, when the entry
    /// names no session, the running worktree is neither the entry's nor such a card's, or this
    /// session has no host id or runs outside a git worktree. With no entry it is an ordinary
    /// registration.
    #[arg(long = "continue", conflicts_with_all = ["instance", "release", "show", "liveness_of"])]
    continue_session: bool,
    /// Wait until the host's session record of this session carries an `agent-` name, then
    /// register that name in mode `agent` as an ordinary registration does
    /// (SPEC-20261223-lane-rename-follow). Answers `no_rename` and writes nothing when the wait
    /// time ends (`reason: timeout`) or no record of this session with a running process is left
    /// (`reason: session_gone`). Refused without a host session id.
    #[arg(long, conflicts_with_all = ["instance", "release", "show", "mode", "name", "liveness_of", "lane_check", "names", "list", "continue_session"])]
    await_rename: bool,
    /// Seconds `--await-rename` waits, 1 to 86400.
    #[arg(long, requires = "await_rename", default_value_t = 14_400, value_parser = clap::value_parser!(u64).range(1..=86_400))]
    wait_secs: u64,
    /// `YYYY-MM-DDTHH:MM:SSZ` to judge leases against; the system clock when absent.
    #[arg(long)]
    now: Option<String>,
}

pub const OPERATION: &str = "session.register";

/// How often `--await-rename` reads the host's session records.
const RECORD_EVERY: Duration = Duration::from_secs(1);
/// Every how many reads it asks whether the recorded processes still run.
const PROBE_EVERY: u64 = 5;
/// How many answers in a row that the session is gone end the wait; one read can fall on a
/// record the host is rewriting.
const GONE_AFTER: u32 = 3;

/// How a wait for the new name ends.
enum Waited {
    Named(String),
    TimedOut,
    SessionGone,
}

/// Reads the host's records of `session` until one of a process that has not exited carries an
/// `agent-` registry name. A folder that cannot be read and a process that cannot be probed are
/// no sign that the session is gone.
fn wait_for_lane_name(config_dir: &Path, session: &str, wait: Duration) -> Waited {
    let started = Instant::now();
    let (mut missing, mut exited) = (0u32, 0u32);
    for tick in 0u64.. {
        match named_records_of(config_dir, session) {
            Err(_) => (missing, exited) = (0, 0),
            Ok(records) if records.is_empty() => missing += 1,
            Ok(records) => {
                missing = 0;
                // The record of an earlier process of this session keeps its old name.
                let renamed = records.iter().rev().find_map(|r| {
                    let name = r.name.as_deref()?;
                    (name.starts_with("agent-")
                        && moai_cli::lane_registry::valid_name(name)
                        && record_state(&r.record) != ProcessState::Exited)
                        .then(|| name.to_string())
                });
                if let Some(name) = renamed {
                    return Waited::Named(name);
                }
                if tick.is_multiple_of(PROBE_EVERY) {
                    let all_exited = records
                        .iter()
                        .all(|r| record_state(&r.record) == ProcessState::Exited);
                    exited = if all_exited { exited + 1 } else { 0 };
                }
            }
        }
        if missing >= GONE_AFTER || exited >= GONE_AFTER {
            return Waited::SessionGone;
        }
        let left = wait.saturating_sub(started.elapsed());
        if left.is_zero() {
            break;
        }
        std::thread::sleep(left.min(RECORD_EVERY));
    }
    Waited::TimedOut
}

/// SPEC-20261223-lane-rename-follow REQ-1 to REQ-5: `/rename` gives the model no turn, so this
/// waiting command registers the new name itself. Nothing is written before the name appears.
fn await_rename(args: Args) -> Result<serde_json::Value, String> {
    use moai_cli::lane_registry::{MAX_LEASE_SECS, MIN_LEASE_SECS};
    let project = args
        .project
        .ok_or("PROJECT is required with --await-rename")?;
    let resolved = moai_cli::session_current::resolve(|name| std::env::var(name).ok());
    let session = resolved["source_session_id"].as_str().ok_or(
        "session-register --await-rename refused: there is no host session id, so no record of this session can be found",
    )?;
    // Both are refused now rather than after the wait.
    moai_cli::lane_registry::registry_dir(&project)?;
    if !(MIN_LEASE_SECS..=MAX_LEASE_SECS).contains(&args.lease_secs) {
        return Err(format!(
            "lease must be {MIN_LEASE_SECS} to {MAX_LEASE_SECS} seconds, got {}",
            args.lease_secs
        ));
    }
    let config_dir = moai_cli::host_wake::host_config_dir();
    let wait = Duration::from_secs(args.wait_secs);
    let reason = match wait_for_lane_name(&config_dir, session, wait) {
        Waited::Named(name) => {
            // Read after the wait: the lease starts when the entry is written.
            let now = parse_now(args.now)?;
            return moai_cli::lane_registry::register_with(
                &project,
                &name,
                None,
                args.lease_secs,
                Some("agent"),
                now,
                false,
            );
        }
        Waited::TimedOut => "timeout",
        Waited::SessionGone => "session_gone",
    };
    Ok(serde_json::json!({
        "action": "session.await_rename",
        "status": "no_rename",
        "reason": reason,
        "writes": false,
    }))
}

/// The time leases are judged against: `--now`, else the system clock.
fn parse_now(given: Option<String>) -> Result<i64, String> {
    let text = given.unwrap_or_else(moai_cli::audit::utc_now);
    moai_cli::forge::policy::parse_utc(&text)
        .ok_or_else(|| format!("invalid --now `{text}`: expected YYYY-MM-DDTHH:MM:SSZ"))
}

/// SPEC-20261215-leader-lookup: `leader` means the launcher's `leader-<project>` while that
/// entry is held and no literal `leader` entry is.
fn resolve_name(project: &Path, name: String, now: i64) -> Result<String, String> {
    if name != "leader" {
        return Ok(name);
    }
    let held = |n: &str| {
        moai_cli::lane_registry::show(project, n, now).map(|answer| answer["status"] == "held")
    };
    if held(&name)? {
        return Ok(name);
    }
    let launched = moai_cli::session::leader_session_name(project);
    Ok(if held(&launched)? { launched } else { name })
}

pub fn run(args: Args) -> Result<serde_json::Value, String> {
    if args.await_rename {
        return await_rename(args);
    }
    let now = parse_now(args.now)?;
    // BOARD 03 (가), SPEC-20261120-launcher-liveness REQ-2: a read-only liveness answer for a
    // holder session id; nothing is written. It needs no --name and reads the clone of the
    // current folder unless PROJECT is given (B1 of the audit: the workflow document spells
    // the command without either).
    if let Some(id) = &args.liveness_of {
        let project = args.project.clone().unwrap_or_else(|| PathBuf::from("."));
        let (mut state, mut evidence) = moai_cli::lane_registry::liveness_of_session(&project, id);
        use moai_cli::lane_registry::Liveness;
        // SPEC-20261123-leader-registration-lease REQ-6: a coordination window opened without
        // the launcher has no `.live` lock, so a leader entry whose lease runs is the only sign
        // it is there. A lock file that exists keeps its answer.
        if state == Liveness::LauncherExited {
            if let Some(leader) =
                moai_cli::leader_round::registration::leader_alive_by_lease(&project, id, now)
            {
                state = Liveness::Alive;
                evidence = serde_json::json!({
                    "name": leader.name,
                    "lease_until": moai_cli::forge::policy::format_utc(leader.lease_until),
                    "basis": "registry_lease",
                });
            }
        }
        return Ok(serde_json::json!({
            "action": "session.liveness",
            "session": id,
            "state": match state {
                Liveness::Alive => "alive",
                Liveness::LauncherExited => "launcher-exited",
                Liveness::Unknown => "unknown",
            },
            "evidence": evidence,
            "writes": false,
        }));
    }
    // SPEC-20261125-session-names-project-prefix REQ-7, REQ-8, REQ-12: two read-only answers that
    // need no `--name`.
    if let Some(listed) = &args.lane_check {
        let project = args.project.clone().unwrap_or_else(|| PathBuf::from("."));
        let mut answer = moai_cli::lane_registry::lane_check(&project, listed, now);
        answer["action"] = serde_json::json!("session.lane_check");
        answer["writes"] = serde_json::json!(false);
        return Ok(answer);
    }
    if args.list {
        let project = args.project.clone().unwrap_or_else(|| PathBuf::from("."));
        return moai_cli::lane_registry::list(&project, now);
    }
    if args.names {
        let project = args.project.clone().unwrap_or_else(|| PathBuf::from("."));
        // A folder outside a git repository has no clone and no sessions: say so.
        moai_cli::lane_registry::registry_dir(&project)?;
        // SPEC-20261127-launcher-session-names REQ-9: the names the launcher gives now, and
        // under `earlier` the project-prefixed forms a session started before the change carries.
        let names = moai_cli::session::project_names(&project);
        return Ok(serde_json::json!({
            "action": "session.names",
            "project": names.current,
            "leader": format!("leader-{}", names.current),
            "agent_prefix": moai_cli::session::agent_prefix(&project),
            "earlier": {
                "leader": format!("{}-leader", names.earlier),
                "agent_prefix": format!("{}-agent-", names.earlier),
            },
            "writes": false,
        }));
    }
    // The other paths write or read a named entry: the name is required there (B1 of the
    // SPEC-20261120-launcher-liveness audit: --liveness-of answers a session id and needs no
    // name, and reads the current folder's clone unless PROJECT is given).
    let name = args.name.clone().ok_or(
        "NAME is required: pass --name <lane> (only --liveness-of answers a session id without a name)",
    )?;
    if args.show {
        let project = args.project.unwrap_or_else(|| PathBuf::from("."));
        let name = resolve_name(&project, name, now)?;
        return moai_cli::lane_registry::show(&project, &name, now);
    }
    let project = args
        .project
        .ok_or("PROJECT is required (only --show and --liveness-of may leave it out)")?;
    let name = resolve_name(&project, name, now)?;
    let instance = args.instance.as_deref();
    match (args.release, instance) {
        (true, Some(i)) => {
            moai_cli::lane_registry::release(&project, &name, i, args.by.as_deref(), now)
        }
        _ => moai_cli::lane_registry::register_with(
            &project,
            &name,
            instance,
            args.lease_secs,
            args.mode.as_deref(),
            now,
            args.continue_session,
        ),
    }
}
