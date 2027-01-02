//! What starts a worktree cleanup (SPEC-20261123-worktree-slots REQ-11, REQ-12;
//! SPEC-20261123-landing-cleanup-real-clock).
//!
//! The cleanup itself is [`crate::worktree_gc`]: this module only names which worktrees to
//! hand it and runs its plan, then its apply on the plan's own digest. It never widens what the
//! plan may remove, so the safe criteria and the fixed slots keep their effect, and so does the
//! preserved `.claude/worktrees/` folder, with one exception: a landing hands the plan the pairs
//! of worktree path and branch that reservation rows of the closed card name
//! (SPEC-20261209-card-land-removes-card-worktree), and a worktree directly in that folder that a
//! pair proves kit-made is judged for removal under every guard of the plan; any other worktree
//! of the folder is kept. A verdict hands no pair and removes no worktree of the folder.
//!
//! Two things start it:
//!
//! - a landing: [`run`] with [`Trigger::Landing`], called by `card land` after the card closed,
//!   for the worktrees the card's reservations named. The card is closed, so every reservation of
//!   it has ended: for those worktrees the plan drops the recent-change window and the
//!   empty-worktree guard (a lane lands within hours of its last change, and a closed card never
//!   comes back to this trigger). A claim of another card, a process inside, a dirty or unmerged
//!   tree and the other reasons still keep a worktree;
//! - a verdict: [`run`] with [`Trigger::Verdict`], which `card verdict` reaches through
//!   [`crate::card::cleanup::run_verdict`] after it recorded the verdict
//!   (SPEC-20261205-verdict-worktree-cleanup REQ-1). Beside the card's reservations it names the
//!   audit worktrees the registration file ([`audit_registrations`]) records, and for those the
//!   plan also drops the recent-change window and the empty-worktree guard: they were made for
//!   this audit. A claim of another card, a process inside, a dirty or unmerged tree and the
//!   other reasons still keep a worktree.
//!
//! Both also read the queue the `reference-transaction` hook fills ([`QUEUE_FILE`]): one line
//! per deleted branch. A line is a hint. The ref is read again, a ref that exists is dropped,
//! and for a ref that is gone the worktrees of the cards that held that branch are added. Those
//! worktrees keep the normal window. A line whose worktree was skipped for a temporary reason
//! (`TEMPORARY`) is written back, so a later run sees it again; every other line is used up.
//!
//! The queue is taken by a rename, so a hook that appends meanwhile writes a new queue. A taken
//! file that a run left behind (it died before it finished) is read by the next run. A line a
//! hook wrote into the taken file after it was read goes back to the queue.
//!
//! SPEC-20261204-worktree-gc-moai-evidence (REQ-5, REQ-8, D-5): every run adds one bounded
//! trim-only sweep pass over the preserved place (`<primary>/.claude/worktrees/`) after the
//! own-card pass, on the existing trim machinery (`Pace::trim_place` together with
//! [`Pace::claude_place_only`], which bounds the listing to the place's direct children) and
//! under the same automatic permission reference. Only the cargo build folders the trim
//! boundary names are freed; every guard of the plan and its apply holds; and the sweep marks
//! nothing `settled`, so the recent-change window stays in force — a worktree a lane still
//! works in looks fresh and is kept. The sweep also skips, with the reason `open_card`, a
//! worktree that a reservation row of a card that is not done names by path or by branch, in
//! any reservation status (the closing card of a landing excepted). The sweep's answer sits
//! under the run's `sweep` key:
//! per-worktree action, reasons and status, and the bytes and files the pass freed (REQ-8). A
//! problem in the sweep is that key's `error`, never the run's: the own-card pass has already
//! acted when the sweep runs. The next landing's sweep is the retry of a trim this one refused,
//! as a queue line is the retry of a removal.
//!
//! A cleanup never fails the call that started it: [`run`] answers a value, and a problem is its
//! `error` key.

use crate::ledger::reservation;
use crate::worktree_gc::{self, Pace};
use crate::worktree_slot;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Result<T> = std::result::Result<T, String>;

/// The queue the hook appends to, relative to the common git folder.
pub const QUEUE_FILE: &str = "moai/worktree-cleanup-queue";
/// Test seam: the current time in Unix seconds instead of the clock.
pub const NOW_SEAM: &str = "MOAI_WORKTREE_CLEANUP_NOW_UNIX";
/// Name prefix of the file a run takes the queue into.
const DRAINING_PREFIX: &str = "worktree-cleanup-queue.draining-";
/// Reasons that pass by themselves: time, a process that ends, a claim that is released. A queue
/// line whose worktree was skipped only for reasons of this list goes back to the queue; a dirty
/// or unmerged worktree, a preserved or fixed one and the rest are lasting, and their line is
/// used up, also when a temporary reason holds beside them.
const TEMPORARY: &[&str] = &[
    "recent_change",
    "empty_worktree",
    "process_in_use",
    "process_check_unavailable",
    "file_open_in_use",
    "open_file_check_unavailable",
    "live_claim",
    "claim_check_unavailable",
    "budget_spent",
];

