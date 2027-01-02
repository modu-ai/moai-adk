//! Development launcher: starts a leader or agent session on a host CLI with the
//! model/effort options the operator decided (2026-11-08). The advisor is off by default and
//! is turned on by `--advisor` or the user setting `launcher.advisor` (user decision
//! 2026-11-12, #2476). The launcher composes argv from documented flags only and never
//! invents options.
//!
//! Hosts (00-F #2028; sources read 2026-11-08):
//! - `claude`: Claude Code. `--name`, `--model`, `--effort`, `--dangerously-skip-permissions`
//!   from https://code.claude.com/docs/en/cli-reference; `--advisor <model>` from
//!   https://code.claude.com/docs/en/advisor (alias `fable`, `opus`, `sonnet` or a full id,
//!   must rank at or above the main model, disabled when `CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1`).
//! - `glm`: Claude Code pointed at z.ai through process environment only, per
//!   https://docs.z.ai/scenario-example/develop-tools/claude. The token is inherited from the
//!   caller and only its presence is checked; its value is never kept, printed or written.
//!
//! The `moai-cli cc|glm` launchers open a plain host session (Issue #2053) unless a role flag is
//! given: no role is guessed and a session name comes from `--name` only. The role flags
//! `-l|--leader` and `-a|--agent` are back (user decision 2026-11-25, SPEC-20261125-agent-team-
//! session-names, reversing D-1 of SPEC-20261124-launcher-retire-role-flags): a role flag names
//! the session ([`leader_session_name`], [`pick_agent_name`]), starts it in the bypass unless
//! `--permissions` is given and hands the host the first input `/moai leader` or `/moai agent`
//! ([`SessionRequest::first_input`]). Without a role flag the session is the plain one and the
//! role is entered inside it with `/moai agent` or `/moai leader`. `moai cc` starts the host in auto
//! mode (`--permission-mode auto`, user decision 2026-11-23, SPEC-20261123-launcher-auto-mode)
//! and `moai glm` in the bypass (`--dangerously-skip-permissions`, user decision 2026-11-24,
//! SPEC-20261124-launcher-retire-role-flags D-7), unless `--permissions` is given (no
//! permission flag) or the user setting `launcher.role_access` says `auto`, `full` or `prompt`. Codex and OMP are not hosts
//! any more (user decision 2026-11-21, SPEC-20261121-codex-launcher-and-models-removed,
//! SPEC-20261122-remove-omp-launcher).
pub mod machine_names;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

const ROLES: [&str; 2] = ["leader", "agent"];
const HOSTS: [&str; 2] = ["claude", "glm"];
const EFFORTS: [&str; 6] = ["low", "medium", "high", "xhigh", "max", "ultracode"];
const ADVISOR_ALIASES: [&str; 3] = ["fable", "opus", "sonnet"];
/// Notes that tell the user an option they gave was dropped. The terminal launcher prints these
/// before the host starts (#3004 P9), so the text is shared with `launcher_terminal`.
pub const NOTE_ADVISOR_OMITTED_GLM: &str =
    "--advisor omitted on glm: the advisor is Anthropic API only";
/// The note of a role launch whose caller already exported the window variable: the host lets
/// the variable win over `--autocompact` (SPEC-20261213-token-saving-rules REQ-9).
pub const NOTE_AMBIENT_WINDOW: &str =
    "CLAUDE_CODE_AUTO_COMPACT_WINDOW is set in this environment: the host lets it win over --autocompact (unset it to use the launch's window)";

/// The role words a launcher flag hands the host as its first input (SPEC-20261125-agent-team-
/// session-names REQ-7 and REQ-8). The text is typed into the session as the user would type it.
pub const FIRST_INPUT_LEADER: &str = "/moai leader";
pub const FIRST_INPUT_AGENT: &str = "/moai agent";

/// The Biblical names `-a` picks from when `--name` is not given: the session is called
/// `<project name>-agent-<name>` (SPEC-20261125-session-names-project-prefix D-1 for the shape,
/// decided 2026-11-25). The pick is random among the names that are free (see
/// [`pick_agent_name`]); SPEC-20261125-agent-names-bible replaces D-8 of SPEC-20261125-agent-team-
/// session-names, which listed 24 English names taken in order. Adding to the list is a card of
/// its own.
pub const AGENT_NAMES: [&str; 48] = [
    "adam",
    "eve",
    "noah",
    "abraham",
    "sarah",
    "isaac",
    "rebekah",
    "jacob",
    "rachel",
    "leah",
    "joseph",
    "moses",
    "aaron",
    "miriam",
    "joshua",
    "deborah",
    "gideon",
    "samson",
    "ruth",
    "naomi",
    "boaz",
    "hannah",
    "samuel",
    "david",
    "saul",
    "solomon",
    "elijah",
    "elisha",
    "isaiah",
    "jeremiah",
    "ezekiel",
    "daniel",
    "esther",
    "jonah",
    "mary",
    "martha",
    "lazarus",
    "peter",
    "andrew",
    "james",
    "john",
    "thomas",
    "matthew",
    "luke",
    "paul",
    "timothy",
    "lydia",
    "priscilla",
];

/// The highest number a lane name takes when no name of [`AGENT_NAMES`] is free: the first round
/// is `agent-<name>`, the later rounds are `agent-<name>-2` up to `agent-<name>-9`.
pub const LAST_SUFFIX: u32 = 9;

/// The project name that ends the leader session name `-l` gives, `leader-<project name>`
/// (SPEC-20261127-launcher-session-names REQ-3; earlier it prefixed both names, SPEC-20261125-
/// session-names-project-prefix D-2, D-3): the `project_id` of the project profile when it is a
/// name a person chose, else the folder name of the clone's primary checkout (never the folder of
/// a worktree, whose name changes with every card). A random-form id
/// (`project_id::is_random_form`) names no project to a person and is not used. The text is
/// reduced to the registry's characters (`A-Z a-z 0-9 . _ -`, a letter or digit first and last)
/// and cut so that `leader-<project name>` fits the registry's 64 characters. A folder outside a
/// git repository uses its own name; an empty result is `project`.
pub fn project_name(dir: &Path) -> String {
    project_names(dir).current
}

/// The project name in the two cuts: the one the launcher uses now and the one the earlier
/// project-prefixed names (`<project name>-leader`, `<project name>-agent-<name>`) were cut with,
/// which sessions started before SPEC-20261127-launcher-session-names still carry. One git
/// identity read gives both.
pub struct ProjectNames {
    pub current: String,
    pub earlier: String,
}

