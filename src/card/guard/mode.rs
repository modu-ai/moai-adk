//! The mode of the integration branch guard (SPEC-20261213-integration-guard-modes): `enforce`,
//! the default, or `warn` or `allow` once a user-approved `card guard-mode --apply` wrote the mode
//! record. The record [`MODE_RECORD`] in the common git folder is the only source of the active
//! mode: the profile only declares one. A record that is absent means enforce, and so does one
//! that is no readable regular file of bounded size with known fields, a known mode and the
//! protected ref; [`read`] then names what is wrong with it.
//!
//! [`guard_mode`] is `card guard-mode`, the only writer of the record. [`drift_rule`] is what the
//! landing commands accept in each mode, and [`pending`] what the `moai update` preview says.

use super::{
    common_dir_of, git, is_primary_worktree, read_record, text_of, write_atomically, Env, HEADS,
    INTENT_FILE, ZERO,
};
use crate::card::{drift, landed};
use crate::ledger::{self, LedgerError};
use crate::profile::committers_problem;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The mode record, in the common git folder.
pub const MODE_RECORD: &str = "moai/guard-mode";

/// The most bytes a mode record holds.
const RECORD_LIMIT: u64 = 65_536;

/// The record layout version.
const SCHEMA: u32 = 1;

/// The active mode of the guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Enforce,
    Warn,
    Allow,
}

impl Mode {
    /// The word of the profile and the record.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Enforce => "enforce",
            Mode::Warn => "warn",
            Mode::Allow => "allow",
        }
    }

    fn from_word(word: &str) -> Option<Mode> {
        match word {
            "enforce" => Some(Mode::Enforce),
            "warn" => Some(Mode::Warn),
            "allow" => Some(Mode::Allow),
            _ => None,
        }
    }
}

/// A mode record that can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub mode: Mode,
    /// The committer emails whose fast-forwards pass in `allow`.
    pub committers: Vec<String>,
    /// The tip with outside commits that an apply of `enforce` accepted for the landings.
    pub accepted_tip: Option<String>,
}

/// The record as the file holds it; a field that is unknown, missing or of another type makes it
/// no record.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    schema: u32,
    #[serde(rename = "ref")]
    reference: String,
    mode: String,
    committers: Vec<String>,
    #[serde(default)]
    accepted_tip: Option<String>,
    #[allow(dead_code)] // Kept for a person who reads the record.
    applied_at: String,
    #[allow(dead_code)] // Kept for a person who reads the record.
    permission_reference: String,
}