/// True when `word` is a reason that passes by itself (see `TEMPORARY`).
pub fn is_temporary(word: &str) -> bool {
    TEMPORARY.contains(&word)
}

/// True when `detail` is an apply's refusal for one temporary reason: `refused: <word>` and
/// nothing after the word. A longer refusal names what blocked it, and a path may hold a reason
/// word by accident.
pub fn is_temporary_refusal(detail: &str) -> bool {
    detail.strip_prefix("refused: ").is_some_and(is_temporary)
}

/// The path a reservation names, as an absolute path without a trailing separator. A relative
/// path is read against the primary checkout (the project root), never against the folder the
/// process happens to run in, so the same ledger gives the same answer from any folder.
pub fn reserved_path(primary: &Path, named: &str) -> PathBuf {
    let path = PathBuf::from(named);
    let absolute = if path.is_absolute() {
        path
    } else {
        primary.join(path)
    };
    // Collecting the components drops a trailing separator, which would make `lstat` follow a link.
    absolute.components().collect()
}

/// True when the last element of `path` is a link. A link in a parent folder is fine (macOS keeps
/// `/tmp` and `/var` behind links); only the element the cleanup would remove is refused.
pub fn last_element_is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// The file registering a card's audit worktree (SPEC-20261205-verdict-worktree-cleanup REQ-5):
/// `<project>/.moai/audit-worktrees/C-<id>.json`, holding one object
/// `{"path": "<absolute worktree path>"}` — the shape `tests/card/card_verdict_cli.rs` pins. One
/// path per file; the next registration overwrites it. The folder is
/// [`crate::state_root::MOAI_DIR`] beside the project, not the project's resolved state folder:
/// the registration the creation writes and the verdict's read must name the same file whatever
/// earlier state folder the project still holds.
pub fn audit_registration_path(project: &Path, card_id: i64) -> PathBuf {
    project
        .join(crate::state_root::MOAI_DIR)
        .join("audit-worktrees")
        .join(format!("C-{card_id}.json"))
}

/// The audit worktree paths the card's registration file records. A missing or malformed file, a
/// file that is not a regular file and a record without a path answer an empty list: knowing
/// nothing removes nothing, the safe direction of every cleanup here. A link is never followed.
pub fn audit_registrations(project: &Path, card_id: i64) -> Vec<String> {
    let file = audit_registration_path(project, card_id);
    // Only a regular file is read: a link is not followed (it may name anything), and reading a
    // FIFO would wait for a writer that never comes.
    if !fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
        return Vec::new();
    }
    let Ok(bytes) = fs::read(&file) else {
        return Vec::new();
    };
    let Ok(record) = serde_json::from_slice::<Value>(&bytes) else {
        return Vec::new();
    };
    match record["path"].as_str() {
        Some(p) if !p.is_empty() => vec![p.to_string()],
        _ => Vec::new(),
    }
}

/// What started the cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Landing,
    Verdict,
}

impl Trigger {
    fn word(self) -> &'static str {
        match self {
            Trigger::Landing => "landing",
            Trigger::Verdict => "verdict",
        }
    }
}

/// One cleanup: the card whose worktrees to clean and the integration ref the plan measures
/// "merged" against.
pub struct Request<'a> {
    pub card_id: i64,
    pub integration_ref: &'a str,
    pub trigger: Trigger,
}

/// Runs the cleanup for the card and the queue. Never fails: the answer says what was planned
/// and what was done, or carries an `error`.
pub fn run(project: &Path, home: &Path, req: &Request<'_>) -> Value {
    run_with(project, home, req, true)
}

/// [`run`] without the sweep pass: the own-card pass and the queue only, `sweep` stays `null`
/// (SPEC-20261218-cleanup-sizing REQ-1). The executor of several pending requests takes this for
/// each request and then runs [`sweep_run`] once for the whole run.
pub fn run_without_sweep(project: &Path, home: &Path, req: &Request<'_>) -> Value {
    run_with(project, home, req, false)
}

fn run_with(project: &Path, home: &Path, req: &Request<'_>, sweep: bool) -> Value {
    match try_run(project, home, req, sweep) {
        Ok(v) => v,
        Err(error) => json!({
            "trigger": req.trigger.word(), "applied": false, "worktrees": [], "error": error,
        }),
    }
}

/// True when the answer of [`run`] says it removed or trimmed something — in the own-card pass
/// or in the sweep pass.
pub fn wrote(answer: &Value) -> bool {
    let acted = |list: Option<&Vec<Value>>| {
        list.is_some_and(|list| {
            list.iter()
                .any(|w| matches!(w["status"].as_str(), Some("removed" | "trimmed")))
        })
    };
    acted(answer["worktrees"].as_array()) || acted(answer["sweep"]["worktrees"].as_array())
}

fn now_seam() -> Option<u64> {
    std::env::var(NOW_SEAM).ok()?.trim().parse().ok()
}