/// See [`project_name`] and [`ProjectNames`].
pub fn project_names(dir: &Path) -> ProjectNames {
    let identity = crate::identity::identity_in(dir, None).ok();
    let root = identity
        .as_ref()
        .and_then(|id| id["work_tree"].as_str())
        .map(PathBuf::from)
        .unwrap_or_else(|| dir.to_path_buf());
    // The primary checkout is the parent of the clone's common `.git` folder; any other layout
    // (a bare clone, a separate git dir) keeps the folder of the work tree.
    let primary = identity
        .as_ref()
        .and_then(|id| id["clone_anchor"].as_str())
        .map(PathBuf::from)
        .filter(|common| common.file_name().is_some_and(|n| n == ".git"))
        .and_then(|common| common.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| root.clone());
    let id = crate::project_id::read(&root)
        .ok()
        .flatten()
        .filter(|id| !crate::project_id::is_random_form(id));
    let raw = id.unwrap_or_else(|| {
        primary
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let is_edge = |c: char| !c.is_ascii_alphanumeric();
    let mut name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    name = name.trim_start_matches(is_edge).to_string();
    let cut = |max: usize| {
        let mut cut = name.clone();
        cut.truncate(max);
        let cut = cut.trim_end_matches(is_edge).to_string();
        if cut.is_empty() {
            "project".to_string()
        } else {
            cut
        }
    };
    ProjectNames {
        current: cut(max_project_len()),
        earlier: cut(max_earlier_project_len()),
    }
}

/// The longest project name for which `leader-<project name>` still fits the registry's name
/// length.
fn max_project_len() -> usize {
    crate::lane_registry::MAX_NAME_LEN - "leader-".len()
}

/// The longest project name of the earlier forms: `<project name>-agent-<english name>` fit the
/// registry's name length whichever name of the list was taken.
fn max_earlier_project_len() -> usize {
    let longest = AGENT_NAMES.iter().map(|n| n.len()).max().unwrap_or(0);
    crate::lane_registry::MAX_NAME_LEN - "-agent-".len() - longest
}

/// `leader-<project name>`, the session name `-l` gives the coordination window.
pub fn leader_session_name(dir: &Path) -> String {
    format!("leader-{}", project_name(dir))
}

/// `<project name>-leader`, the earlier leader name, cut as it was then. Still read by the card
/// limit and `session-register --names` for a session started before the change.
pub fn earlier_leader_session_name(dir: &Path) -> String {
    format!("{}-leader", project_names(dir).earlier)
}

/// `agent-`, the start of every lane name. No project name is part of a lane name any more
/// (SPEC-20261127-launcher-session-names REQ-1): the machine-wide lock keeps it unique.
pub fn agent_prefix(_dir: &Path) -> String {
    "agent-".to_string()
}

/// `<project name>-agent-`, the earlier start of the lane names of this project, cut as it was
/// then.
pub fn earlier_agent_prefix(dir: &Path) -> String {
    format!("{}-agent-", project_names(dir).earlier)
}

/// `agent-<name>`: a name of [`AGENT_NAMES`] chosen at random, with equal chance, among the names
/// that this clone holds in neither form, `agent-<name>` or the earlier `<project name>-agent-
/// <name>` (SPEC-20261125-session-registry-session-key REQ-8, SPEC-20261127-launcher-session-
/// names REQ-1). A form is taken while its `<form>.live` lock is held or its registry entry
/// `<form>.json` has a running lease. A folder outside a git repository has no sessions folder to
/// read, so every name is free. When every name is taken the answer is one message that names
/// `--name` (REQ-2). The seed comes from the clock, the process id, `now` and a process-wide
/// counter, so two calls in one nanosecond differ; [`pick_agent_name_seeded`] takes it from the
/// caller. This is the clone's view only: the machine-wide claim of the name is the launcher's
/// ([`machine_names`]), which goes on through [`agent_candidates`].
pub fn pick_agent_name(dir: &Path, now: i64) -> Result<String, String> {
    pick_agent_name_seeded(dir, now, agent_pick_seed(now))
}

/// [`pick_agent_name`] with the seed given: the free names are collected in list order and the
/// one at `seed % free count` is returned, so a test reaches every free name and no other.
pub fn pick_agent_name_seeded(dir: &Path, now: i64, seed: u64) -> Result<String, String> {
    let mut candidates = agent_candidates_seeded(dir, now, seed)?;
    Ok(candidates.swap_remove(0))
}

/// The names a launcher may try, in order: every listed name this clone holds in neither form,
/// the seeded pick first and then the others in list order from there on, so a launcher whose
/// first name is held machine-wide goes on to the next without a new random draw; then the
/// numbered names this clone does not hold, round by round (`-2` up to [`LAST_SUFFIX`]). A
/// registry that cannot be scanned for the numbered names leaves the listed ones, and is the
/// answer only when there is no listed one.
pub fn agent_candidates(dir: &Path, now: i64) -> Result<Vec<String>, String> {
    let seed = agent_pick_seed(now);
    let mut candidates = free_listed_names(dir, now, seed)?;
    match free_numbered_names(dir, now, seed) {
        Ok(numbered) => candidates.extend(numbered),
        Err(why) if candidates.is_empty() => return Err(why),
        Err(_) => {}
    }
    Ok(candidates)
}

/// The listed names of [`agent_candidates`] with the seed given; an error when none is free.
pub fn agent_candidates_seeded(dir: &Path, now: i64, seed: u64) -> Result<Vec<String>, String> {
    let free = free_listed_names(dir, now, seed)?;
    if free.is_empty() {
        return Err(format!(
            "every name of the launcher's list ({} names) is taken: name this session with `--name <name>`",
            AGENT_NAMES.len()
        ));
    }
    Ok(free)
}

/// `names` starting at the one at `seed % count`; an empty list stays empty.
fn rotated(mut names: Vec<String>, seed: u64) -> Vec<String> {
    if !names.is_empty() {
        let at = (seed % names.len() as u64) as usize;
        names.rotate_left(at);
    }
    names
}

/// The listed names this clone holds in neither form, rotated by `seed`; empty when all are
/// taken.
fn free_listed_names(dir: &Path, now: i64, seed: u64) -> Result<Vec<String>, String> {
    let sessions = agent_seq_dir(dir).ok();
    let earlier = earlier_agent_prefix(dir);
    let mut free: Vec<String> = Vec::new();
    for n in AGENT_NAMES {
        let name = format!("agent-{n}");
        if let Some(sessions) = &sessions {
            let mut taken = false;
            for form in [name.clone(), format!("{earlier}{n}")] {
                if live_lock_held(&sessions.join(format!("{form}.live")))?
                    || crate::lane_registry::is_live(sessions, &form, now)?
                {
                    taken = true;
                    break;
                }
            }
            if taken {
                continue;
            }
        }
        free.push(name);
    }
    Ok(rotated(free, seed))
}

/// The names of this clone's registry that are not free here: the lock is held, the lock or the
/// entry cannot be read, or the entry has a running lease. One scan of the folder judges them
/// all; empty with no registry to read.
fn names_taken_here(dir: &Path, now: i64) -> Result<std::collections::BTreeSet<String>, String> {
    let scan = crate::lane_registry::scan_registry(dir)?.unwrap_or_default();
    let mut taken = scan.locked;
    taken.extend(scan.unreadable);
    taken.extend(
        scan.entries
            .into_iter()
            .filter(|e| e.lease_until > now)
            .map(|e| e.name),
    );
    Ok(taken)
}

/// `agent-<name>-<k>` for every listed name and `k` from 2 to [`LAST_SUFFIX`], round by round and
/// each round rotated by `seed`, without the names [`names_taken_here`] finds.
fn free_numbered_names(dir: &Path, now: i64, seed: u64) -> Result<Vec<String>, String> {
    let taken = names_taken_here(dir, now)?;
    let mut names = Vec::new();
    for k in 2..=LAST_SUFFIX {
        let round = AGENT_NAMES
            .iter()
            .map(|n| format!("agent-{n}-{k}"))
            .filter(|name| !taken.contains(name))
            .collect();
        names.extend(rotated(round, seed));
    }
    Ok(names)
}

/// A seed for [`pick_agent_name_seeded`] from the standard library only: the clock nanoseconds,
/// the process id, `now` and a counter that grows with every call in this process, mixed by the
/// splitmix64 finalizer so that neighbouring inputs give unrelated seeds.
fn agent_pick_seed(now: i64) -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut z = nanos
        ^ (u64::from(std::process::id()) << 32)
        ^ (now as u64).rotate_left(17)
        ^ count.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// User decision 2026-11-08 (#2053 HOLD-L1 = A, #2062): a session without a role still gets the
/// launcher's defaults of model and effort. False would pass no model or effort flag so the
/// user's own Claude settings apply (option B, not chosen). The values are the host's own
/// (`model_effort_settings::launcher_default`: `opus` and effort `medium` on both hosts,
/// SPEC-20261124-launcher-retire-role-flags D-8 as changed by
/// SPEC-20261201-launcher-role-defaults). The advisor is no longer a default
/// (user decision 2026-11-12, #2476, replacing the `--advisor fable` part of the 2026-11-08
/// decision): see [`launch_settings`].
pub const ROLELESS_LAUNCHER_DEFAULTS: bool = true;
/// User decision 2026-11-23 (SPEC-20261123-launcher-auto-mode, replacing the 2026-11-10 decision
/// of #2359): a launch on a Claude host starts in auto mode (`--permission-mode auto`, whatever
/// the project's `permissions` key says). The glm host starts in the bypass
/// (`--dangerously-skip-permissions`, user decision 2026-11-24, SPEC-20261124-launcher-retire-
/// role-flags REQ-13); see [`access_default`]. `--permissions` keeps the host's own mode (no
/// permission flag). The user-only `~/.moai/config/launcher.yaml` key
/// `launcher.role_access` can choose `auto`, `full` (the bypass) or `prompt` for every launch
/// of both hosts; an absent file or key keeps the host default. Project settings are ignored.
pub const ACCESS_DEFAULT: Access = Access::Auto;

/// The access of a launch on `host` (`claude` or `glm`) when neither `--permissions` nor
/// `launcher.role_access` decides: auto mode on `claude`, the bypass on `glm`.
pub fn access_default(host: &str) -> Access {
    if host == "glm" {
        Access::Full
    } else {
        ACCESS_DEFAULT
    }
}
/// The environment that points Claude Code at z.ai GLM. The fixed pairs follow the Go tool's
/// `setGLMEnv` (user decision 2026-11-10): endpoint, timeout and the 1M context window of the
/// models a role launch runs (since Claude Code 2.1.323 it assumes 1M for an id it does not
/// know; before that, 200K, so the pair stays). The four alias pairs are [`glm_alias_pairs`],
/// the one source of the alias table.
pub const GLM_ENV_FIXED: [(&str, &str); 4] = [
    ("ANTHROPIC_BASE_URL", "https://api.z.ai/api/anthropic"),
    ("API_TIMEOUT_MS", "3000000"),
    ("CLAUDE_CODE_AUTO_COMPACT_WINDOW", "1000000"),
    ("CLAUDE_CODE_MAX_CONTEXT_TOKENS", "1000000"),
];

/// The Claude aliases a GLM lane maps: the environment variable each one travels in and the
/// z.ai model the default table points it at (user decision 2026-12-17 ①, replacing the
/// sonnet row of the 2026-11-23 decision SPEC-20261123-glm-54-model): opus and fable to
/// `glm-5.4[1m]`, sonnet and haiku to `glm-5.3-flash`, as no 5.4 flash model was named.
const GLM_ALIAS_VARS: [(&str, &str, &str); 4] = [
    ("opus", "ANTHROPIC_DEFAULT_OPUS_MODEL", "glm-5.4[1m]"),
    ("sonnet", "ANTHROPIC_DEFAULT_SONNET_MODEL", "glm-5.3-flash"),
    ("haiku", "ANTHROPIC_DEFAULT_HAIKU_MODEL", "glm-5.3-flash"),
    ("fable", "ANTHROPIC_DEFAULT_FABLE_MODEL", "glm-5.4[1m]"),
];

/// The one source of the alias table (SPEC-20261217-glm-alias-model REQ-5): `pinned` points
/// every alias at that one model (the `--alias-model` option, or the saved
/// `launcher.glm_alias_model` key), `None` uses the default table. The process-environment
/// pairs, the inline `--settings` object, the run notes and the statusline slot resolution all
/// read this function; no file holds a second copy of the mapping.
pub fn glm_alias_pairs(pinned: Option<&str>) -> Vec<(&'static str, String)> {
    GLM_ALIAS_VARS
        .iter()
        .map(|(_, var, default)| (*var, pinned.unwrap_or(default).to_string()))
        .collect()
}

/// The model a GLM launch with the alias pin on runs (REQ-3): an alias value (`opus` and
/// friends) resolves through the default table first, so the pin never points an alias at
/// itself; a `zai/` prefixed id loses the prefix, because the z.ai endpoint does not take it.
pub fn glm_alias_resolved(model: &str) -> String {
    let stripped = model.strip_prefix("zai/").unwrap_or(model);
    GLM_ALIAS_VARS
        .iter()
        .find(|(alias, _, _)| alias.eq_ignore_ascii_case(stripped))
        .map(|(_, _, default)| (*default).to_string())
        .unwrap_or_else(|| stripped.to_string())
}

/// The run note that names this run's alias mapping, built from the pairs the launch passes
/// (REQ-6): the aliases grouped by the model they point at — or `every alias` when the pin
/// maps all four — with the 1M window declaration riding on the same sentence.
pub fn glm_alias_note(pairs: &[(&str, String)]) -> String {
    // Group by model, in the order the models first appear: the default table then reads
    // "opus and fable to glm-5.4[1m], sonnet and haiku to glm-5.3-flash" although the alias
    // order puts opus and fable at the ends.
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for (alias, var, _) in GLM_ALIAS_VARS {
        let model = pairs
            .iter()
            .find(|(k, _)| *k == var)
            .map(|(_, v)| v.as_str())
            .unwrap_or_default();
        match groups.iter_mut().find(|(m, _)| *m == model) {
            Some((_, names)) => names.push(alias),
            None => groups.push((model, vec![alias])),
        }
    }
    let mapping = if groups.len() == 1 {
        format!("every alias to {}", groups[0].0)
    } else {
        groups
            .iter()
            .map(|(model, names)| format!("{} to {}", join_and(names), model))
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!("model aliases map to z.ai models for this session: {mapping}, with the 1M context window declared")
}

/// An English list: `a`, `a and b`, `a, b and c`.
fn join_and(names: &[&str]) -> String {
    match names.len() {
        1 => names[0].to_string(),
        2 => format!("{} and {}", names[0], names[1]),
        _ => {
            let (last, rest) = names.split_last().expect("checked non-empty");
            format!("{} and {}", rest.join(", "), last)
        }
    }
}

/// The environment variable that holds the auto-compact window of a GLM lane.
const AUTO_COMPACT_VAR: &str = "CLAUDE_CODE_AUTO_COMPACT_WINDOW";

/// The smallest and the largest auto-compact window the launcher passes, in tokens
/// (SPEC-20261213-token-saving-rules REQ-6): the host accepts 100K and above and caps a window at
/// the context window of the model, which is 1M for the models a role launch runs.
pub const WINDOW_MIN: u64 = 100_000;
pub const WINDOW_MAX: u64 = 1_000_000;

/// The words that follow the option or the key name when a window is refused. The value that
/// was read is never part of them.
pub const WINDOW_FORMS: &str =
    "must be a token count from 100000 to 1000000, written as 400000, 400k or 1M";

/// A window as a token count (REQ-5, REQ-6): a plain count, `<n>k` or `<n>M`, from 100000 to
/// 1000000. The launcher passes the plain count whatever form was written, because the host
/// reads a bare number from 100 to 1000 as thousands and a suffix in the variable only from
/// v2.1.304.
pub fn parse_window(text: &str) -> Result<u64, String> {
    let (digits, factor) = match text.strip_suffix(['k', 'K']) {
        Some(d) => (d, 1_000),
        None => match text.strip_suffix(['m', 'M']) {
            Some(d) => (d, 1_000_000),
            None => (text, 1),
        },
    };
    if digits.is_empty() || digits.len() > 9 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(WINDOW_FORMS.into());
    }
    let tokens = digits
        .parse::<u64>()
        .map_err(|_| WINDOW_FORMS.to_string())?
        * factor;
    if (WINDOW_MIN..=WINDOW_MAX).contains(&tokens) {
        Ok(tokens)
    } else {
        Err(WINDOW_FORMS.into())
    }
}

/// The pair list of a GLM lane: [`GLM_ENV_FIXED`] plus [`glm_alias_pairs`], with the
/// auto-compact window set to `window` when the request names one (REQ-8). The host lets this
/// variable win over `--autocompact`, so a GLM launch carries the window here, in the process
/// environment and in the inline settings object, and the flag repeats the same value.
pub fn glm_env(window: Option<u64>, pinned: Option<&str>) -> Vec<(&'static str, String)> {
    // The pair order is the one the constant had before the alias table moved out of it:
    // endpoint and timeout, the four aliases, then the two window variables.
    let (head, tail) = GLM_ENV_FIXED.split_at(2);
    let owned = |(k, v): &(&'static str, &str)| (*k, (*v).to_string());
    let mut pairs: Vec<(&'static str, String)> = head.iter().map(owned).collect();
    pairs.extend(glm_alias_pairs(pinned));
    pairs.extend(tail.iter().map(owned));
    for (key, value) in pairs.iter_mut() {
        if *key == AUTO_COMPACT_VAR {
            if let Some(w) = window {
                *value = w.to_string();
            }
        }
    }
    pairs
}

/// The pin model of a GLM launch with the alias pin on (REQ-2, REQ-4): the `--model` value,
/// else the model [`apply_saved_choice`] filled from the saved launcher entry, else the role
/// default (the `-a` and role rows of the default table; a roleless launch takes the launcher
/// default `opus`), each resolved through the default table first (REQ-3, D-4).
fn glm_pin_model(r: &SessionRequest) -> String {
    let role =
        r.role
            .as_deref()
            .unwrap_or(if r.first_input.as_deref() == Some(FIRST_INPUT_AGENT) {
                "agent"
            } else {
                "leader"
            });
    let model = r.model.clone().or_else(|| {
        if r.role.is_none() && r.first_input.as_deref() != Some(FIRST_INPUT_AGENT) {
            Some(crate::model_effort_settings::launcher_default(&r.host).model)
        } else {
            crate::model_effort_settings::default_choice(&r.host, role).map(|c| c.model)
        }
    });
    model
        .map(|m| glm_alias_resolved(&m))
        .unwrap_or_else(|| "glm-5.4[1m]".to_string())
}

/// Whether the user launcher settings pin the glm aliases to the launch model, and the
/// validation of their value (REQ-2, REQ-9): an absent key or `false` keeps the default
/// table, `true` pins, and anything else refuses the launch naming the key path.
fn launcher_alias_pin() -> Result<bool, String> {
    let Some(launcher) = user_launcher()? else {
        return Ok(false);
    };
    match launcher.get("glm_alias_model") {
        None | Some(Value::Bool(false)) => Ok(false),
        Some(Value::Bool(true)) => Ok(true),
        Some(_) => {
            Err("user launcher configuration launcher.glm_alias_model must be true or false".into())
        }
    }
}

/// The pin of a GLM launch (REQ-2): `Some(model)` when the `--alias-model` option or the saved
/// key turns the pin on, `None` for the default table. The claude host carries no alias pin.
fn glm_alias_pinned(r: &SessionRequest) -> Result<Option<String>, String> {
    if r.host != "glm" {
        return Ok(None);
    }
    if r.alias_model || launcher_alias_pin()? {
        Ok(Some(glm_pin_model(r)))
    } else {
        Ok(None)
    }
}

/// The environment pair a `glm` launch passes to its host process, whatever the shape (plain,
/// `-l`, `-a`): Claude Code suppresses the experimental beta headers that proxy gateways answer
/// with 400s (card C-938; official CHANGELOG entries 2.1.81, 2.1.123, 2.1.287, 2.1.319 and
/// 2.1.328, read 2026-12-10 11:08 KST, sha256 533b0e861146…). `1` overrides any value the
/// caller's environment carries.
// @cc:careful never pass this on `cc`: it also turns MCP tool search off, so every MCP tool
// loads upfront on a direct Anthropic connection (card C-1104, GitHub #3260, decision 342).
pub const HOST_ENV: [(&str, &str); 1] = [("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS", "1")];
/// The two pairs only a lane launch adds (SPEC-20261215-lane-foreground REQ-1 and REQ-2): Claude
/// Code then runs long commands in the foreground, where the lane's screen shows them, and lets
/// one command take up to an hour.
const LANE_ENV: [(&str, &str); 2] = [
    ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1"),
    ("BASH_MAX_TIMEOUT_MS", "3600000"),
];

/// The [`LANE_ENV`] pairs this launch adds: none unless it is a lane (`-a`, resumed or not, or
/// the agent role), and never a name the caller's environment already carries, an empty value
/// included — unlike [`HOST_ENV`], the caller's own value wins (REQ-3).
fn lane_env(r: &SessionRequest) -> impl Iterator<Item = (&'static str, &'static str)> {
    let lane = r.role.as_deref() == Some("agent")
        || (r.role.is_none() && r.first_input.as_deref() == Some(FIRST_INPUT_AGENT));
    LANE_ENV
        .into_iter()
        .filter(move |(name, _)| lane && std::env::var_os(name).is_none())
}
/// The four glm limit variables every glm launch carries (REQ-12 of
/// SPEC-20261226-glm-key-random-share): the concurrent subagent and workflow-agent caps (the
/// user decision of 2026-12-26, D-6) and the retry watchdog with its wait ceiling (D-7). A
/// variable the launching shell presets with a non-empty value is kept and named in a note
/// (REQ-14); an empty preset counts as unset and takes the default.
const GLM_LIMIT_ENV: [(&str, &str); 4] = [
    ("CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS", "4"),
    ("CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS", "4"),
    ("CLAUDE_CODE_RETRY_WATCHDOG", "1"),
    ("CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS", "1800000"),
];

/// Whether the launching shell presets `var` with a value that is kept: a non-empty preset is
/// kept (REQ-14); an empty one counts as unset and takes the default.
fn glm_limit_kept(var: &str) -> Option<String> {
    match std::env::var(var) {
        Ok(preset) if !preset.is_empty() => Some(preset),
        _ => None,
    }
}

/// Applies the four glm limits to the host process: a kept preset stays, the others take the
/// launcher's default (REQ-12, REQ-14). The notes naming the kept variables are the
/// composition's ([`compose_resolved`]), which reads the same environment.
fn glm_limit_env(command: &mut std::process::Command) {
    for (var, default) in GLM_LIMIT_ENV {
        match glm_limit_kept(var) {
            Some(preset) => {
                command.env(var, preset);
            }
            None => {
                command.env(var, default);
            }
        }
    }
}
/// The z.ai MCP server reads the same key under this name; the launcher passes it along.
pub const GLM_MCP_KEY_VAR: &str = "Z_AI_API_KEY";
/// Taken from the caller's environment, else from a key file (#2359). The value is passed to
/// the host process only; it is never printed, logged or written.
pub const GLM_TOKEN_VAR: &str = "ANTHROPIC_AUTH_TOKEN";
/// Legacy key files under HOME (`~/.moai/.env.glm` is the store shared with the Go tool), one
/// list with `key-import-*`. The launcher never opens or reads them (user decision, Issue
/// #2393 comment 6778150969): only their presence is checked, to point at the move into the
/// vault (`legacy_key_only`). Only `key-import-plan`/`key-import-apply` read them, on request.
pub const GLM_KEY_FILES: [&str; 1] = crate::key_vault::LEGACY_GLM_FILES;

/// The first legacy key file present at all (any kind of entry). Only `symlink_metadata` is
/// used, so a FIFO, an unreadable file or a symlink is never opened.
fn legacy_key_file(home: &std::path::Path) -> Option<&'static str> {
    GLM_KEY_FILES
        .iter()
        .copied()
        .find(|f| std::fs::symlink_metadata(home.join(f)).is_ok())
}

/// The one rule for a token value from any source: surrounding whitespace is dropped, and an
/// empty, whitespace-only or control-character value counts as no token (#2359 AC4).
fn usable_token(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && !value.chars().any(char::is_control)).then(|| value.to_string())
}

/// Where the GLM token came from, by name only (never the value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeySource {
    Env,
    Vault(crate::key_vault::Scope),
}

impl KeySource {
    pub fn name(&self) -> String {
        use crate::key_vault::Scope;
        match self {
            KeySource::Env => "env:ANTHROPIC_AUTH_TOKEN".into(),
            KeySource::Vault(Scope::Project(_)) => "vault:project:glm".into(),
            KeySource::Vault(Scope::Shared) => "vault:shared:glm".into(),
            KeySource::Vault(scope @ Scope::Named(_)) => {
                format!("vault:named:glm:{}", scope.key_name().unwrap_or_default())
            }
        }
    }

    /// The name of the key when the source is a named one.
    pub fn key_name(&self) -> Option<&str> {
        match self {
            KeySource::Env => None,
            KeySource::Vault(scope) => scope.key_name(),
        }
    }
}

/// The source a launch from the current directory would take the glm key from, or why it would
/// stop (`key-which`). It is the launcher's own read, and the key is dropped here. A bound
/// bundle of two or more names answers `None`: the pick is made at the launch, so no one name
/// is the source (REQ-16 of SPEC-20261226-glm-key-random-share). No launch's `--key` is known
/// here.
pub fn glm_key_source() -> Result<Option<KeySource>, crate::key_vault::Blocked> {
    match glm_token(None, false)? {
        Some(resolution) => Ok(resolution.candidates.is_none().then_some(resolution.source)),
        None => Err(glm_key_absent()),
    }
}

/// The refusal of a launch that finds no glm key anywhere.
fn glm_key_absent() -> crate::key_vault::Blocked {
    crate::key_vault::Blocked {
        code: "key_absent",
        reason: format!("{GLM_TOKEN_VAR} is not set or is empty in this environment and the vault holds no glm key"),
        next: "store it with `moai key-set glm` reading the value from stdin, or set the variable; the launcher never prints or stores the value".into(),
    }
}

/// The token and its source, in this order (#2393 S2, leader decision on the Issue):
/// 1. the variable, when it holds a usable value (an empty or blank one does not hide the
///    rest) — also over a `--key` of the launch: the variable keeps its place ahead of every
///    vault read;
/// 2. the launch's own named key (`--key`, REQ-8 of SPEC-20261209-glm-key-rotation): exactly
///    that entry, and no binding record, turn record or lock is read for it; a name that is no
///    name, an absent name and an unusable entry each stop with the refusal shapes a bound
///    name gets (REQ-9);
/// 3. the encrypted vault's `glm` key in the order of [`crate::key_vault::read`]: the key bound
///    to the project, the current project's entry, then `_shared` (decision 4 of Issue #2393
///    comment 6778671862, SPEC-20261201-glm-key-modes) — with the one addition of the rotation
///    (REQ-3 of SPEC-20261226-glm-key-random-share): a binding of two or more names goes
///    through the live-record machinery — a real launch (`advance`) picks one of the
///    fewest-live names at random under the machine-wide pick lock, sweeps the lockless
///    leftovers and holds its own live record ([`crate::key_vault::pick_live`]); a display
///    reads the candidates with their counts and the scheme without recording
///    ([`crate::key_vault::peek_live`]) and names the first of the fewest (REQ-16). A
///    single-name binding answers through the plain read below and the launch holds its own
///    live record ([`crate::key_vault::record_live`]) — no pick lock for a non-choice. The
///    turn record is neither read nor written by any launch path any more (REQ-10 of the same
///    SPEC). A binding or an entry that is present but unsafe or does not decrypt stops the
///    launch with its code instead of falling through, so a broken one is not bypassed;
/// 4. with no vault entry, a legacy key file is not read (user decision, Issue #2393 comment
///    6778150969); its presence stops the launch with `legacy_key_only` and the way to move
///    the key, and the file is left as it is.
///
/// A `--key` override (REQ-8 of SPEC-20261209-glm-key-rotation, REQ-18 of the same SPEC) reads
/// exactly that name and, on a real launch, holds its live record like any launch. A launch
/// whose key comes from the environment variable or an unnamed vault entry records no live
/// record — no name is known to it (REQ-18).
///
/// `advance` is true for the one resolving read of a real launch; a display (`compose`,
/// `key-which`) and a dry run pass false, so nothing is recorded.
fn glm_token(
    key: Option<&str>,
    advance: bool,
) -> Result<Option<GlmKey>, crate::key_vault::Blocked> {
    let from_env = std::env::var(GLM_TOKEN_VAR)
        .ok()
        .and_then(|v| usable_token(&v));
    if let Some(token) = from_env {
        return Ok(Some(GlmKey {
            token,
            source: KeySource::Env,
            _record: None,
            candidates: None,
        }));
    }
    if let Ok(home) = crate::key_vault::home() {
        let process_home = crate::layout::environment_home();
        // REQ-8: the launch's own named key outranks the project's binding, and no turn state
        // is read for it. The name rule is checked first, so the argument never becomes a
        // folder path. REQ-18: the override holds its live record like any launch; the body
        // names the project of this folder when there is one, and a launch outside a project
        // is never refused for the record's project line — the body is information only.
        if let Some(name) = key {
            let (token, source) = named_glm_key(&home, name)?;
            let record = if advance {
                Some(crate::key_vault::record_live(
                    &home,
                    &record_project_folder(&home),
                    name,
                )?)
            } else {
                None
            };
            return Ok(Some(GlmKey {
                token,
                source,
                _record: record,
                candidates: None,
            }));
        }
        // The project of this folder, the way [`crate::key_vault::read_here_from`] resolves
        // it, so the bundle read below and the plain read name the same folder.
        let dir = std::env::current_dir()
            .map_err(|_| unresolved_project("the current directory is unreadable"))?;
        let project =
            crate::key_vault::project_scope_in_from(&dir, Some(&home), process_home.as_deref())
                .map_err(|e| unresolved_project(&e))?;
        // The share (REQ-1, REQ-2): a binding of two or more names picks one of the fewest
        // live names at random, recorded under the machine-wide pick lock; a display reads the
        // candidates without recording. A record that cannot be read answers through the
        // plain read below, whose refusal shapes are the ones before this change.
        if let Some(crate::key_vault::Scope::Project(folder)) = &project {
            if let Ok(Some(names)) = crate::key_vault::binding_names(&home, folder) {
                if names.len() > 1 {
                    let items: Vec<&str> = names.iter().map(String::as_str).collect();
                    if advance {
                        let (picked, claim) = crate::key_vault::pick_live(&home, folder, &items)?;
                        let (token, source) = named_glm_key(&home, &picked)?;
                        return Ok(Some(GlmKey {
                            token,
                            source,
                            _record: Some(claim),
                            candidates: None,
                        }));
                    }
                    let peek = crate::key_vault::peek_live(&home, folder, &items)?;
                    // A display names no key of a bundle (REQ-16). The first listed name
                    // that reads only gives the answer its shape (a vault key, a pinned
                    // name), so one broken entry does not stop the display.
                    let (token, source) = first_readable_glm_key(&home, &items)?;
                    return Ok(Some(GlmKey {
                        token,
                        source,
                        _record: None,
                        candidates: Some(peek),
                    }));
                }
            }
        }
        if let Some((token, scope)) = crate::key_vault::read(&home, project.as_ref(), "glm")? {
            // A single-name binding records its session like any launch (the leader's
            // decision: single-key projects count too; no pick lock for a non-choice). An
            // unnamed project or shared entry records nothing — no name is known to it
            // (REQ-18).
            let record = match advance.then(|| scope.key_name()).flatten() {
                Some(name) => Some(crate::key_vault::record_live(
                    &home,
                    &record_project_folder(&home),
                    name,
                )?),
                None => None,
            };
            return Ok(Some(GlmKey {
                token,
                source: KeySource::Vault(scope),
                _record: record,
                candidates: None,
            }));
        }
        if let Some(file) = legacy_key_file(&home) {
            return Err(crate::key_vault::Blocked::legacy_key_only(file));
        }
    }
    Ok(None)
}

/// One glm resolution: the token and where it came from, the live record a real launch holds
/// until its host ends (REQ-3 of SPEC-20261226-glm-key-random-share — `launch` keeps the
/// resolution in scope past `command.status()`, and a guard dropped on any error path leaves
/// no lock), and the candidates of a bundle with their counts and the scheme (REQ-16 — a
/// display answer; a real launch carries none, its answer names the pick it recorded).
struct GlmKey {
    token: String,
    source: KeySource,
    _record: Option<crate::key_vault::Claim>,
    candidates: Option<Value>,
}

/// The project folder the live record's body names (information only): the project of the
/// current directory, the way the bundle read resolves it; `-` when there is none. A launch
/// is never refused for this line.
fn record_project_folder(home: &std::path::Path) -> String {
    let process_home = crate::layout::environment_home();
    let dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(_) => return "-".to_string(),
    };
    match crate::key_vault::project_scope_in_from(&dir, Some(home), process_home.as_deref()) {
        Ok(Some(crate::key_vault::Scope::Project(folder))) => folder,
        _ => "-".to_string(),
    }
}