/// The bytes of the record file, or `None` when there is none. Only a regular file is opened, and
/// no more than one byte over the limit is read.
fn bytes(common: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = common.join(MODE_RECORD);
    let unreadable = |_| "it cannot be read".to_string();
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err("it is not a regular file".to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(unreadable(e)),
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // A link or a pipe put there after the look above is neither followed nor waited for.
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut found = Vec::new();
    options
        .open(&path)
        .and_then(|file| file.take(RECORD_LIMIT + 1).read_to_end(&mut found))
        .map_err(unreadable)?;
    if found.len() as u64 > RECORD_LIMIT {
        return Err(format!("it is larger than {RECORD_LIMIT} bytes"));
    }
    Ok(Some(found))
}

/// The mode record of the repository whose common git folder is `common`, for the protected
/// reference `protected`: `Ok(None)` without a record, and `Err` with what is wrong with one that
/// cannot be used. Both mean enforce.
pub fn read(common: &Path, protected: &str) -> Result<Option<Record>, String> {
    let Some(found) = bytes(common)? else {
        return Ok(None);
    };
    let stored: Stored = serde_json::from_slice(&found)
        .map_err(|_| "it is not a mode record with known fields".to_string())?;
    if stored.schema != SCHEMA {
        return Err(format!("its schema is not {SCHEMA}"));
    }
    let Some(mode) = Mode::from_word(&stored.mode) else {
        return Err("its mode is not enforce, warn or allow".to_string());
    };
    if stored.reference != protected {
        return Err(format!("it names another ref than `{protected}`"));
    }
    if let Some(why) = committers_problem(&stored.mode, &stored.committers) {
        return Err(format!("its committers are not usable: {why}"));
    }
    if stored
        .accepted_tip
        .as_deref()
        .is_some_and(|tip| !is_commit_id(tip))
    {
        return Err("its accepted_tip is not a commit id".to_string());
    }
    Ok(Some(Record {
        mode,
        committers: stored.committers,
        accepted_tip: stored.accepted_tip,
    }))
}

/// A full lower-case commit id.
fn is_commit_id(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The sentence a refusal gets when the record cannot be used.
pub(super) fn unusable(why: &str) -> String {
    format!("The guard mode record `{MODE_RECORD}` cannot be used ({why}), so enforce applies.")
}

// ---- `card guard-mode` ----------------------------------------------------------------------------

/// What `card guard-mode` was given.
pub struct ModeRequest<'a> {
    /// `--apply`: write the mode record; needs the digest and the reference.
    pub apply: bool,
    /// `--plan-digest`: the digest of a preview of the same state.
    pub plan_digest: Option<&'a str>,
    /// `--permission-reference`: the reference of the user's yes.
    pub permission_reference: Option<&'a str>,
}

/// The most outside commits a preview lists.
const OUTSIDE_LISTED: usize = 20;

/// What a preview shows and an apply writes.
struct Plan {
    common: PathBuf,
    /// The full reference the guard record names.
    reference: String,
    /// The record now, or what is wrong with it.
    active: Result<Option<Record>, String>,
    /// The mode and the committers the profile declares.
    mode: Mode,
    committers: Vec<String>,
    /// With a tighten to enforce: the commits no landing brought, newest first, and the tip that
    /// holds them.
    outside: Vec<String>,
    outside_total: usize,
    accepted_tip: Option<String>,
    digest: String,
}

impl Plan {
    /// Whether the apply would change what the guard does.
    fn changes(&self) -> bool {
        let Ok(active) = &self.active else {
            return true;
        };
        let (mode, committers) = active.as_ref().map_or((Mode::Enforce, &[][..]), |r| {
            (r.mode, r.committers.as_slice())
        });
        mode != self.mode || (self.mode == Mode::Allow && committers != self.committers)
    }
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card guard-mode refused: {why}")
}

/// The mode and the committers the profile of `project` declares; no key is enforce.
fn declared(project: &Path) -> Result<(Mode, Vec<String>), String> {
    let (profile, _) = crate::profile::read_profile(project)
        .map_err(|why| refused(format!("the profile cannot be read ({why})")))?;
    let Some(guard) = profile.work_flow.and_then(|w| w.guard) else {
        return Ok((Mode::Enforce, Vec::new()));
    };
    let mode = Mode::from_word(&guard.mode)
        .ok_or_else(|| refused("the profile declares no known mode"))?;
    Ok((mode, guard.committers))
}

/// The commits of the protected branch that no landing brought, their number and the tip that
/// holds them, or `None`: the ledger never moved the branch, it accepts the tip, or the tip does
/// not hold the last landed commit (a rewind stays drift in every mode).
fn outside_commits(
    project: &Path,
    home: &Path,
    full_ref: &str,
) -> Result<Option<(String, Vec<String>, usize)>, String> {
    let branch = full_ref.strip_prefix(HEADS).unwrap_or(full_ref);
    // A branch that is not there has no tip to accept.
    let Ok(tip) = landed::tip_of(project, branch) else {
        return Ok(None);
    };
    let id = ledger::command::project_id_of(project)?;
    let reader = match ledger::open_read_only(home, &id) {
        Ok(reader) => reader,
        Err(LedgerError::Absent) => return Ok(None),
        Err(e) => return Err(refused(e)),
    };
    let Some(want) = drift::expected(reader.conn(), branch)? else {
        return Ok(None);
    };
    let env = Env::Project(project);
    if want.accepted.contains(&tip) || !holds(env, &want.commit, &tip) {
        return Ok(None);
    }
    let range = format!("{}..{tip}", want.commit);
    let out = git(
        env,
        &[
            "--no-replace-objects",
            "log",
            "--no-show-signature",
            "--format=%H %s",
            &range,
            "--",
        ],
    )?;
    if !out.status.success() {
        return Err(refused(
            "git could not list the commits no landing brought; nothing was changed",
        ));
    }
    let all: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (id, subject) = line.split_once(' ')?;
            Some(format!("{} {subject}", id.get(..12)?))
        })
        .collect();
    let total = all.len();
    Ok(Some((
        tip,
        all.into_iter().take(OUTSIDE_LISTED).collect(),
        total,
    )))
}