/// The queue taken out of the way, so a hook appending now writes a new queue and loses no line.
struct Taken {
    queue: PathBuf,
    /// Every taken file, with the number of bytes of it that were read.
    files: Vec<(PathBuf, usize)>,
    /// What was read, kept as it was written, for a run that does not finish.
    text: String,
    refs: Vec<String>,
}

fn lines_of(bytes: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(bytes).into_owned();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// Puts `text` at the end of the queue file, creating it. It never replaces the file, so a queue a
/// hook created in the meantime keeps its lines.
fn append_to(queue: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = queue.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(queue)?
        .write_all(text.as_bytes())
}

/// A taken file that could not be read goes back under the queue name, unless a queue exists
/// again: a link cannot replace it. Then the file stays as it is, and the next run reads it.
fn restore_unread(taken: &Path, queue: &Path) {
    if fs::hard_link(taken, queue).is_ok() {
        let _ = fs::remove_file(taken);
    }
}

fn take_queue(common: &Path) -> Result<Option<Taken>> {
    let queue = common.join(QUEUE_FILE);
    let dir = queue.parent().unwrap_or(common).to_path_buf();
    let mut files: Vec<(PathBuf, usize)> = Vec::new();
    let mut text = String::new();

    // Files a run left behind: it died between taking the queue and finishing.
    let mut left: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with(DRAINING_PREFIX))
                .map(|e| e.path())
                .filter(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_file()))
                .collect()
        })
        .unwrap_or_default();
    left.sort();
    for path in left {
        let bytes = fs::read(&path).map_err(|e| {
            format!("a cleanup queue file left by an earlier run could not be read: {e}")
        })?;
        text.push_str(&lines_of(&bytes));
        files.push((path, bytes.len()));
    }

    // A name no other run uses, so a taken file is never replaced.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let own = dir.join(format!("{DRAINING_PREFIX}{}-{nanos}", std::process::id()));
    match fs::rename(&queue, &own) {
        Ok(()) => match fs::read(&own) {
            Ok(bytes) => {
                text.push_str(&lines_of(&bytes));
                files.push((own, bytes.len()));
            }
            Err(e) => {
                restore_unread(&own, &queue);
                return Err(format!("the cleanup queue could not be read: {e}"));
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("the cleanup queue could not be taken: {e}")),
    }
    if files.is_empty() {
        return Ok(None);
    }
    let mut refs: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("refs/heads/") && l.len() > "refs/heads/".len())
        .map(str::to_string)
        .collect();
    refs.sort();
    refs.dedup();
    Ok(Some(Taken {
        queue,
        files,
        text,
        refs,
    }))
}

impl Taken {
    /// The run is over. `keep` names the lines to put back (`None`: the run did not finish, so
    /// every line goes back); a line a hook wrote into a taken file after it was read goes back
    /// too. The taken files are removed only after the queue holds what goes back; if that write
    /// fails they stay, and the next run reads them.
    fn finish(self, keep: Option<&[String]>) {
        let mut back = match keep {
            None => self.text.clone(),
            Some(lines) => lines.iter().map(|l| format!("{l}\n")).collect(),
        };
        for (path, read) in &self.files {
            if let Ok(now) = fs::read(path) {
                if now.len() > *read {
                    back.push_str(&lines_of(&now[*read..]));
                }
            }
        }
        if !back.is_empty() && append_to(&self.queue, &back).is_err() {
            return;
        }
        for (path, _) in &self.files {
            let _ = fs::remove_file(path);
        }
    }
}

fn try_run(project: &Path, home: &Path, req: &Request<'_>, sweep: bool) -> Result<Value> {
    let common = worktree_slot::common_dir(project)?;
    let primary = worktree_slot::primary_of(&common)?;
    let taken = take_queue(&common)?;
    let outcome = clean(
        project,
        home,
        req,
        &primary,
        taken.as_ref().map(|t| &t.refs[..]),
        sweep,
    );
    match (taken, outcome) {
        (Some(t), Ok((answer, keep))) => {
            t.finish(Some(&keep));
            Ok(answer)
        }
        (Some(t), Err(e)) => {
            t.finish(None);
            Err(e)
        }
        (None, outcome) => outcome.map(|(answer, _)| answer),
    }
}