/// The first of `names` that reads; when none does, the refusal of the first.
fn first_readable_glm_key(
    home: &std::path::Path,
    names: &[&str],
) -> Result<(String, KeySource), crate::key_vault::Blocked> {
    let mut refused = None;
    for name in names {
        match named_glm_key(home, name) {
            Ok(read) => return Ok(read),
            Err(b) => {
                refused.get_or_insert(b);
            }
        }
    }
    Err(refused.unwrap_or_else(glm_key_absent))
}

/// The stored glm key `name` reads to, with the refusal shapes a project bound to that name
/// gets (REQ-9 of SPEC-20261209-glm-key-rotation): a name that is no name, an absent name and
/// an entry that breaks a rule each stop the launch, and no sentence quotes a value. No
/// binding record, turn record or lock is read (REQ-8).
fn named_glm_key(
    home: &std::path::Path,
    name: &str,
) -> Result<(String, KeySource), crate::key_vault::Blocked> {
    let scope =
        crate::key_vault::named_scope(crate::glm_settings::PROVIDER, name).map_err(|e| {
            crate::key_vault::Blocked {
                code: "key_name_invalid",
                reason: e,
                next: "see the stored names with `moai key-list glm`".into(),
            }
        })?;
    match crate::key_vault::read_entry(home, &scope, crate::glm_settings::PROVIDER) {
        Ok(Some(value)) => Ok((value, KeySource::Vault(scope))),
        Ok(None) => Err(crate::key_vault::Blocked {
            code: "key_absent",
            reason: format!("no key named `{name}` is stored"),
            next: format!("store it with `moai key-set glm --name {name}` (value on stdin)"),
        }),
        Err(b) => Err(b),
    }
}