/// The digest of a plan: the protected ref, the common git folder, the record as it is now, the
/// declaration and the tip the apply would accept, each part length-prefixed.
fn digest_of(plan: &Plan) -> String {
    let common = fs::canonicalize(&plan.common).unwrap_or_else(|_| plan.common.clone());
    let common = common.display().to_string();
    let now = match bytes(&plan.common) {
        Ok(Some(found)) => [b"record:".as_slice(), &found].concat(),
        Ok(None) => b"no record".to_vec(),
        Err(why) => format!("unusable: {why}").into_bytes(),
    };
    let mut hash = Sha256::new();
    let mut add = |part: &[u8]| {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    add(b"moai card guard-mode plan v1");
    add(plan.reference.as_bytes());
    add(common.as_bytes());
    add(&now);
    add(plan.mode.word().as_bytes());
    for committer in &plan.committers {
        add(committer.as_bytes());
    }
    add(b"accepted tip");
    add(plan.accepted_tip.as_deref().unwrap_or("").as_bytes());
    format!("{:x}", hash.finalize())
}

fn plan(project: &Path, home: &Path) -> Result<Plan, String> {
    let common = common_dir_of(project).map_err(refused)?;
    let Some(reference) = read_record(&common) else {
        return Err(refused(
            "there is no guard record, so no branch is protected: install the guard first; \
             nothing was changed",
        ));
    };
    let (mode, committers) = declared(project)?;
    let active = read(&common, &reference);
    // Only a tighten from warn or allow accepts the commits those modes let in.
    let tightens = mode == Mode::Enforce
        && matches!(&active, Ok(Some(record)) if record.mode != Mode::Enforce);
    let mut plan = Plan {
        common,
        reference,
        active,
        mode,
        committers,
        outside: Vec::new(),
        outside_total: 0,
        accepted_tip: None,
        digest: String::new(),
    };
    if tightens {
        if let Some((tip, outside, total)) = outside_commits(project, home, &plan.reference)? {
            plan.accepted_tip = Some(tip);
            plan.outside = outside;
            plan.outside_total = total;
        }
    }
    plan.digest = digest_of(&plan);
    Ok(plan)
}

fn preview_json(project: &Path, plan: &Plan) -> Value {
    let (active, problem) = match &plan.active {
        Ok(record) => (record.as_ref(), None),
        Err(why) => (None, Some(why)),
    };
    let mut out = json!({
        "action": "guard-mode",
        "writes": false,
        "state": if plan.changes() { "change" } else { "current" },
        "ref": plan.reference,
        "worktree": if is_primary_worktree(project) { "primary" } else { "linked" },
        "active": {
            "mode": active.map_or(Mode::Enforce, |r| r.mode).word(),
            "committers": active.map_or(&[][..], |r| &r.committers),
            "accepted_tip": active.and_then(|r| r.accepted_tip.as_deref()),
            "problem": problem,
        },
        "declared": {"mode": plan.mode.word(), "committers": plan.committers},
        "intent_in_flight": intent_in_flight(&plan.common),
        "outside_commits": plan.outside,
        "outside_total": plan.outside_total,
        "accepted_tip": plan.accepted_tip,
    });
    if plan.changes() {
        out["plan_digest"] = json!(plan.digest);
        out["apply"] = json!(format!(
            "moai card guard-mode --apply --plan-digest {} --permission-reference <the user's \
             pick reference>",
            plan.digest
        ));
    }
    out
}

fn intent_in_flight(common: &Path) -> bool {
    fs::symlink_metadata(common.join(INTENT_FILE)).is_ok()
}

/// How the declaration of `project`'s profile differs from the active mode, in words for the
/// `moai update` notice (REQ-17), or `None`: they agree, the worktree is linked (the mode is not
/// applied there), no branch is protected or the profile cannot be read.
pub fn pending(project: &Path) -> Option<String> {
    let common = common_dir_of(project).ok()?;
    let reference = read_record(&common)?;
    if !is_primary_worktree(project) {
        return None;
    }
    let (mode, committers) = declared(project).ok()?;
    let active = read(&common, &reference).ok().flatten();
    let now = active.as_ref().map_or(Mode::Enforce, |r| r.mode);
    if now != mode {
        return Some(format!(
            "the profile declares guard mode {} but the active mode is {}",
            mode.word(),
            now.word()
        ));
    }
    let listed = active.map(|r| r.committers).unwrap_or_default();
    (mode == Mode::Allow && listed != committers).then(|| {
        "the profile lists other committers for guard mode allow than the active record".to_string()
    })
}

/// `card guard-mode`: the preview of the active and the declared mode, which writes nothing, or
/// with `--apply` the write of the mode record from the declaration. The apply needs the digest of
/// a preview of the same state and the reference of the user's yes, runs in the primary worktree
/// only and writes nothing on a refusal (REQ-11 to REQ-14).
pub fn guard_mode(project: &Path, home: &Path, req: &ModeRequest<'_>) -> Result<Value, String> {
    if !req.apply {
        if req.plan_digest.is_some() || req.permission_reference.is_some() {
            return Err(refused(
                "--plan-digest and --permission-reference belong to --apply; the preview takes \
                 none",
            ));
        }
        return Ok(preview_json(project, &plan(project, home)?));
    }
    let Some(digest) = req.plan_digest else {
        return Err(refused(
            "--apply needs --plan-digest from a preview of the same state; nothing was changed",
        ));
    };
    let Some(reference) = req.permission_reference.filter(|r| drift::reference_ok(r)) else {
        return Err(refused(
            "--apply needs --permission-reference, the reference of the user's yes: 1 to 80 \
             letters, digits or . _ : / -; nothing was changed",
        ));
    };
    if !is_primary_worktree(project) {
        return Err(refused(
            "this is a linked worktree: the mode is changed from the primary worktree only; \
             nothing was changed",
        ));
    }
    let plan = plan(project, home)?;
    if intent_in_flight(&plan.common) {
        return Err(refused(format!(
            "a landing is in flight (the file {INTENT_FILE} exists): apply after it ends; \
             nothing was changed"
        )));
    }
    if !plan.changes() {
        return Err(refused(
            "the declared mode is already active; nothing was changed",
        ));
    }
    if plan.digest != digest {
        return Err(refused(
            "the plan digest is not the digest of the state now (the record, the declaration or \
             the tip changed since the preview): run the preview again; nothing was changed",
        ));
    }
    let record = Written {
        schema: SCHEMA,
        reference: &plan.reference,
        mode: plan.mode.word(),
        committers: &plan.committers,
        accepted_tip: plan.accepted_tip.as_deref(),
        applied_at: crate::audit::utc_now(),
        permission_reference: reference,
    };
    let text = serde_json::to_string(&record).map_err(refused)? + "\n";
    write_atomically(&plan.common.join(MODE_RECORD), text.as_bytes(), false).map_err(refused)?;
    Ok(json!({
        "action": "guard-mode",
        "applied": true,
        "writes": true,
        "ref": plan.reference,
        "mode": plan.mode.word(),
        "committers": plan.committers,
        "accepted_tip": plan.accepted_tip,
        "record": plan.common.join(MODE_RECORD).display().to_string(),
        "permission_reference": reference,
    }))
}

/// [`Stored`] as the apply writes it.
#[derive(Serialize)]
struct Written<'a> {
    schema: u32,
    #[serde(rename = "ref")]
    reference: &'a str,
    mode: &'a str,
    committers: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    accepted_tip: Option<&'a str>,
    applied_at: String,
    permission_reference: &'a str,
}