/// The answer and the queue lines to put back.
fn clean(
    project: &Path,
    home: &Path,
    req: &Request<'_>,
    primary: &Path,
    queued: Option<&[String]>,
    sweep: bool,
) -> Result<(Value, Vec<String>)> {
    let id = crate::project_id::read(project)?.ok_or("the project has no profile, so no ledger")?;
    let read = crate::ledger::open_read_only(home, &id).map_err(|e| e.to_string())?;
    let conn = read.conn();
    let own: Vec<String> =
        reservation::worktrees_of_card(conn, req.card_id).map_err(|e| e.to_string())?;
    let audit_named: Vec<String> = if req.trigger == Trigger::Verdict {
        audit_registrations(project, req.card_id)
    } else {
        Vec::new()
    };
    let mut wanted: Vec<String> = own.clone();
    // A verdict also names the audit worktrees the registration file records (the verdict command
    // and the kit's own creation write it), whatever the reservations say.
    wanted.extend(audit_named.iter().cloned());
    // The queue: a ref that is still there was only a pack or a move, so its line is dropped.
    let mut gone = Vec::new();
    let mut still_there = Vec::new();
    // For each ref that is gone, the worktrees its cards held.
    let mut held_by: Vec<(String, Vec<String>)> = Vec::new();
    for full in queued.unwrap_or_default() {
        let exists = worktree_gc::git_out(
            project,
            &["rev-parse", "--verify", "--quiet", "--end-of-options", full],
        )
        .is_some();
        if exists {
            still_there.push(full.clone());
            continue;
        }
        gone.push(full.clone());
        let short = full.strip_prefix("refs/heads/").unwrap_or(full);
        let mut worktrees = Vec::new();
        for card in reservation::cards_of_branch(conn, short).map_err(|e| e.to_string())? {
            worktrees
                .extend(reservation::worktrees_of_card(conn, card).map_err(|e| e.to_string())?);
        }
        wanted.extend(worktrees.iter().cloned());
        held_by.push((full.clone(), worktrees));
    }
    wanted.sort();
    wanted.dedup();

    // Only a registered linked worktree of this clone goes to the plan; the rest are named.
    let linked = worktree_slot::linked(primary)?;
    let registered = |w: &str| -> Option<PathBuf> {
        let p = reserved_path(primary, w);
        // A path whose last element is a link names no worktree of its own: removing "it" would
        // remove what the link points at.
        if last_element_is_link(&p) {
            return None;
        }
        linked
            .iter()
            .find(|e| worktree_slot::same(&e.path, &p))
            .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
    };
    let mut paths = Vec::new();
    let mut unregistered = Vec::new();
    for w in &wanted {
        match registered(w) {
            Some(p) => paths.push(p),
            None => unregistered.push(w.clone()),
        }
    }
    paths.sort();
    paths.dedup();
    // A landing closed the card: its own worktrees are settled (no reservation of it is left). A
    // verdict settles the registered audit worktrees the same way (SPEC-20261205-verdict-worktree-
    // cleanup REQ-1): they were made for the audit this verdict records, so the recent-change
    // window and the empty-worktree guard do not keep them.
    let mut settled: Vec<PathBuf> = match req.trigger {
        Trigger::Landing => own.iter().filter_map(|w| registered(w)).collect(),
        Trigger::Verdict => audit_named.iter().filter_map(|w| registered(w)).collect(),
    };
    settled.sort();
    settled.dedup();

    // SPEC-20261209-card-land-removes-card-worktree REQ-2, D-2: a landing hands the plan the pairs
    // of worktree path and branch that reservation rows of the closed card name (every generation
    // and status), so the plan can prove a worktree of the preserved place kit-made. Only a row
    // that carries both a worktree and a branch counts, and only a path `registered` accepts (git
    // lists it, no link at its last element). A verdict hands none: it removes no place worktree
    // (REQ-12), and a plan without pairs treats the place exactly as before.
    let place_removal: Option<Vec<(PathBuf, String)>> = match req.trigger {
        Trigger::Landing => {
            let rows = reservation::history(conn, req.card_id).map_err(|e| e.to_string())?;
            let mut pairs: Vec<(PathBuf, String)> = Vec::new();
            for row in &rows {
                let Some(worktree) = row.worktree.as_deref() else {
                    continue;
                };
                let Some(branch) = row.branch.as_deref() else {
                    continue;
                };
                let short = branch.strip_prefix("refs/heads/").unwrap_or(branch);
                if short.is_empty() {
                    continue;
                }
                if let Some(path) = registered(worktree) {
                    pairs.push((path, short.to_string()));
                }
            }
            pairs.sort();
            pairs.dedup();
            Some(pairs)
        }
        Trigger::Verdict => None,
    };
    // REQ-11, D-5: what the sweep must leave alone. Read here, from the ledger this run already
    // opened, so the sweep resolves no HOME of its own. A landing leaves out the closing card
    // itself: its own worktrees are the own-card pass's, and it is done in every real landing.
    // A run that leaves the sweep to [`sweep_run`] builds no guard here.
    let except: Vec<i64> = if req.trigger == Trigger::Landing {
        vec![req.card_id]
    } else {
        Vec::new()
    };
    let guard = sweep.then(|| SweepGuard {
        primary: primary.to_path_buf(),
        names: open_card_names(conn, primary, &except),
    });
    let reference = permission_reference(req.trigger, req.card_id);

    let mut answer = json!({
        "trigger": req.trigger.word(),
        "integration_ref": req.integration_ref,
        "queue": {"gone": gone, "still_there": still_there},
        "not_a_worktree": unregistered,
        "worktrees": [],
        "plan_digest": Value::Null,
        "applied": false,
        "error": Value::Null,
        "sweep": Value::Null,
    });
    let recent = Duration::from_secs(worktree_gc::DEFAULT_RECENT_MINUTES * 60);
    let budget = Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS);
    let now = now_seam();
    if paths.is_empty() {
        // No worktree of the card and nothing queued: the sweep is still this run's pass over
        // the preserved place, and the next landing's sweep is a refused trim's retry.
        if let Some(guard) = &guard {
            answer["sweep"] = sweep_pass(
                project,
                home,
                req.integration_ref,
                &reference,
                recent,
                budget,
                now,
                guard,
            );
        }
        return Ok((answer, Vec::new()));
    }
    let pace = Pace {
        only: paths.clone(),
        place_removal,
        ..Pace::default()
    };
    let plan = worktree_gc::plan_settled(
        project,
        req.integration_ref,
        recent,
        budget,
        now,
        false,
        &pace,
        &settled,
        Some(home),
    )?;
    let digest = plan["plan_digest"]
        .as_str()
        .ok_or("the plan carries no digest")?
        .to_string();
    let candidates = plan["candidates"].as_array().cloned().unwrap_or_default();
    let acts = candidates
        .iter()
        .any(|c| matches!(c["action"].as_str(), Some("remove" | "trim")));
    let mut results: Vec<Value> = Vec::new();
    if acts {
        // The apply recomputes the plan and refuses unless its digest is the one just read.
        let applied = worktree_gc::apply_settled(
            project,
            req.integration_ref,
            recent,
            budget,
            now,
            &pace,
            &settled,
            Some(home),
            &digest,
            &permission_reference(req.trigger, req.card_id),
        )?;
        results = applied["results"].as_array().cloned().unwrap_or_default();
    }
    answer["worktrees"] = Value::Array(
        candidates
            .iter()
            .map(|c| {
                let path = c["path"].clone();
                let done = results.iter().find(|r| r["path"] == path);
                let mut row = json!({
                    "path": path,
                    "action": c["action"],
                    "reasons": c["reasons"],
                    "status": done.map_or(json!("not_acted"), |r| r["status"].clone()),
                    "detail": done.map_or(Value::Null, |r| r["detail"].clone()),
                });
                // SPEC-20261231-landing-cleanup-same-rules Plan 6: what the census kept (up to
                // five paths) and what the apply moves, for the step rows and the answer's
                // reader. A verdict's answer stays as it was (REQ-12).
                if req.trigger == Trigger::Landing {
                    row["kept_files"] = c["ignored_kept"].clone();
                    row["evidence_moves"] = c["evidence_moves"].clone();
                }
                row
            })
            .collect(),
    );
    answer["plan_digest"] = json!(digest);
    answer["applied"] = json!(acts);
    // REQ-5: the sweep runs whatever the own-card pass decided (see the module doc).
    if let Some(guard) = &guard {
        answer["sweep"] = sweep_pass(
            project,
            home,
            req.integration_ref,
            &reference,
            recent,
            budget,
            now,
            guard,
        );
    }

    // A queue line goes back when one of its worktrees was skipped for a temporary reason.
    let primary_real = fs::canonicalize(primary).unwrap_or_else(|_| primary.to_path_buf());
    let temporary = |path: &Path| -> bool {
        let shown = json!(worktree_gc::shown(path, &primary_real));
        let skipped = candidates.iter().any(|c| {
            c["path"] == shown
                && c["action"] == "skip"
                // One lasting reason keeps the worktree whatever else holds, so every reason
                // must be a temporary one.
                && c["reasons"].as_array().is_some_and(|r| {
                    !r.is_empty() && r.iter().all(|x| TEMPORARY.iter().any(|t| x == t))
                })
        });
        let refused = results.iter().any(|r| {
            r["path"] == shown
                && r["status"] != "removed"
                && r["status"] != "trimmed"
                && r["detail"].as_str().is_some_and(is_temporary_refusal)
        });
        skipped || refused
    };
    let keep: Vec<String> = held_by
        .iter()
        .filter(|(_, worktrees)| {
            worktrees
                .iter()
                .filter_map(|w| registered(w))
                .any(|p| temporary(&p))
        })
        .map(|(full, _)| full.clone())
        .collect();
    Ok((answer, keep))
}