/// The refusal of a launch whose project cannot be resolved — the same sentence
/// [`crate::key_vault::read_here_from`] refuses with, so the launcher's bundle read and the
/// helper's plain read name the same why for one folder. The provider is glm: this helper
/// serves the glm read only.
fn unresolved_project(why: &str) -> crate::key_vault::Blocked {
    crate::key_vault::Blocked {
        code: "key_absent",
        reason: format!("cannot resolve the project for the vault: {why}"),
        next: "run it inside the project, or store the key with `moai key-set glm --shared`".into(),
    }
}

/// The launcher's one-line refusal for a vault that cannot give the key: code, reason and the
/// next action, never the value.
fn blocked_line(b: &crate::key_vault::Blocked) -> String {
    format!("blocked: {}: {} (next: {})", b.code, b.reason, b.next)
}

/// How a launch asks the host for permissions (SPEC-20261123-launcher-auto-mode).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// `--permission-mode auto`: the host's auto mode (the default of `cc`).
    Auto,
    /// `--dangerously-skip-permissions`: no permission prompt at all (the default of `glm`; on
    /// `cc` only the user's own choice).
    Full,
    /// No permission flag: the host starts in the mode its own settings choose.
    // Not ACCESS_DEFAULT: a serialized request without `access` adds no flag (the safe side).
    #[default]
    Prompt,
}