// ---- the drift rule of the landing commands -------------------------------------------------------

/// Whether the active mode of the repository of `project` lets the landing commands go on from
/// `tip`, a tip the ledger's own rule calls drift; `last` is the last landed commit of the branch
/// `full_ref`. The tip must hold `last` in every mode: warn then takes it, allow when every commit
/// after `last` is by a listed committer, and enforce only when it is the record's accepted tip.
/// `Err(None)` where the mode is enforce and says nothing more, `Err(Some)` with the failed rule
/// of warn or allow.
pub fn drift_rule(
    project: &Path,
    full_ref: &str,
    last: &str,
    tip: &str,
) -> Result<(), Option<String>> {
    let common = common_dir_of(project).map_err(|_| None)?;
    let Ok(Some(record)) = read(&common, full_ref) else {
        return Err(None);
    };
    let env = Env::Project(project);
    if record.mode == Mode::Enforce {
        let accepted = record.accepted_tip.as_deref() == Some(tip) && holds(env, last, tip);
        return if accepted { Ok(()) } else { Err(None) };
    }
    let failed = |why: String| {
        Some(format!(
            "the guard mode is {}, and the tip does not meet its drift rule: {why}",
            record.mode.word()
        ))
    };
    if !holds(env, last, tip) {
        return Err(failed(
            "the tip does not hold the last landed commit".to_string(),
        ));
    }
    if record.mode == Mode::Allow {
        all_listed(env, last, tip, &record.committers).map_err(failed)?;
    }
    Ok(())
}