/// What the sweep must leave alone (SPEC-20261209-card-land-removes-card-worktree REQ-11, D-5):
/// the primary checkout the candidate paths are shown against, and the worktrees and branches
/// that reservation rows of cards that are not done name. `names` is `Err` when the rows could
/// not be read, and then the sweep trims nothing.
struct SweepGuard {
    primary: PathBuf,
    names: Result<OpenNames>,
}

/// The worktree paths (resolved against the primary checkout) and the branches (short names) that
/// reservation rows of cards that are not done name, in any reservation status.
struct OpenNames {
    worktrees: Vec<PathBuf>,
    branches: Vec<String>,
}

impl OpenNames {
    /// True when a candidate of a plan (`path` shown against `primary`, `branch` a short name or
    /// null) is named by path or by branch.
    fn names(&self, primary: &Path, candidate: &Value) -> bool {
        let path = primary.join(candidate["path"].as_str().unwrap_or_default());
        let path = fs::canonicalize(&path).unwrap_or(path);
        self.worktrees.contains(&path)
            || candidate["branch"]
                .as_str()
                .is_some_and(|branch| self.branches.iter().any(|named| named == branch))
    }
}

/// Reads [`OpenNames`] from the ledger the run has open: every reservation row, in any status, of
/// a card whose state is not `done`, leaving out the cards in `except` (the cards of a landing:
/// their own worktrees are the own-card pass's). A read that fails is an `Err`, never an empty
/// answer.
fn open_card_names(
    conn: &rusqlite::Connection,
    primary: &Path,
    except: &[i64],
) -> Result<OpenNames> {
    let mut stmt = conn
        .prepare(
            "SELECT r.card_id, r.worktree, r.branch FROM reservation r \
             JOIN card c ON c.card_id = r.card_id \
             WHERE c.state <> 'done' \
             AND (r.worktree IS NOT NULL OR r.branch IS NOT NULL)",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut worktrees = Vec::new();
    let mut branches = Vec::new();
    for (card, worktree, branch) in rows {
        if except.contains(&card) {
            continue;
        }
        if let Some(w) = worktree {
            let path = reserved_path(primary, &w);
            worktrees.push(fs::canonicalize(&path).unwrap_or(path));
        }
        if let Some(b) = branch {
            branches.push(b.strip_prefix("refs/heads/").unwrap_or(&b).to_string());
        }
    }
    Ok(OpenNames {
        worktrees,
        branches,
    })
}

/// The automatic permission reference of one run's applies: it names the trigger and the card.
fn permission_reference(trigger: Trigger, card_id: i64) -> String {
    format!("worktree-cleanup {} C-{card_id}", trigger.word())
}

/// The sweep pass once for a whole run of the executor (SPEC-20261218-cleanup-sizing REQ-1,
/// REQ-3): the requests of `closing` ran [`run_without_sweep`], and this pass over the preserved
/// place comes after the last of them, with those cards left out of the open-card guard. `conn` is
/// the ledger the run already holds, so the guard reads no ledger of its own. Never fails: a
/// problem is the `error` of the block (REQ-2), and nothing the own-card passes did is touched.
/// The apply label names the last card of `closing`.
pub fn sweep_run(
    project: &Path,
    home: &Path,
    conn: &rusqlite::Connection,
    integration_ref: &str,
    closing: &[i64],
) -> Value {
    let failed =
        |why: String| json!({"worktrees": [], "trim_bytes": 0, "trim_files": 0, "error": why});
    let primary = match worktree_slot::common_dir(project)
        .and_then(|common| worktree_slot::primary_of(&common))
    {
        Ok(primary) => primary,
        Err(e) => return failed(e),
    };
    let guard = SweepGuard {
        names: open_card_names(conn, &primary, closing),
        primary,
    };
    sweep_pass(
        project,
        home,
        integration_ref,
        &permission_reference(Trigger::Landing, closing.last().copied().unwrap_or(0)),
        Duration::from_secs(worktree_gc::DEFAULT_RECENT_MINUTES * 60),
        Duration::from_millis(worktree_gc::DEFAULT_BUDGET_MS),
        now_seam(),
        &guard,
    )
}

/// The sweep pass of SPEC-20261204-worktree-gc-moai-evidence (REQ-5, REQ-8, D-5): one plan and,
/// when it holds a trim candidate, one apply over the preserved place — the existing trim
/// machinery ([`Pace::trim_place`] narrows the actions to trim, [`Pace::claude_place_only`]
/// bounds the listing to the place's direct children) under the same automatic permission
/// reference the own-card pass uses. `settled` stays empty, so the recent-change window stays
/// in force for the sweep. Never fails the run: a problem is the block's `error`.
/// @cc:careful what the sweep frees for a place worktree is its cargo build folders
/// (`build_folders`), not every `split_target` cargo-owned entry: `target/tmp`,
/// `CACHEDIR.TAG` and `.rustc_info.json` stay, and a `node_modules` that a tracked lockfile
/// can rebuild (SPEC-20261214-worktree-node-cleanup, approved for this automatic trim too),
/// exactly as every other `Pace::trim_place` run frees — the machinery is reused unchanged,
/// nothing of the boundary is widened here.
#[allow(clippy::too_many_arguments)]
fn sweep_pass(
    project: &Path,
    home: &Path,
    integration_ref: &str,
    reference: &str,
    recent: Duration,
    budget: Duration,
    now: Option<u64>,
    guard: &SweepGuard,
) -> Value {
    // REQ-11: the names of the open cards could not be read, so no worktree is known to be free
    // of them: nothing is trimmed.
    let named = match &guard.names {
        Ok(named) => named,
        Err(e) => {
            return json!({
                "worktrees": [], "trim_bytes": 0, "trim_files": 0, "error": e,
            });
        }
    };
    let mut pace = Pace {
        trim_place: true,
        claude_place_only: true,
        ..Pace::default()
    };
    let plan = match worktree_gc::plan_settled(
        project,
        integration_ref,
        recent,
        budget,
        now,
        false,
        &pace,
        &[],
        Some(home),
    ) {
        Ok(p) => p,
        Err(e) => {
            return json!({
                "worktrees": [], "trim_bytes": 0, "trim_files": 0, "error": e,
            });
        }
    };
    let mut candidates = plan["candidates"].as_array().cloned().unwrap_or_default();
    let mut digest = plan["plan_digest"].as_str().unwrap_or_default().to_string();
    let mut results: Vec<Value> = Vec::new();
    let mut error = Value::Null;
    // REQ-11, D-5: a worktree that a reservation row of an open card names, by path or by branch
    // and in any status, is not trimmed: its row says `skip` with `open_card`.
    let mut held_back = false;
    for c in candidates.iter_mut() {
        if c["action"].as_str() != Some("trim") || !named.names(&guard.primary, c) {
            continue;
        }
        let mut reasons: Vec<Value> = c["reasons"].as_array().cloned().unwrap_or_default();
        reasons.push(json!("open_card"));
        c["action"] = json!("skip");
        c["reasons"] = Value::Array(reasons);
        c["trim_bytes"] = json!(0);
        c["trim_files"] = json!(0);
        held_back = true;
    }
    let mut acting: Vec<PathBuf> = candidates
        .iter()
        .filter(|c| c["action"].as_str() == Some("trim"))
        .map(|c| guard.primary.join(c["path"].as_str().unwrap_or_default()))
        .collect();
    if held_back && !acting.is_empty() {
        // The apply recomputes the plan from its own pace, so the digest it is given must come
        // from a plan made with that pace: the sweep narrowed to the worktrees still acted on.
        pace.only = acting.clone();
        match worktree_gc::plan_settled(
            project,
            integration_ref,
            recent,
            budget,
            now,
            false,
            &pace,
            &[],
            Some(home),
        ) {
            Ok(narrowed) => {
                digest = narrowed["plan_digest"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
            }
            Err(e) => {
                error = json!(e);
                acting.clear();
            }
        }
    }
    if !acting.is_empty() {
        // The apply recomputes the sweep plan and refuses unless its digest is the one just
        // read, as the own-card apply does.
        match worktree_gc::apply_settled(
            project,
            integration_ref,
            recent,
            budget,
            now,
            &pace,
            &[],
            Some(home),
            &digest,
            reference,
        ) {
            Ok(applied) => {
                results = applied["results"].as_array().cloned().unwrap_or_default();
            }
            Err(e) => error = json!(e),
        }
    }
    let rows: Vec<Value> = candidates
        .iter()
        .map(|c| {
            let path = c["path"].clone();
            let done = results.iter().find(|r| r["path"] == path);
            let status = done.map_or(json!("not_acted"), |r| r["status"].clone());
            // REQ-8: what this pass freed. A trim the apply refused or failed freed nothing.
            let freed = status == json!("trimmed");
            json!({
                "path": path,
                "action": c["action"],
                "reasons": c["reasons"],
                "status": status,
                "detail": done.map_or(Value::Null, |r| r["detail"].clone()),
                "trim_bytes": if freed { c["trim_bytes"].clone() } else { json!(0) },
                "trim_files": if freed { c["trim_files"].clone() } else { json!(0) },
            })
        })
        .collect();
    let trim_bytes: u64 = rows.iter().filter_map(|r| r["trim_bytes"].as_u64()).sum();
    let trim_files: u64 = rows.iter().filter_map(|r| r["trim_files"].as_u64()).sum();
    json!({
        "worktrees": rows,
        "trim_bytes": trim_bytes,
        "trim_files": trim_files,
        "error": error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        fs::create_dir_all(root.join("moai")).unwrap();
        (dir, root)
    }

    fn names(common: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(common.join("moai"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        v.sort();
        v
    }

    /// A line a hook wrote into the taken file after it was read goes back to the queue, and the
    /// taken file goes.
    #[test]
    fn a_line_written_after_the_read_goes_back_to_the_queue() {
        let (_keep, root) = common();
        let queue = root.join(QUEUE_FILE);
        fs::write(&queue, "refs/heads/a\n").unwrap();
        let taken = take_queue(&root).unwrap().unwrap();
        assert_eq!(taken.refs, vec!["refs/heads/a".to_string()]);
        // The hook had the file open before the rename and writes now.
        let (file, _) = &taken.files[0];
        let mut f = fs::OpenOptions::new().append(true).open(file).unwrap();
        std::io::Write::write_all(&mut f, b"refs/heads/late\n").unwrap();
        taken.finish(Some(&[]));
        assert_eq!(fs::read_to_string(&queue).unwrap(), "refs/heads/late\n");
        assert_eq!(names(&root), vec!["worktree-cleanup-queue"]);
    }

    /// A run that did not finish puts back every line, the late one too, and leaves no taken file.
    #[test]
    fn a_run_that_did_not_finish_puts_back_every_line() {
        let (_keep, root) = common();
        let queue = root.join(QUEUE_FILE);
        fs::write(&queue, "refs/heads/a\nrefs/heads/b\n").unwrap();
        let taken = take_queue(&root).unwrap().unwrap();
        let (file, _) = &taken.files[0];
        let mut f = fs::OpenOptions::new().append(true).open(file).unwrap();
        std::io::Write::write_all(&mut f, b"refs/heads/late\n").unwrap();
        taken.finish(None);
        assert_eq!(
            fs::read_to_string(&queue).unwrap(),
            "refs/heads/a\nrefs/heads/b\nrefs/heads/late\n"
        );
        assert_eq!(names(&root), vec!["worktree-cleanup-queue"]);
    }

    /// The lines put back are appended: a queue a hook created since keeps its own lines.
    #[test]
    fn lines_put_back_never_replace_a_new_queue() {
        let (_keep, root) = common();
        let queue = root.join(QUEUE_FILE);
        fs::write(&queue, "refs/heads/a\n").unwrap();
        let taken = take_queue(&root).unwrap().unwrap();
        fs::write(&queue, "refs/heads/new\n").unwrap();
        taken.finish(None);
        assert_eq!(
            fs::read_to_string(&queue).unwrap(),
            "refs/heads/new\nrefs/heads/a\n"
        );
    }

    /// A taken file an earlier run left is read with the queue and removed after it.
    #[test]
    fn a_leftover_taken_file_is_read_and_removed() {
        let (_keep, root) = common();
        let left = root.join(format!("{QUEUE_FILE}.draining-7"));
        fs::write(&left, "refs/heads/old\n").unwrap();
        fs::write(root.join(QUEUE_FILE), "refs/heads/a\n").unwrap();
        let taken = take_queue(&root).unwrap().unwrap();
        assert_eq!(
            taken.refs,
            vec!["refs/heads/a".to_string(), "refs/heads/old".to_string()]
        );
        taken.finish(Some(&[]));
        assert!(names(&root).is_empty(), "{:?}", names(&root));
    }

    /// With only a leftover file and no queue, the leftover alone is read.
    #[test]
    fn a_leftover_taken_file_without_a_queue_is_read() {
        let (_keep, root) = common();
        fs::write(
            root.join(format!("{QUEUE_FILE}.draining-7")),
            "refs/heads/old\n",
        )
        .unwrap();
        let taken = take_queue(&root).unwrap().unwrap();
        assert_eq!(taken.refs, vec!["refs/heads/old".to_string()]);
        taken.finish(Some(&["refs/heads/old".to_string()]));
        assert_eq!(
            fs::read_to_string(root.join(QUEUE_FILE)).unwrap(),
            "refs/heads/old\n"
        );
        assert_eq!(names(&root), vec!["worktree-cleanup-queue"]);
    }

    /// A taken file that cannot be restored under the queue name because a queue exists again
    /// stays, and the queue is not touched.
    #[test]
    fn an_unread_file_does_not_replace_a_new_queue() {
        let (_keep, root) = common();
        let queue = root.join(QUEUE_FILE);
        let taken = root.join(format!("{QUEUE_FILE}.draining-7"));
        fs::write(&taken, "refs/heads/a\n").unwrap();
        fs::write(&queue, "refs/heads/new\n").unwrap();
        restore_unread(&taken, &queue);
        assert_eq!(fs::read_to_string(&queue).unwrap(), "refs/heads/new\n");
        assert_eq!(fs::read_to_string(&taken).unwrap(), "refs/heads/a\n");
    }

    /// With no queue the taken file goes back under the queue name.
    #[test]
    fn an_unread_file_goes_back_when_no_queue_exists() {
        let (_keep, root) = common();
        let queue = root.join(QUEUE_FILE);
        let taken = root.join(format!("{QUEUE_FILE}.draining-7"));
        fs::write(&taken, "refs/heads/a\n").unwrap();
        restore_unread(&taken, &queue);
        assert_eq!(fs::read_to_string(&queue).unwrap(), "refs/heads/a\n");
        assert_eq!(names(&root), vec!["worktree-cleanup-queue"]);
    }

    /// A queue nobody can read is restored under its name, with nothing lost.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_queue_is_restored_under_its_name() {
        use std::os::unix::fs::PermissionsExt;
        let (_keep, root) = common();
        let queue = root.join(QUEUE_FILE);
        fs::write(&queue, "refs/heads/a\n").unwrap();
        fs::set_permissions(&queue, fs::Permissions::from_mode(0o000)).unwrap();
        let got = take_queue(&root);
        fs::set_permissions(&queue, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(got.is_err());
        assert_eq!(fs::read_to_string(&queue).unwrap(), "refs/heads/a\n");
        assert_eq!(names(&root), vec!["worktree-cleanup-queue"]);
    }

    #[test]
    fn wrote_counts_a_removal_or_a_trim_and_nothing_else() {
        let none = json!({"worktrees": [{"status": "not_acted"}, {"status": "refused"}]});
        assert!(!wrote(&none));
        assert!(!wrote(&json!({"worktrees": []})));
        assert!(wrote(
            &json!({"worktrees": [{"status": "not_acted"}, {"status": "removed"}]})
        ));
        assert!(wrote(&json!({"worktrees": [{"status": "trimmed"}]})));
    }
}