/// The resume mode of a launch (C-745): continue an existing conversation instead of opening
/// a new one. `Id` and `Picker` hand the host `--resume` (with or without the id or name);
/// `Continue` hands it `--continue`, the most recent conversation in this folder. The flags
/// and their shapes are read from the official CLI reference (2026-12-04).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Resume {
    /// `--resume <id or name>`: resume that session.
    Id(String),
    /// `--resume` with no argument: the host's session picker.
    Picker,
    /// `--continue`: the most recent conversation in the current directory.
    Continue,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionRequest {
    /// `leader` or `agent`; `None` is a plain host session (#2053).
    #[serde(default)]
    pub role: Option<String>,
    pub host: String,
    /// `None` adds no session name (no `--name`, no name prompt).
    #[serde(default)]
    pub name: Option<String>,
    /// `None` uses the host default: `opus` on Claude hosts.
    #[serde(default)]
    pub model: Option<String>,
    /// `None` uses the host default on Claude hosts: `medium` for `cc` and `glm`.
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub advisor: Option<String>,
    /// The permission flag of the Claude host. The launcher sets it from [`launch_settings`]; the
    /// legacy `session` command leaves it at `Prompt` (no flag).
    #[serde(default)]
    pub access: Access,
    /// Extra first-prompt text (no host takes it: the Claude host is told it was not passed).
    #[serde(default)]
    pub prompt: Option<String>,
    /// The first input a role flag hands the host: [`FIRST_INPUT_LEADER`] or [`FIRST_INPUT_AGENT`],
    /// the last argument of the host command (SPEC-20261125-agent-team-session-names REQ-7 and
    /// REQ-8). `None` hands the host nothing. It also says which role flag was given, so a
    /// resumed request keeps it (same model, effort and notes as a new launch) and the host
    /// command leaves it out: the role mode is already in the conversation it continues.
    #[serde(default)]
    pub first_input: Option<String>,
    /// The resume mode (C-745): `Some` hands the host `--resume [<id>]` or `--continue`, and
    /// then no first input.
    #[serde(default)]
    pub resume: Option<Resume>,
    #[serde(default = "default_claude_bin")]
    pub claude_bin: String,
    /// The named glm key of this launch (`--key`, REQ-8 of SPEC-20261209-glm-key-rotation): it
    /// is used exactly, the project's bound list is ignored and no turn record, lock or bundle
    /// is read for it. `None` follows the pick order. A launch of another host with it refuses
    /// (REQ-16).
    #[serde(default)]
    pub key: Option<String>,
    /// The auto-compact window of a role launch in tokens (SPEC-20261213-token-saving-rules
    /// REQ-1, REQ-2): the launcher sets it for `-l` and `-a` only; `None` passes no
    /// `--autocompact`.
    #[serde(default)]
    pub autocompact: Option<u64>,
    /// The alias pin of a GLM launch (`--alias-model`, SPEC-20261217-glm-alias-model REQ-2):
    /// every alias maps to this run's model. The claude host refuses it (REQ-10).
    #[serde(default)]
    pub alias_model: bool,
}

fn default_claude_bin() -> String {
    "claude".into()
}

fn rank(model: &str) -> Option<u8> {
    let m = model.to_ascii_lowercase();
    ["haiku", "sonnet", "opus", "fable"]
        .iter()
        .position(|k| m.contains(k))
        .map(|p| p as u8)
}
/// The first input is one of the two role entries and nothing else: a request that carries any
/// other text (a serialized request of the legacy `session` command) is refused.
fn clean_input(input: &str) -> Result<(), String> {
    if input == FIRST_INPUT_LEADER || input == FIRST_INPUT_AGENT {
        Ok(())
    } else {
        Err("invalid first_input".into())
    }
}
fn clean(field: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 128 || value.chars().any(|c| c.is_control() || c == ' ') {
        return Err(format!("invalid {field}"));
    }
    Ok(())
}

/// Whether the launcher's model/effort defaults apply: always with a role, and without one
/// while [`ROLELESS_LAUNCHER_DEFAULTS`] is true (user decision 2026-11-08: A).
pub fn launcher_defaults(role: Option<&str>) -> bool {
    role.is_some() || ROLELESS_LAUNCHER_DEFAULTS
}

/// Reads the `launcher` object of the user-only `~/.moai/config/launcher.yaml`; `None` when
/// HOME, the file or the key is absent. Like the project profile's `.yaml` file, this file
/// accepts only the JSON subset, parsed by serde_json (not general YAML). Errors never quote
/// the file's content.
fn user_launcher() -> Result<Option<serde_json::Map<String, Value>>, String> {
    let Ok(home) = crate::key_vault::home() else {
        return Ok(None);
    };
    if crate::home_root::is_not_a_folder(&home) {
        return Ok(None);
    }
    let path = crate::home_root::path(&home).join("config/launcher.yaml");
    // Check the entry before reading: directories, symlinks and special files (including
    // FIFOs, which could block a read) are not launcher configuration files.
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("user launcher configuration cannot be read".into()),
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err("user launcher configuration must be a regular file".into())
        }
        Ok(_) => {}
    }
    let bytes = fs::read(&path).map_err(|_| "user launcher configuration cannot be read")?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|_| "user launcher configuration must use valid JSON-subset syntax")?;
    let Value::Object(mut root) = value else {
        return Err("user launcher configuration must be an object".into());
    };
    match root.remove("launcher") {
        None => Ok(None),
        Some(Value::Object(launcher)) => Ok(Some(launcher)),
        Some(_) => Err("user launcher configuration launcher must be an object".into()),
    }
}

fn configured_access(
    host: &str,
    launcher: Option<&serde_json::Map<String, Value>>,
) -> Result<Access, String> {
    match launcher.and_then(|l| l.get("role_access")) {
        None => Ok(access_default(host)),
        // User decision 175 (SPEC-20261211-first-run-choices REQ-9): the glm host never starts in
        // auto mode, so a saved `auto` is the bypass there; only `prompt` keeps the prompts.
        Some(Value::String(access)) if access == "auto" && host == "glm" => Ok(Access::Full),
        Some(Value::String(access)) if access == "auto" => Ok(Access::Auto),
        Some(Value::String(access)) if access == "full" => Ok(Access::Full),
        Some(Value::String(access)) if access == "prompt" => Ok(Access::Prompt),
        Some(_) => Err(
            "user launcher configuration launcher.role_access must be auto, full or prompt".into(),
        ),
    }
}

/// `launcher.advisor`: absent or `none` is no advisor; `fable`, `opus`, `sonnet` or a full
/// `claude-*` id (the `--advisor` forms) turns it on. Anything else is refused without quoting it.
fn configured_advisor(
    launcher: Option<&serde_json::Map<String, Value>>,
) -> Result<Option<String>, String> {
    match launcher.and_then(|l| l.get("advisor")) {
        None => Ok(None),
        Some(Value::String(a)) if a == "none" => Ok(None),
        Some(Value::String(a))
            if ADVISOR_ALIASES.contains(&a.as_str())
                || (a.starts_with("claude-") && clean("advisor", a).is_ok()) =>
        {
            Ok(Some(a.clone()))
        }
        Some(_) => Err(
            "user launcher configuration launcher.advisor must be none, fable, opus, sonnet or a full claude-* model id"
                .into(),
        ),
    }
}

/// Where the advisor of a launch came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvisorSource {
    Cli,
    UserSetting,
}

/// The launcher's resolution of the user-only settings for one launch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchSettings {
    /// See [`launch_settings`].
    pub access: Access,
    /// The advisor and its source; `None` passes no `--advisor`.
    pub advisor: Option<(String, AdvisorSource)>,
}

/// Resolves both user launcher settings from one read of the file (Issues #2413, #2476).
/// Access: CLI `--permissions` (no flag) > `launcher.role_access` > the host default
/// ([`access_default`]: auto on `claude`, the bypass on `glm`). Advisor (user decision 2026-11-12,
/// #2476, replacing
/// the 2026-11-08 default `fable`): CLI `--no-advisor` / `--advisor` > `launcher.advisor` >
/// none; `--advisor` with `--no-advisor` is refused, and the setting applies to Claude hosts
/// only. The file is validated for every launch, also when the CLI
/// decides, so a broken file is never silently skipped. Project settings do not matter.
pub fn launch_settings(
    host: &str,
    keep_prompts: bool,
    cli_advisor: Option<&str>,
    no_advisor: bool,
) -> Result<LaunchSettings, String> {
    let launcher = user_launcher()?;
    let configured_access = configured_access(host, launcher.as_ref())?;
    let configured = configured_advisor(launcher.as_ref())?;
    if cli_advisor.is_some() && no_advisor {
        return Err("--advisor and --no-advisor cannot be used together".into());
    }
    let advisor = match (cli_advisor, no_advisor) {
        (Some(a), _) => Some((a.to_string(), AdvisorSource::Cli)),
        (None, true) => None,
        (None, false) => configured.map(|a| (a, AdvisorSource::UserSetting)),
    };
    Ok(LaunchSettings {
        access: if keep_prompts {
            Access::Prompt
        } else {
            configured_access
        },
        advisor,
    })
}

/// Resolves CLI `--permissions` > user `launcher.role_access` > the host default
/// ([`access_default`]). The configuration is validated even for `--permissions`. Project
/// settings do not matter.
pub fn launch_access(host: &str, keep_prompts: bool) -> Result<Access, String> {
    Ok(launch_settings(host, keep_prompts, None, false)?.access)
}

// ---- session live locks (the launcher no longer numbers sessions: SPEC-20261124-launcher-
// retire-role-flags D-4; a name comes from `--name` only) ----

/// Where the session registry and the `.live` locks are kept: `<clone common dir>/.moai-cli/
/// sessions/`, beside the claim journal (`claim::journal_root`). Every worktree of one clone
/// resolves the same common dir, so they share it across hosts, and git never lists the files.
/// A session is alive while its launcher holds the lock on `<name>.live` or while the registry
/// entry `<name>.json` has a running lease.
pub fn agent_seq_dir(project: &Path) -> Result<PathBuf, String> {
    let id =
        crate::identity::identity_in(project, None).map_err(|e| format!("session folder: {e}"))?;
    if id["identity_status"].as_str() != Some("ok") {
        return Err(format!(
            "the session folder needs a git repository (identity_status {}); run from the project",
            id["identity_status"].as_str().unwrap_or("unknown")
        ));
    }
    let common = id["clone_anchor"]
        .as_str()
        .ok_or("the session folder needs a git repository")?;
    Ok(crate::clone_root::path(Path::new(common)).join("sessions"))
}

fn refuse_symlink(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err(format!(
            "session lock path {} is a symlink; refused",
            path.display()
        )),
        _ => Ok(()),
    }
}

/// A path that is absent or a regular file. A symlink is refused, and so is anything else (a
/// FIFO would block an open), before the path is opened.
fn refuse_unless_regular(path: &Path) -> Result<(), String> {
    refuse_symlink(path)?;
    match fs::symlink_metadata(path) {
        Ok(m) if !m.file_type().is_file() => Err(format!(
            "session lock path {} is not a regular file; refused",
            path.display()
        )),
        _ => Ok(()),
    }
}

/// `n` of a canonical `agent-<n><suffix>` file name: decimal digits without a leading zero
/// that fit in 32 bits. Any other name is not an `agent-<n>` entry of the session registry.
pub(crate) fn agent_number_of(file_name: &str, suffix: &str) -> Option<u64> {
    let digits = file_name.strip_prefix("agent-")?.strip_suffix(suffix)?;
    let n: u32 = digits.parse().ok()?;
    (n.to_string() == digits).then_some(u64::from(n))
}

/// Whether some launcher holds the lock on the `agent-<n>.live` file at `path`. The probe asks
/// for a shared lock and lets go at once: it conflicts with the holder's exclusive lock only,
/// and two probes never block each other.
pub(crate) fn live_lock_held(path: &Path) -> Result<bool, String> {
    refuse_unless_regular(path)?;
    let unusable = || format!("session lock path {} cannot be probed", path.display());
    let file = match OpenOptions::new().read(true).open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err(unusable()),
    };
    match file.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(fs::TryLockError::WouldBlock) => Ok(true),
        Err(fs::TryLockError::Error(_)) => Err(unusable()),
    }
}

/// Takes the `<name>.live` lock for a named session (BOARD 03 (가),
/// SPEC-20261120-launcher-liveness REQ-4): the launcher holds this exclusive lock for as long
/// as the host runs, under the name `--name` gave, so a read-only probe ([`live_lock_held`])
/// can tell a live launcher from an exited one. A symlink or a non-regular file at the path is
/// refused; the name must be a safe registry name.
pub fn lock_named_live(dir: &Path, name: &str) -> Result<fs::File, String> {
    try_lock_named_live(dir, name).map_err(|e| match e {
        LiveLockError::Held(why) | LiveLockError::Other(why) => why,
    })
}