// ---- what warn and allow ask git ----------------------------------------------------------------
//
// Every question here is asked without replace refs, so none of them can lend a commit another
// committer or make it look like a descendant.

/// Whether `old` is an ancestor of `new`; a question git cannot answer is a no.
fn holds(env: Env<'_>, old: &str, new: &str) -> bool {
    git(
        env,
        &[
            "--no-replace-objects",
            "merge-base",
            "--is-ancestor",
            old,
            new,
        ],
    )
    .is_ok_and(|out| out.status.success())
}

/// The number of commits of `to` that are not in `from`, when the committer of every one of them
/// is listed; otherwise the condition that failed. No commit at all, or a list git cannot give, is
/// a failed condition too.
fn all_listed(env: Env<'_>, from: &str, to: &str, committers: &[String]) -> Result<usize, String> {
    let unread = || "the committers of the new commits cannot be read".to_string();
    let range = format!("{from}..{to}");
    // The committer as the commit holds it (`%ce`): a `.mailmap` does not rewrite it.
    let out = git(
        env,
        &[
            "--no-replace-objects",
            "log",
            "--no-show-signature",
            "--format=%H %ce",
            &range,
            "--",
        ],
    )
    .map_err(|_| unread())?;
    if !out.status.success() {
        return Err(unread());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut count = 0;
    for line in text.split_terminator('\n') {
        let (id, email) = line.split_once(' ').ok_or_else(unread)?;
        if !committers.iter().any(|listed| listed == email) {
            return Err(format!(
                "commit {} is by a committer that is not listed",
                id.get(..7).ok_or_else(unread)?
            ));
        }
        count += 1;
    }
    if count == 0 {
        return Err(unread());
    }
    Ok(count)
}

/// Whether the `allow` list lets through a move of the protected branch from `current` to `new`
/// that enforce refuses: only a fast-forward whose every new commit a listed committer made, asked
/// outside an agent session. Answers the number of new commits, or the condition that failed.
pub(super) fn listed_move(
    env: Env<'_>,
    current: Option<&str>,
    new: &str,
    committers: &[String],
) -> Result<usize, String> {
    if std::env::var_os("CLAUDECODE").is_some() {
        return Err(
            "`CLAUDECODE` is set, and an agent session moves the branch with `moai card land`"
                .to_string(),
        );
    }
    if new == ZERO {
        return Err("a deletion is never on the list".to_string());
    }
    let Some(current) = current else {
        return Err("the branch does not exist yet, and only a fast-forward passes".to_string());
    };
    if !holds(env, current, new) {
        return Err("the move is not a fast-forward".to_string());
    }
    all_listed(env, current, new, committers)
}

/// The line `warn` writes for a move of the protected branch `protected` that enforce refuses for
/// `why`: the move, and for one that is no fast-forward the number of commits it drops.
pub(super) fn warning(
    env: Env<'_>,
    why: &str,
    protected: &str,
    current: Option<&str>,
    new: &str,
) -> String {
    let branch = protected.strip_prefix(HEADS).unwrap_or(protected);
    let old = current.unwrap_or(ZERO);
    let dropped = current
        .filter(|cur| new != ZERO && !holds(env, cur, new))
        .and_then(|cur| {
            let range = format!("{new}..{cur}");
            let out = git(
                env,
                &["--no-replace-objects", "rev-list", "--count", &range, "--"],
            )
            .ok()?;
            out.status
                .success()
                .then(|| format!(" ({} commit(s) dropped)", text_of(&out)))
        })
        .unwrap_or_default();
    format!(
        "moai ref guard warning (guard mode warn): allowed, but enforce would refuse: {why}. \
         {}..{} on {branch}{dropped}. See moai card guard-mode.",
        short(old),
        short(new)
    )
}

/// The line `allow` writes for `count` new commits its list let through.
pub(super) fn allowed_line(count: usize, protected: &str) -> String {
    let branch = protected.strip_prefix(HEADS).unwrap_or(protected);
    format!("moai ref guard: allowed by the allow list: {count} commit(s) on {branch}.")
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}