/// Why [`try_lock_named_live`] gave no lock: the name is running (`Held`), or the lock cannot be
/// taken for another reason (`Other`). The text is the same either way.
#[derive(Debug)]
pub(crate) enum LiveLockError {
    Held(String),
    Other(String),
}

/// [`lock_named_live`] with the cause kept apart, so a launcher that has other names to try can go
/// on after `Held` and stop at `Other`.
pub(crate) fn try_lock_named_live(dir: &Path, name: &str) -> Result<fs::File, LiveLockError> {
    use LiveLockError::{Held, Other};
    if !crate::lane_registry::valid_name(name) {
        return Err(Other(
            "session live lock name is invalid: use 1 to 64 of A-Z a-z 0-9 . _ -".to_string(),
        ));
    }
    // The first named launch in a clone makes the sessions folder.
    fs::create_dir_all(dir).map_err(|e| {
        Other(format!(
            "session live lock {} write failed: {e}",
            dir.display()
        ))
    })?;
    let path = dir.join(format!("{name}.live"));
    refuse_unless_regular(&path).map_err(Other)?;
    let unavailable = || Other(format!("session live lock {} unavailable", path.display()));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|_| unavailable())?;
    // N2 of the audit: a session of this name is already running — say so at once, with no
    // wait; a named lock's only other holder is a full session.
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(Held(format!(
            "{name} is already running: the session live lock {} is held; stop that session first",
            path.display()
        ))),
        Err(fs::TryLockError::Error(_)) => Err(unavailable()),
    }
}

fn claude_argv(r: &SessionRequest, notes: &mut Vec<&'static str>) -> Result<Vec<String>, String> {
    let defaults = launcher_defaults(r.role.as_deref());
    let default = crate::model_effort_settings::launcher_default(&r.host);
    let model = r
        .model
        .as_deref()
        .or(defaults.then_some(default.model.as_str()));
    let effort = r
        .effort
        .as_deref()
        .or(defaults.then_some(default.effort.as_str()));
    if let Some(e) = effort {
        if !EFFORTS.contains(&e) {
            return Err("effort must be one of low|medium|high|xhigh|max|ultracode".into());
        }
    }
    if let Some(m) = model {
        clean("model", m)?;
    }
    clean("claude_bin", &r.claude_bin)?;
    let mut argv = vec![r.claude_bin.clone()];
    if let Some(n) = &r.name {
        argv.push("--name".into());
        argv.push(n.clone());
    }
    if let Some(m) = model {
        argv.push("--model".into());
        argv.push(m.into());
    }
    if let Some(e) = effort {
        argv.push("--effort".into());
        argv.push(e.into());
    }
    if let Some(w) = r.autocompact {
        if !(WINDOW_MIN..=WINDOW_MAX).contains(&w) {
            return Err(format!("autocompact {WINDOW_FORMS}"));
        }
        // The host has had the flag since v2.1.221 (CLI reference, read 2026-12-13).
        argv.push("--autocompact".into());
        argv.push(w.to_string());
        // A GLM launch writes the variable itself (REQ-8); on `cc` the host lets a variable
        // the caller already exported win over the flag (REQ-9).
        if r.host != "glm" && std::env::var_os(AUTO_COMPACT_VAR).is_some_and(|v| !v.is_empty()) {
            notes.push(NOTE_AMBIENT_WINDOW);
        }
    }
    if let Some(a) = &r.advisor {
        clean("advisor", a)?;
        if !ADVISOR_ALIASES.contains(&a.as_str()) && !a.starts_with("claude-") {
            return Err("advisor must be fable|opus|sonnet or a full claude-* model id".into());
        }
        match (model.and_then(rank), rank(a)) {
            (Some(m), Some(x)) if x < m => {
                return Err("advisor must rank at or above the main model".into())
            }
            (None, _) | (_, None) => notes.push("advisor/model ranking not checked: unknown id"),
            _ => {}
        }
        if std::env::var("CLAUDE_CODE_DISABLE_ADVISOR_TOOL")
            .ok()
            .as_deref()
            == Some("1")
        {
            notes.push("CLAUDE_CODE_DISABLE_ADVISOR_TOOL=1 is set: the host ignores --advisor");
        }
        notes.push("--advisor is documented but hidden from `claude --help`; experimental, Anthropic API only");
        notes.push("--advisor may bill to usage credits; without them set up the host can exit at start (#2476)");
        argv.push("--advisor".into());
        argv.push(a.clone());
    }
    if r.prompt.is_some() {
        notes.push("PROMPT was not passed to the Claude host");
    }
    match r.access {
        Access::Auto => {
            notes.push("--permission-mode auto: Claude Code's auto mode checks each tool call (the default of `moai cc` since user decision 2026-11-23; --permissions keeps the host's own mode, launcher.role_access sets the mode of every launch without a role flag: auto, full or prompt)");
            argv.push("--permission-mode".into());
            argv.push("auto".into());
        }
        Access::Full => {
            notes.push("--dangerously-skip-permissions: every tool call runs without a permission prompt (the default of `moai glm` since user decision 2026-11-24, or launcher.role_access full for every launch without a role flag; keep prompts with --permissions, pick auto on `moai cc` with launcher.role_access auto)");
            argv.push("--dangerously-skip-permissions".into());
        }
        // A role session without a flag (`--permissions`, `prompt`, the legacy `session`
        // command) added no note before; only the roleless form did, and keeps doing so.
        Access::Prompt if r.role.is_none() => notes.push("no permission flag: Claude Code starts in the mode the user's and project's settings choose (--permissions, or launcher.role_access prompt for every launch)"),
        Access::Prompt => {}
    }
    // A resume continues an existing conversation (C-745): the flag goes in before the first
    // input would, and a resumed conversation carries no first input of its own.
    if let Some(resume) = &r.resume {
        match resume {
            Resume::Id(id) => {
                clean("resume id", id)?;
                // The id names a session (an id, a name, or a transcript path) — a value that
                // starts with `-` would be a flag on the host's command line, not a name.
                if id.starts_with('-') {
                    return Err("the resume id or name cannot start with `-`: it names a session, never a flag".into());
                }
                argv.push("--resume".into());
                argv.push(id.clone());
            }
            Resume::Picker => argv.push("--resume".into()),
            Resume::Continue => argv.push("--continue".into()),
        }
    }
    // The first input is the last argument, after every option (REQ-7, REQ-8). A resumed
    // conversation already holds the role mode, so it carries no first input.
    if let Some(input) = &r.first_input {
        if r.resume.is_none() {
            clean_input(input)?;
            argv.push(input.clone());
        }
    }
    Ok(argv)
}

/// The note that says a value came from the choice `moai update` saved for the host and role
/// (SPEC-20261119-launcher-reads-models REQ-9): the key path and nothing else of the file.
fn saved_note(host: &str, role: &str) -> &'static str {
    match (host, role) {
        ("glm", "leader") => "model and effort not given on the command line come from launcher.models.glm.leader (saved by moai update)",
        ("glm", _) => "model and effort not given on the command line come from launcher.models.glm.agent (saved by moai update)",
        (_, "leader") => "model and effort not given on the command line come from launcher.models.claude.leader (saved by moai update)",
        _ => "model and effort not given on the command line come from launcher.models.claude.agent (saved by moai update)",
    }
}

/// The note of a launch that took a value from the flat entry: its key path only.
fn flat_note(host: &str) -> &'static str {
    if host == "glm" {
        "model and effort not given on the command line come from launcher.models.glm (saved by moai update)"
    } else {
        "model and effort not given on the command line come from launcher.models.claude (saved by moai update)"
    }
}

/// Fills the model and effort a person did not give (SPEC-20261215-config-models REQ-1 to REQ-5).
/// The role is `agent` for `-a`, the request's role for the legacy `session --role` path, and
/// `leader` for `-l` and a launch without a role flag. The values come from that role's saved
/// entry, else, for the leader, from the flat entry
/// (`model_effort_settings::launch_choice`); with neither, a launch takes the leader defaults in
/// [`claude_argv`] and the other forms take the role row of the default table. The file is read
/// at every call, so a rewritten file is used by the next launch; a saved entry outside the
/// support table refuses the launch with key paths only. The glm host is Claude Code on z.ai: a
/// saved id carries the `zai/` provider prefix, which the z.ai endpoint does not take, so the
/// prefix is removed here (the alias mapping of the environment is unchanged). A flag the person
/// gave stays, and only the other field is filled.
fn apply_saved_choice(r: &SessionRequest) -> Result<(SessionRequest, Vec<&'static str>), String> {
    if !matches!(r.host.as_str(), "claude" | "glm") {
        return Ok((r.clone(), Vec::new()));
    }
    let agent_flag = r.role.is_none() && r.first_input.as_deref() == Some(FIRST_INPUT_AGENT);
    let launched = r.role.is_none() && !agent_flag;
    let role = r
        .role
        .as_deref()
        .unwrap_or(if agent_flag { "agent" } else { "leader" });
    let saved = match user_launcher()? {
        Some(launcher) => {
            crate::model_effort_settings::launch_choice(&launcher, &r.host, role, launched)?
        }
        None => None,
    };
    let (choice, note) = match saved {
        Some((choice, entry)) => {
            let note = match entry {
                crate::model_effort_settings::SavedEntry::Role => saved_note(&r.host, role),
                crate::model_effort_settings::SavedEntry::Flat => flat_note(&r.host),
            };
            (choice, Some(note))
        }
        // [`claude_argv`] applies the leader defaults of a launch.
        None if launched => return Ok((r.clone(), Vec::new())),
        None => match crate::model_effort_settings::default_choice(&r.host, role) {
            Some(choice) => (choice, None),
            None => return Ok((r.clone(), Vec::new())),
        },
    };
    let (filled, used) = fill_from(r, &choice);
    Ok((filled, note.filter(|_| used).into_iter().collect()))
}

/// `r` with the model and effort it lacks taken from `choice`; whether a value was taken.
fn fill_from(
    r: &SessionRequest,
    choice: &crate::model_effort_settings::Choice,
) -> (SessionRequest, bool) {
    let model = if r.host == "glm" {
        choice.model.strip_prefix("zai/").unwrap_or(&choice.model)
    } else {
        choice.model.as_str()
    };
    let mut filled = r.clone();
    let mut used = false;
    if filled.model.is_none() {
        filled.model = Some(model.to_string());
        used = true;
    }
    if filled.effort.is_none() {
        filled.effort = Some(choice.effort.clone());
        used = true;
    }
    (filled, used)
}

/// Composes the host command without running it. Returns
/// `{host, role, name, argv, env_keys, notes, executed:false, host_loaded:false}`.
/// `env_keys` lists variable names only, never values. The glm key is resolved here without
/// recording (REQ-13 of SPEC-20261209-glm-key-rotation) — a display answer.
pub fn compose(r: &SessionRequest) -> Result<Value, String> {
    let (resolved, saved) = apply_saved_choice(r)?;
    let pinned = glm_alias_pinned(&resolved)?;
    compose_resolved(&resolved, saved, None, pinned.as_deref())
}

/// [`compose`] with the glm key a launch already resolved. A real launch passes the pick its
/// one recording read made, so the composition and the lane env reuse exactly that result; a
/// display passes `None` and the read below is made without recording. `pinned` is the alias
/// pin [`glm_alias_pinned`] decided, so the composition and the lane env of one launch share
/// exactly one mapping (REQ-5).
fn compose_resolved(
    r: &SessionRequest,
    saved: Vec<&'static str>,
    glm_key: Option<&GlmKey>,
    pinned: Option<&str>,
) -> Result<Value, String> {
    if let Some(role) = &r.role {
        if !ROLES.contains(&role.as_str()) {
            return Err("role must be leader or agent".into());
        }
    }
    if !HOSTS.contains(&r.host.as_str()) {
        return Err(format!("unknown host {} (claude|glm)", r.host));
    }
    // REQ-10 (SPEC-20261217-glm-alias-model): the claude host keeps its own model settings and
    // refuses the glm-only option, the same shape as the named-key refusal of REQ-16.
    if r.alias_model && r.host != "glm" {
        return Err(
            "--alias-model is a glm feature: the claude host keeps its own model settings".into(),
        );
    }
    // REQ-16 (SPEC-20261209-glm-key-rotation): a launch of another host with `--key` refuses
    // with the named-provider refusal, which never repeats the argument; the glm host passes.
    if r.key.is_some() {
        crate::key_vault::check_named_provider(&r.host)?;
    }
    if let Some(n) = &r.name {
        clean("name", n)?;
    }
    let mut notes = Vec::new();
    notes.extend(saved);
    if r.role.is_none() {
        notes.push(if r.first_input.is_some() {
            "a role flag (-l or -a) names the session, starts it in the bypass unless --permissions is given and hands the host the first input /moai leader or /moai agent (user decision 2026-11-25, SPEC-20261125-agent-team-session-names)"
        } else {
            "no role: a plain host session; no role or session name is added (#2053)"
        });
        if r.resume.is_some() && r.first_input.is_some() {
            notes.push("a resumed conversation takes no first input: the role mode is already in the conversation it continues");
        }
        if r.first_input.as_deref() == Some(FIRST_INPUT_AGENT) {
            notes.push("-a model and effort: --model and --effort, else the choice saved for the agent role (a flat launcher.models entry serves the leader only), else the agent row of the default table (user decision 2026-11-25); no advisor unless --advisor [model] or launcher.advisor asks for one, and none on glm (user decision 2026-11-26)");
        } else {
            notes.push(if ROLELESS_LAUNCHER_DEFAULTS {
            if r.host == "glm" {
                "launcher defaults of glm: model opus, effort medium, unless --model, --effort or a choice saved by moai update say otherwise (user decisions 2026-11-08, 2026-11-24 and 2026-11-30); no advisor unless --advisor or launcher.advisor asks for one (user decision 2026-11-12, #2476)"
            } else {
                "launcher defaults of claude: model opus, effort medium, unless --model, --effort or a choice saved by moai update say otherwise (user decision 2026-11-08: A); no advisor unless --advisor or launcher.advisor asks for one (user decision 2026-11-12, #2476)"
            }
        } else {
            "no model or effort flag without a role; the user's Claude settings apply; no advisor unless --advisor or launcher.advisor asks for one (#2476)"
        });
        }
    }
    // The lane env (SPEC-20261215-lane-foreground) applies on every host; HOST_ENV stays glm only.
    let mut env_keys: Vec<&str> = lane_env(r).map(|(k, _)| k).collect();
    let mut key_source: Option<String> = None;
    // The moved-folder warning of the glm arm (REQ-5, REQ-6 of
    // SPEC-20261202-key-cli-usability): set only when the launch's own vault read fell
    // through to the shared entry; a named or project key answers without it, a stopped
    // launch returns early, and an env key read no vault.
    let mut moved_warning: Option<String> = None;
    // The alias note of the glm arm (REQ-6, SPEC-20261217-glm-alias-model): one runtime
    // sentence built from the pair list, joined after the answer object is built, the same way
    // the moved-folder warning rides on the composed notes.
    let mut alias_note: Option<String> = None;
    // The candidates display of a bound bundle (REQ-16 of SPEC-20261226-glm-key-random-share):
    // the peek a display resolution made, joined onto the answer after it is built.
    let mut display: Option<Value> = None;
    // The notes naming the glm limit variables the launching shell keeps (REQ-14): runtime
    // sentences, joined after the answer object is built like the moved-folder warning.
    let mut limit_notes: Vec<String> = Vec::new();
    let argv = match r.host.as_str() {
        "glm" => {
            let shell = crate::glm_settings::Shell::host();
            // The launch's own resolution when one was made: a real launch recorded its
            // bundle pick once and this composition reuses exactly that result, so the
            // `key_source` and the pinned env name cannot disagree with what the host process
            // gets (REQ-12 of SPEC-20261209-glm-key-rotation). A display resolves here
            // without recording (REQ-13).
            let resolution = match glm_key {
                Some(picked) => picked,
                None => &match glm_token(r.key.as_deref(), false) {
                    Err(b) => return Err(blocked_line(&b)),
                    Ok(None) => {
                        let b = glm_key_absent();
                        return Err(format!("blocked: {}: {} ({})", b.code, b.reason, b.next));
                    }
                    Ok(Some(picked)) => picked,
                },
            };
            let source = &resolution.source;
            // A bundle display names no one key: its candidates answer instead (REQ-16).
            if resolution.candidates.is_none() {
                key_source = Some(source.name());
            }
            display = resolution.candidates.clone();
            // REQ-2, REQ-7: with a vault key the helper is the credential (not yet
            // under cmd); a token the caller exported is passed on and named as
            // outranking it.
            let from_env = *source == KeySource::Env;
            let token_variable = crate::glm_settings::token_variable(from_env, shell);
            notes.push(if from_env {
                "ANTHROPIC_AUTH_TOKEN in this environment outranks the apiKeyHelper; it is passed to the host process only (unset it to use the vault key)"
            } else if token_variable {
                "the key comes from the moai key vault: on Windows it is also passed to the host process as ANTHROPIC_AUTH_TOKEN, because no Windows run has confirmed the apiKeyHelper; Z_AI_API_KEY is passed the same way, for the z.ai MCP server"
            } else {
                "the key comes from the moai key vault: Claude Code reads it through the apiKeyHelper, no ANTHROPIC_AUTH_TOKEN is set; Z_AI_API_KEY is passed to the host process only, for the z.ai MCP server"
            });
            // REQ-5, REQ-6 (SPEC-20261202-key-cli-usability): the moved-folder warning
            // rides only on a launch whose own vault read fell through to the shared
            // entry; a named or project key answers without it, a stopped launch
            // returns above, and an env key read no vault.
            if *source == KeySource::Vault(crate::key_vault::Scope::Shared) {
                moved_warning =
                    crate::key_vault::moved_folder_warning(crate::glm_settings::PROVIDER);
            }
            if std::env::var_os(CALLER_API_KEY_VAR).is_some_and(|v| !v.is_empty()) {
                notes.push("ANTHROPIC_API_KEY in this environment is not passed to the lane: the launcher removes it, so it never reaches the GLM endpoint");
            }
            let mut plain = r.clone();
            if plain.advisor.take().is_some() {
                notes.push(NOTE_ADVISOR_OMITTED_GLM);
            }
            // The key order is the pair order of `glm_env`, so the listing never drifts from it.
            env_keys.extend(
                HOST_ENV
                    .iter()
                    .map(|(k, _)| *k)
                    .chain(glm_env(None, None).into_iter().map(|(k, _)| k)),
            );
            if token_variable {
                env_keys.push(GLM_TOKEN_VAR);
            }
            env_keys.push(GLM_MCP_KEY_VAR);
            // REQ-10 (SPEC-20261209-glm-key-rotation): a named pick or override pins the host
            // process to the key's name — the name only, never a value — and the listing says
            // so; a launch that picked no named key carries no pinned name.
            if source.key_name().is_some() {
                env_keys.push(crate::key_vault::GLM_KEY_NAME_VAR);
            }
            // REQ-12 (SPEC-20261226-glm-key-random-share): the four limit variables every glm
            // launch carries, listed by name; the value is the launcher's default unless the
            // launching shell presets one with a non-empty value, and a kept preset is named
            // in a note (REQ-14). An empty preset counts as unset.
            env_keys.extend(GLM_LIMIT_ENV.iter().map(|(k, _)| *k));
            for (var, default) in GLM_LIMIT_ENV {
                if glm_limit_kept(var).is_some() {
                    limit_notes.push(format!(
                        "{var} keeps the value the launching shell set; the launcher's default \
                         is {default}"
                    ));
                }
            }
            let mut argv = claude_argv(&plain, &mut notes)?;
            // SPEC-20261122-glm-profile REQ-1: this lane alone gets one inline settings object
            // (the pair list and the key-helper command, no credential value); the user's
            // settings files and every other lane stay as they are. It goes right after the
            // program, ahead of any positional input.
            let exe = std::env::current_exe()
                .map_err(|e| format!("cannot find the running moai program: {e}"))?;
            let helper =
                crate::glm_settings::helper_command(&exe, crate::glm_settings::PROVIDER, shell);
            notes.push(if helper.is_some() {
                "--settings: one inline object holds the GLM pair list and an apiKeyHelper that runs `moai key-helper glm`; it applies to this lane only and no settings file is written or changed (SPEC-20261122-glm-profile)"
            } else {
                "--settings: one inline object holds the GLM pair list and no apiKeyHelper, because cmd cannot quote the path of this program safely; it applies to this lane only and no settings file is written or changed (SPEC-20261122-glm-profile)"
            });
            let pairs = glm_env(r.autocompact, pinned);
            alias_note = Some(glm_alias_note(&pairs));
            let pair_refs: Vec<(&str, &str)> =
                pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
            argv.splice(
                1..1,
                [
                    "--settings".to_string(),
                    crate::glm_settings::argument(&pair_refs, &exe, shell),
                ],
            );
            argv
        }
        _ => claude_argv(r, &mut notes)?,
    };
    let mut out = json!({"host": r.host, "role": r.role, "name": r.name, "argv": argv,
        "env_keys": env_keys, "notes": notes, "host_loaded": false, "executed": false});
    // Only a launch that reads a key names its source (#2393 S2); the other hosts' answer
    // keeps its recorded protocol shape.
    if let Some(source) = key_source {
        out["key_source"] = json!(source);
    }
    // The candidates of a bound bundle with their live counts and the picking scheme, beside
    // the source the display names (REQ-16 of SPEC-20261226-glm-key-random-share); a real
    // launch carries none, its answer names the pick it recorded.
    if let Some(peek) = display {
        out["candidates"] = peek["candidates"].clone();
        out["scheme"] = peek["scheme"].clone();
    }
    // The warning is one runtime sentence, so it joins the notes array here instead of the
    // fixed strings the composition collects.
    if let Some(warning) = moved_warning {
        let notes = out["notes"]
            .as_array_mut()
            .expect("the composed notes are an array");
        notes.push(json!(warning));
    }
    if let Some(note) = alias_note {
        let notes = out["notes"]
            .as_array_mut()
            .expect("the composed notes are an array");
        notes.push(json!(note));
    }
    if !limit_notes.is_empty() {
        let notes = out["notes"]
            .as_array_mut()
            .expect("the composed notes are an array");
        for note in limit_notes {
            notes.push(json!(note));
        }
    }
    Ok(out)
}

/// The caller's own Anthropic API key variable. A GLM lane does not use it, and an inherited one
/// is sent to the gateway with the lane's requests (SPEC-20261122-glm-profile REQ-11).
const CALLER_API_KEY_VAR: &str = "ANTHROPIC_API_KEY";

/// The environment of a GLM lane: the pair list, the token variable where the lane gets one
/// (not even a caller's empty one otherwise), the MCP name, which carries the value as before,
/// the picked key's name where a named key was picked or overridden (REQ-10 of
/// SPEC-20261209-glm-key-rotation), and never the caller's API key variable.
fn glm_lane_env(
    command: &mut std::process::Command,
    token: &str,
    source: &KeySource,
    shell: crate::glm_settings::Shell,
    window: Option<u64>,
    pinned: Option<&str>,
) {
    command.envs(glm_env(window, pinned));
    if crate::glm_settings::token_variable(*source == KeySource::Env, shell) {
        command.env(GLM_TOKEN_VAR, token);
    } else {
        command.env_remove(GLM_TOKEN_VAR);
    }
    command.env(GLM_MCP_KEY_VAR, token);
    // REQ-10 (SPEC-20261209-glm-key-rotation): the host process is pinned to the picked key's
    // name, so its helper resolves the entry this launch read for the whole life of the
    // session (D-4), however the vault's turn record moves afterwards. A launch that picked no
    // named key removes an inherited variable, so a stale pin cannot steer the helper to an
    // entry this launch did not read.
    // @cc:careful the key's value never travels under this name — the name only (REQ-17): the
    // helper resolves the entry in the vault itself, and the value keeps travelling only in
    // the two variables above.
    match source.key_name() {
        Some(name) => {
            command.env(crate::key_vault::GLM_KEY_NAME_VAR, name);
        }
        None => {
            command.env_remove(crate::key_vault::GLM_KEY_NAME_VAR);
        }
    }
    command.env_remove(CALLER_API_KEY_VAR);
}

/// The variable the launcher sets on the host process to name the launch's host
/// (SPEC-20261219-card-host-record REQ-1); `card take` and `card verdict` read it.
pub const SESSION_HOST_VAR: &str = "MOAI_SESSION_HOST";

/// Puts the launch's host word (`claude` or `glm`) into the host process environment. The value is
/// no key and no token: it is only the name of the host.
fn host_session_env(command: &mut std::process::Command, host: &str) {
    if matches!(host, "claude" | "glm") {
        command.env(SESSION_HOST_VAR, host);
    }
}

/// Composes and, unless `dry_run`, starts the host and waits for it to exit.
pub fn launch(r: &SessionRequest, dry_run: bool) -> Result<Value, String> {
    // The same request as `compose` uses.
    let (resolved, saved) = apply_saved_choice(r)?;
    let r = &resolved;
    // The alias pin is decided once, here (REQ-5): the composition below and the lane env
    // reuse exactly this mapping, so the host process cannot see another one.
    let pinned = glm_alias_pinned(r)?;
    // The glm key of this launch is resolved once, here (REQ-12 of
    // SPEC-20261209-glm-key-rotation): a real launch records its bundle pick in this one read,
    // and the composition below and the lane env reuse exactly this result — no second read
    // can pin the host process to a name other than the one `key_source` names. A dry run
    // resolves without recording (REQ-13).
    // @cc:careful this is the launch's only recording read: every other consumer of the glm
    // key (`compose`, `key-which`, `key-helper`) resolves without recording.
    let glm_key = if r.host == "glm" {
        match glm_token(r.key.as_deref(), !dry_run) {
            Ok(Some(picked)) => Some(picked),
            Ok(None) => {
                let b = glm_key_absent();
                return Err(format!("blocked: {}: {} ({})", b.code, b.reason, b.next));
            }
            Err(b) => return Err(blocked_line(&b)),
        }
    } else {
        None
    };
    let mut v = compose_resolved(r, saved, glm_key.as_ref(), pinned.as_deref())?;
    if dry_run {
        return Ok(v);
    }
    // The resolution — its live record's guard inside — lives to the end of this function,
    // past `command.status()` below: the lock is held while the host runs, and a guard
    // dropped on any error path leaves none (REQ-3, REQ-5).
    // @cc:careful the guard must stay in a binding that outlives the spawn — a binding
    // inside the glm arm's block would drop before `command.status()` starts the host, and
    // every concurrent launch would then read this session as not live.
    let resolution = glm_key;
    let argv: Vec<String> = serde_json::from_value(v["argv"].clone()).map_err(|_| "argv")?;
    // On Windows only a native `claude.exe` is started, never a `.cmd` or `.bat` file.
    let program = crate::claude::start_program(&argv[0])?;
    let mut command = std::process::Command::new(program);
    command.args(&argv[1..]);
    host_session_env(&mut command, &r.host);
    if r.host == "glm" {
        let resolution = resolution
            .as_ref()
            .expect("the glm host resolved its key above");
        glm_lane_env(
            &mut command,
            &resolution.token,
            &resolution.source,
            crate::glm_settings::Shell::host(),
            r.autocompact,
            pinned.as_deref(),
        );
        // An `env` write lands after the child inherited the caller's environment, so a
        // caller's own CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS loses on this host only.
        command.envs(HOST_ENV);
        // REQ-12, REQ-14 (SPEC-20261226-glm-key-random-share): the four limit variables of
        // every glm session, role-independent — a kept preset of the launching shell stays,
        // an empty one counts as unset and takes the launcher's default. The claude arm
        // adds none of them (REQ-13).
        glm_limit_env(&mut command);
    }
    // The lane env on every host (SPEC-20261215-lane-foreground): only the pairs the caller
    // did not set itself, so the caller's own value wins.
    command.envs(lane_env(r));
    let status = command
        .status()
        .map_err(|e| format!("cannot start {}: {e}", argv[0]))?;
    v["executed"] = json!(true);
    v["exit_code"] = json!(status.code());
    Ok(v)
}

/// SPEC-20261124-identity-home-arg REQ-7: with a symlinked home state folder in the environment
/// HOME the session folder answers as it does with a sound HOME.
#[cfg(all(test, unix))]
mod home_arg_claim_group_tests {
    use super::agent_seq_dir;

    #[test]
    fn home_arg_claim_group_session_agent_seq_dir() {
        crate::identity::linked_home_test::run(
            module_path!(),
            "home_arg_claim_group_session_agent_seq_dir",
            |f| {
                let dir = agent_seq_dir(&f.project).unwrap();
                assert!(dir.ends_with("sessions"), "{}", dir.display());
            },
        );
    }
}

/// SPEC-20261219-card-host-record AC-1 (REQ-1): both hosts get `MOAI_SESSION_HOST` with their own
/// word, and the value is a plain word, never a key.
#[cfg(test)]
mod card_host_env {
    use super::{host_session_env, SESSION_HOST_VAR};

    fn value_of(host: &str) -> Option<String> {
        let mut command = std::process::Command::new("unused");
        host_session_env(&mut command, host);
        command
            .get_envs()
            .find(|(name, _)| *name == SESSION_HOST_VAR)
            .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn card_host_env_names_the_launch_host() {
        assert_eq!(SESSION_HOST_VAR, "MOAI_SESSION_HOST");
        assert_eq!(value_of("claude").as_deref(), Some("claude"));
        assert_eq!(value_of("glm").as_deref(), Some("glm"));
    }

    #[test]
    fn card_host_env_carries_no_other_word() {
        // The launcher only knows the two hosts; any other word is not exported.
        assert_eq!(value_of("codex"), None);
        assert_eq!(value_of(""), None);
    }
}

#[cfg(test)]
mod glm_lane_env_tests {
    use super::{glm_lane_env, KeySource, GLM_TOKEN_VAR};
    use crate::glm_settings::Shell;

    /// What the command does with the token variable: `Some(None)` is a removal.
    fn token_of(source: &KeySource, shell: Shell) -> Option<Option<String>> {
        let mut command = std::process::Command::new("unused");
        glm_lane_env(&mut command, "synthetic", source, shell, None, None);
        let found = command
            .get_envs()
            .find(|(name, _)| *name == GLM_TOKEN_VAR)
            .map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()));
        found
    }

    #[test]
    fn on_cmd_a_vault_key_lane_keeps_the_token_variable() {
        let vault = KeySource::Vault(crate::key_vault::Scope::Shared);
        let kept = Some(Some("synthetic".to_string()));
        assert_eq!(token_of(&vault, Shell::Cmd), kept);
        assert_eq!(token_of(&vault, Shell::Posix), Some(None), "REQ-2");
        assert_eq!(token_of(&KeySource::Env, Shell::Posix), kept);
    }
}

#[cfg(test)]
mod tests {
    use super::{configured_access, Access};
    use serde_json::{json, Map, Value};

    fn launcher(access: Option<&str>) -> Map<String, Value> {
        let mut map = Map::new();
        if let Some(access) = access {
            map.insert("role_access".into(), json!(access));
        }
        map
    }

    /// SPEC-20261211-first-run-choices REQ-9: a saved `auto` or `full` is the bypass on the glm
    /// host, and only `prompt` keeps the prompts there.
    #[test]
    fn glm_never_uses_auto_mode() {
        for (saved, want) in [
            (Some("auto"), Access::Full),
            (Some("full"), Access::Full),
            (Some("prompt"), Access::Prompt),
            (None, Access::Full),
        ] {
            let l = launcher(saved);
            assert_eq!(
                configured_access("glm", Some(&l)).unwrap(),
                want,
                "{saved:?}"
            );
        }
        assert_eq!(configured_access("glm", None).unwrap(), Access::Full);
    }

    /// REQ-10: a plain launch of the Claude host follows the saved value and starts in auto mode
    /// without one (the role runs are decided in the launcher and stay in the bypass, REQ-12).
    #[test]
    fn the_claude_host_follows_the_saved_value_and_defaults_to_auto() {
        for (saved, want) in [
            (Some("auto"), Access::Auto),
            (Some("full"), Access::Full),
            (Some("prompt"), Access::Prompt),
            (None, Access::Auto),
        ] {
            let l = launcher(saved);
            assert_eq!(
                configured_access("claude", Some(&l)).unwrap(),
                want,
                "{saved:?}"
            );
        }
        assert_eq!(configured_access("claude", None).unwrap(), Access::Auto);
    }

    /// A value outside the three words is refused without quoting it.
    #[test]
    fn an_unknown_role_access_is_refused() {
        let l = launcher(Some("everything"));
        let refused = configured_access("claude", Some(&l)).unwrap_err();
        assert!(refused.contains("role_access"), "{refused}");
        assert!(!refused.contains("everything"), "{refused}");
    }
}
