//! `moai card rejoin` (SPEC-20261219-land-queue-auto-rejoin): the leader's one step that puts a
//! stale head on the new integration tip as a join, clean or resolved with the leader's own tree.
//!
//! A card whose PASS head fell behind the tip needs a join before it can land as an on-tip head.
//! `card land` builds a clean join only inside the one call that also lands it, and a lane never
//! merges a moved tip, so the leader had no way to make the join and have someone review the lines
//! it changed. This command builds it: the join commit (first parent the tip, second the head),
//! kept by a ref under `refs/moai/rejoin/<card>/<join12>` so a collector cannot take it before its
//! reviewer reads it (D-6), one `REJOIN` note that names what the review covers and the diff
//! command that shows it (REQ-5, REQ-9), and the reviewer, picked by the candidate rule of
//! `card auditor-candidates` over the range `tip..join` (REQ-6, REQ-7, D-5).
//!
//! The integration branch is never moved here, and the landing, the join of `card land` and its
//! `conflict_reason` are not touched: a join this command builds lands as every on-tip head does.
//! The queue calls [`build`] after its own leader gate for a clean stale pick (REQ-11).

use super::auditor_candidates::{self, Range};
use super::command::{open_for_write, ABSENT_HINT};
use super::input;
use super::land::batch;
use super::landed::{self, Standing};
use super::orchestrate::hex40_after;
use super::overlap::{self, Merge};
use super::roles;
use super::spec_link;
use crate::landcore;
use crate::ledger::workflow::{self, LEADER_BY, VERDICT_KIND};
use crate::ledger::{self, LedgerError};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The all-zero id git's `update-ref` reads as "the ref must not exist yet".
const ZERO40: &str = "0000000000000000000000000000000000000000";
/// The folder of references that keep the joins.
const REF_ROOT: &str = "refs/moai/rejoin";
/// The one fixed body line of a resolved join's message: a reader of the history must be able to
/// tell a join that carries a hand-made conflict resolution from a clean join. The same words as
/// `card land --resolve-tree` writes.
const RESOLUTION_LINE: &str =
    "Its tree holds a conflict resolution of the changes of its two parents, resolved by hand \
     outside this command.";

/// What `card rejoin` was given.
pub struct RejoinRequest<'a> {
    /// The host session of the call; only the session of the registered leader entry rejoins.
    pub session: Option<&'a str>,
    /// The stale head to put on the tip: 40 lowercase hex digits.
    pub head: &'a str,
    /// The resolution tree of a conflicting head: a tree object of the repository.
    pub resolve_tree: Option<&'a str>,
    /// Answer what would be built and assigned, and write nothing (REQ-15).
    pub preflight: bool,
}

fn unchanged(why: impl std::fmt::Display) -> String {
    format!("card rejoin refused: {why}; nothing was changed")
}

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `card rejoin <card> --head <40hex> --by leader [--resolve-tree <tree>] [--preflight]`.
///
/// The leader gate comes first and before the ledger is opened, so a refused caller reads and
/// writes nothing (REQ-16); then [`build`].
pub fn rejoin(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &RejoinRequest<'_>,
) -> Result<Value> {
    if let Err(inner) = batch::confirm_leader(project, req.session, now()) {
        let inner = inner
            .strip_prefix("card land-batch refused: ")
            .unwrap_or(&inner);
        let inner = inner.strip_suffix("; nothing was changed").unwrap_or(inner);
        return Err(unchanged(inner));
    }
    build(project, home, reference, req)
}

/// What `card rejoin` would build and assign: [`build`] with `preflight` set, reading only. The
/// queue's preflight calls it after its own leader gate (REQ-15).
pub(crate) fn plan(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &RejoinRequest<'_>,
) -> Result<Value> {
    build(
        project,
        home,
        reference,
        &RejoinRequest {
            session: req.session,
            head: req.head,
            resolve_tree: req.resolve_tree,
            preflight: true,
        },
    )
}

/// The join of a card's stale head, built or planned. The caller has passed the leader gate; this
/// function has none of its own, so the one gate of a call stays in one place.
pub(crate) fn build(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &RejoinRequest<'_>,
) -> Result<Value> {
    let card_id = roles::card_id_of("rejoin", reference)?;
    let name = input::card_name(card_id);
    let head = req.head;
    if !crate::gate::is_full_sha(head) {
        return Err(unchanged(format!(
            "--head {head} is not a commit id of 40 lowercase hex digits"
        )));
    }
    let branch = landed::integration_branch(project).map_err(unchanged)?;
    let tip = landed::tip_of(project, &branch).map_err(unchanged)?;
    match landcore::verify(project, &format!("{head}^{{commit}}")) {
        Ok(out) if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == head => {}
        Ok(_) => {
            return Err(unchanged(format!(
                "{head} names no commit of this repository"
            )))
        }
        Err(why) => return Err(unchanged(why)),
    }
    // The sessions a `REJOIN` note may come from (SPEC-20261219-rejoin-note-binding REQ-3): the
    // registered leader entries' sessions and their earlier ones, read from the registry.
    let leaders = batch::leader_session_ids(project, None).map_err(unchanged)?;
    // The ledger is read once, read-only: the card's state, whether the head is one the card
    // submitted or passed, its SPEC and the newest join note of the card.
    let (spec, newest) = {
        let id = ledger::command::project_id_of(project)?;
        let reader = ledger::open_read_only(home, &id).map_err(|e| match e {
            LedgerError::Absent => ABSENT_HINT.to_string(),
            other => other.to_string(),
        })?;
        let conn = reader.conn();
        let state = roles::state_of(conn, "rejoin", card_id)?;
        if state != "review" {
            return Err(unchanged(format!(
                "{name} is {state}: only a card in `review` has a head to put on the tip"
            )));
        }
        if !known_head(project, conn, card_id, head)? {
            return Err(unchanged(format!(
                "{head} is neither a head the card has a verdict for nor the head of its newest \
                 READY note"
            )));
        }
        let spec = spec_link::kind_and_spec(conn, card_id)
            .map_err(db)?
            .and_then(|(_, spec)| spec);
        (spec, newest_rejoin_note(conn, card_id, &leaders)?)
    };
    // REQ-2: a head the tip holds or stands on is not stale.
    match landed::standing(project, head, &tip).map_err(unchanged)? {
        Standing::Inside => {
            return Err(unchanged(format!(
                "the integration tip {tip} already holds {head}: there is nothing to rejoin"
            )))
        }
        Standing::OnTip => {
            return Err(unchanged(format!(
                "the integration tip {tip} is on the first-parent line of {head}: it lands as it \
                 is, with no join"
            )))
        }
        Standing::Stale => {}
    }
    // A join of this very head and tip that its note names and the repository still holds is the
    // answer again: no second commit, ref, note or assignment (the same call twice).
    if let Some(note) = &newest {
        if let Some(answer) = reused(project, &name, note, head, &tip, req.preflight) {
            return Ok(answer);
        }
    }
    let judged = judge(project, &branch, spec.as_deref(), req, &tip)?;
    let extra: Vec<String> = req.session.map(|s| vec![s.to_string()]).unwrap_or_default();

    // The join commit and the ref that keeps it (REQ-1, REQ-3, D-6).
    let join = if req.preflight {
        None
    } else {
        let join = landcore::commit_tree(project, &judged.tree, &tip, head, &judged.message)
            .map_err(|why| unchanged(format!("the join commit cannot be made: {why}")))?
            .trim()
            .to_string();
        keep(project, &name, &join)?;
        Some(join)
    };
    let join_word = join.as_deref().unwrap_or("<join>");

    // The reviewer (REQ-6, REQ-7, REQ-8, REQ-10). A preflight evaluates the rule over the audited
    // head: its non-merge commits are the ones `tip..join` names.
    let range = Range {
        head: join.clone().unwrap_or_else(|| head.to_string()),
        base: Some(tip.clone()),
    };
    let (review, reviewer, reason) = if !judged.reviewed {
        ("none", None, None)
    } else {
        let assigned = auditor_candidates::assign_for_join(
            project,
            home,
            card_id,
            &range,
            &extra,
            req.preflight,
        )
        .unwrap_or_else(|why| json!({"assigned": null, "reason": why}));
        match assigned["assigned"].as_str() {
            Some(session) => ("assigned", Some(session.to_string()), None),
            None => ("required", None, Some(why_unassigned(&assigned))),
        }
    };

    let diff = diff_command(&judged, head, join_word);
    let full_ref = join.as_ref().map(|join| ref_name(&name, join));
    let mut note_id = Value::Null;
    if let Some(join) = &join {
        let body = note_body(&NoteFacts {
            name: &name,
            join,
            tip: &tip,
            audited: head,
            kind: judged.kind,
            review,
            paths: &judged.paths,
            diff: &diff,
            by: req.session,
            reviewer: reviewer.as_deref(),
            reason: reason.as_deref(),
        });
        let (_id, mut writer) = open_for_write(project, home)?;
        let note = workflow::add_note(
            &mut writer,
            card_id,
            "report",
            LEADER_BY,
            req.session,
            &body,
            None,
        )
        .map_err(|e| {
            format!(
                "card rejoin refused: the REJOIN note cannot be written ({e}); the join {join} \
                 and its ref are kept"
            )
        })?;
        note_id = json!(note.note_id);
    }
    Ok(json!({
        "action": "rejoin",
        "name": name,
        "head": head,
        "tip": tip,
        "join": join,
        "kind": judged.kind,
        "review": review,
        "reviewer": reviewer,
        "reason": reason,
        "paths": judged.paths,
        "diff": diff,
        "ref": full_ref,
        "reused": false,
        "note_id": note_id,
        "preflight": req.preflight,
        "writes": !req.preflight,
    }))
}

/// What the merge of the tip and the head makes.
struct Judged {
    /// `clean` or `resolved`.
    kind: &'static str,
    /// The tree of the join.
    tree: String,
    /// The message of the join commit.
    message: String,
    /// The paths the review covers: the files both sides changed for a clean join, the
    /// conflicted paths for a resolved one.
    paths: Vec<String>,
    /// Whether a reviewer reads the join: a resolved join always, a clean one when it shares a
    /// file with the commits the tip gained (D-3).
    reviewed: bool,
}

/// Judges the merge of `tip` and the head and makes the tree of the join: the merge tree of a
/// clean merge, or the leader's resolution tree of a conflicting one (REQ-1 to REQ-4).
fn judge(
    project: &Path,
    branch: &str,
    spec: Option<&str>,
    req: &RejoinRequest<'_>,
    tip: &str,
) -> Result<Judged> {
    let head = req.head;
    let message = join_message(project, req.session, branch, spec, head);
    match overlap::judge_merge(project, tip, head) {
        Merge::Unjudged(why) => Err(unchanged(format!(
            "the merge of the integration tip {tip} and {head} cannot be judged ({why})"
        ))),
        Merge::Clean => {
            if req.resolve_tree.is_some() {
                return Err(unchanged(format!(
                    "--resolve-tree names a resolution, but the merge of {tip} and {head} is \
                     clean: there is nothing to resolve, so call the command without it"
                )));
            }
            let tree = landcore::merge_tree_text(project, tip, head)
                .map_err(|why| unchanged(format!("git merge-tree failed: {why}")))?
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if tree.is_empty() {
                return Err(unchanged("git merge-tree named no tree"));
            }
            let paths = overlap::tip_shared_files(project, tip, head).map_err(unchanged)?;
            Ok(Judged {
                kind: "clean",
                tree,
                message,
                reviewed: !paths.is_empty(),
                paths,
            })
        }
        Merge::Conflict(paths) => {
            let Some(value) = req.resolve_tree else {
                let named = if paths.is_empty() {
                    "paths git did not name".to_string()
                } else {
                    paths.join(", ")
                };
                return Err(unchanged(format!(
                    "the merge of the integration tip {tip} and {head} conflicts in {named}: \
                     resolve it in a worktree of your own, make a tree of the resolution, then \
                     call `card rejoin <C-n> --head {head} --by leader --resolve-tree <tree>`"
                )));
            };
            let tree = resolve_tree_object(project, value)?;
            let unmerged = match landcore::merge_tree(project, tip, head) {
                Ok(out) if out.status.code() == Some(1) => String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string(),
                Ok(_) => String::new(),
                Err(why) => return Err(unchanged(format!("git merge-tree failed: {why}"))),
            };
            if unmerged.is_empty() {
                return Err(unchanged("the unmerged merge-tree result cannot be read"));
            }
            if tree == unmerged {
                return Err(unchanged(format!(
                    "--resolve-tree {value} is the unmerged merge-tree result of {tip} and \
                     {head}: it still holds the conflict markers, so resolve the conflicted \
                     paths first"
                )));
            }
            Ok(Judged {
                kind: "resolved",
                tree,
                message: message.replacen("\n\n", &format!("\n\n{RESOLUTION_LINE}\n\n"), 1),
                paths,
                reviewed: true,
            })
        }
    }
}

/// The tree object `value` names: its own id when `value` is a tree of this repository. A commit,
/// a blob, a tag and a name git does not know each refuse (REQ-4).
fn resolve_tree_object(project: &Path, value: &str) -> Result<String> {
    let out = landcore::batch_check(project, &format!("{value}\n"))
        .map_err(|why| unchanged(format!("--resolve-tree cannot be read ({why})")))?;
    let line = String::from_utf8_lossy(&out.stdout);
    let fields: Vec<&str> = line
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect();
    match fields.as_slice() {
        [id, "tree", ..] => Ok(id.to_string()),
        _ => Err(unchanged(format!(
            "--resolve-tree {value} is not a tree object of this repository"
        ))),
    }
}

/// The message of the join commit of `head` (12 digits shown): named for the card's SPEC, or for
/// the head alone when there is none; never a card number. The form `card land-batch` names its
/// joins, with the builder's session as the trailer.
fn join_message(
    project: &Path,
    session: Option<&str>,
    branch: &str,
    spec: Option<&str>,
    head: &str,
) -> String {
    let short = head.get(..12).unwrap_or(head);
    let mut trailers = String::new();
    if let (Some(id), Some(key)) = (session, crate::trailers::worktree_key(project)) {
        trailers.push_str(&format!("Moai-Session: {id}:{key}\n"));
    }
    trailers.push_str("Moai-Verified: none\n");
    match spec {
        Some(spec) => format!(
            "merge(next-flow): {spec} into {branch}, head {short}\n\nMoai-Spec: {spec}\n{trailers}"
        ),
        None => format!("merge(next-flow): head {short} into {branch}\n\n{trailers}"),
    }
}

/// The reference that keeps the join of `card`.
fn ref_name(card: &str, join: &str) -> String {
    format!("{REF_ROOT}/{card}/{}", join.get(..12).unwrap_or(join))
}

/// Keeps `join` under its reference. A reference that already holds the same commit is kept as it
/// is; one that holds another is a refusal, never moved.
fn keep(project: &Path, card: &str, join: &str) -> Result<()> {
    let full = ref_name(card, join);
    let out = landcore::update_ref(project, "card rejoin: keep the join", &full, join, ZERO40)
        .map_err(|why| unchanged(format!("the join {join} cannot be kept ({why})")))?;
    if out.status.success() {
        return Ok(());
    }
    let have = landcore::verify(project, &full)
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if have.as_deref() == Some(join) {
        return Ok(());
    }
    Err(unchanged(format!(
        "the join {join} cannot be kept under {full}: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    )))
}

/// Whether `head` is one the card has a verdict for, or the head its newest hand-back note names.
fn known_head(project: &Path, conn: &Connection, card_id: i64, head: &str) -> Result<bool> {
    let verdicts: i64 = conn
        .query_row(
            "SELECT count(*) FROM event WHERE card_id = ?1 AND kind = ?2 \
               AND CASE WHEN json_valid(payload) THEN json_extract(payload, '$.head') END = ?3",
            params![card_id, VERDICT_KIND, head],
            |r| r.get(0),
        )
        .map_err(db)?;
    if verdicts > 0 {
        return Ok(true);
    }
    Ok(auditor_candidates::ready_range(project, conn, card_id)?
        .is_some_and(|range| range.head == head))
}

/// The newest `REJOIN` note of the card, its first 2000 characters, that a leader session wrote
/// (SPEC-20261219-rejoin-note-binding REQ-3, REQ-4): the `session` its `card.note` event names is
/// one of `leaders`. The `author` of a note is a name anyone can sign with, so it decides
/// nothing; a note written by another session, or by none, is skipped and the next older one is
/// looked at.
fn newest_rejoin_note(
    conn: &Connection,
    card_id: i64,
    leaders: &[String],
) -> Result<Option<String>> {
    let mut stmt = conn
        .prepare(
            "SELECT substr(n.body, 1, 2000), json_extract(e.payload, '$.session') \
               FROM card_note n \
               JOIN event e ON e.card_id = n.card_id AND e.kind = 'card.note' \
                           AND json_extract(e.payload, '$.note_id') = n.note_id \
              WHERE n.card_id = ?1 AND n.body LIKE 'REJOIN %' AND n.origin = 'local' \
              ORDER BY n.note_id DESC",
        )
        .map_err(db)?;
    let mut rows = stmt.query(rusqlite::params![card_id]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let session: Option<String> = row.get(1).map_err(db)?;
        if session.is_some_and(|s| leaders.contains(&s)) {
            return Ok(Some(row.get::<_, String>(0).map_err(db)?));
        }
    }
    Ok(None)
}

/// The word `key` starts on the first line of a note (`clean` for `kind=clean`).
fn word<'a>(first: &'a str, key: &str) -> Option<&'a str> {
    first.split_whitespace().find_map(|w| w.strip_prefix(key))
}

/// The line `key` starts in a note body, without the key.
fn line_of<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    body.lines()
        .find_map(|l| l.strip_prefix(key))
        .map(str::trim)
}

/// The answer of a join that its `REJOIN` note names for this head and tip and that the repository
/// still holds; `None` when the note is another head's or tip's, or the join is gone.
fn reused(
    project: &Path,
    name: &str,
    note: &str,
    head: &str,
    tip: &str,
    preflight: bool,
) -> Option<Value> {
    let first = note.lines().next()?;
    let join = hex40_after(first, "head=")?;
    if hex40_after(first, "base=").as_deref() != Some(tip)
        || hex40_after(first, "audited=").as_deref() != Some(head)
    {
        return None;
    }
    // The note is free text: trust the join only when its own parents are the
    // tip and the head, so a forged note cannot point at another commit.
    for (parent, want) in [("^1", tip), ("^2", head)] {
        let got = landcore::verify(project, &format!("{join}{parent}^{{commit}}")).ok()?;
        if !got.status.success() || String::from_utf8_lossy(&got.stdout).trim() != want {
            return None;
        }
    }
    let paths: Vec<String> = line_of(note, "paths:")
        .map(|p| {
            p.split(", ")
                .filter(|s| !s.is_empty() && *s != "none")
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(json!({
        "action": "rejoin",
        "name": name,
        "head": head,
        "tip": tip,
        "join": join,
        "kind": word(first, "kind="),
        "review": word(first, "review="),
        "reviewer": line_of(note, "reviewer:"),
        "reason": line_of(note, "reason:"),
        "paths": paths,
        "diff": line_of(note, "diff:"),
        "ref": ref_name(name, &join),
        "reused": true,
        "note_id": null,
        "preflight": preflight,
        "writes": false,
    }))
}

/// The command the reviewer runs to see the changed lines only (REQ-9, D-4).
fn diff_command(judged: &Judged, audited: &str, join: &str) -> String {
    if judged.kind == "resolved" {
        format!("git diff --cc {join}")
    } else if judged.reviewed {
        format!("git diff {audited} {join} -- {}", judged.paths.join(" "))
    } else {
        "none: the join shares no file with the commits the tip gained".to_string()
    }
}

/// Why no lane was assigned, from the answer of the assignment: its reason word and, for no
/// candidate, each lane and the reason the rule left it out.
fn why_unassigned(answer: &Value) -> String {
    let reason = answer["reason"].as_str().unwrap_or("no_candidate");
    let lanes: Vec<String> = answer["excluded"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|e| {
                    format!(
                        "{}: {}",
                        e["lane"].as_str().unwrap_or("?"),
                        e["reason"].as_str().unwrap_or("?")
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut text = format!(
        "no reviewer was assigned ({reason}); `card assign` gives the join to a lane that is not \
         an author"
    );
    if !lanes.is_empty() {
        text.push_str(&format!(" [{}]", lanes.join(", ")));
    }
    text
}

/// What the `REJOIN` note says.
struct NoteFacts<'a> {
    name: &'a str,
    join: &'a str,
    tip: &'a str,
    audited: &'a str,
    kind: &'a str,
    review: &'a str,
    paths: &'a [String],
    diff: &'a str,
    by: Option<&'a str>,
    reviewer: Option<&'a str>,
    reason: Option<&'a str>,
}

/// The `REJOIN` note: the first line is fixed so a reader (and the READY range of the candidate
/// rule) can find the join as `head=`, the tip as `base=` and the audited head as `audited=`.
fn note_body(f: &NoteFacts<'_>) -> String {
    let paths = if f.paths.is_empty() {
        "none".to_string()
    } else {
        f.paths.join(", ")
    };
    let mut body = format!(
        "REJOIN {} head={} base={} audited={} kind={} review={}\npaths: {paths}\ndiff: {}\nby: {}\n",
        f.name,
        f.join,
        f.tip,
        f.audited,
        f.kind,
        f.review,
        f.diff,
        f.by.unwrap_or("no session"),
    );
    if let Some(reviewer) = f.reviewer {
        body.push_str(&format!("reviewer: {reviewer}\n"));
    }
    if let Some(reason) = f.reason {
        body.push_str(&format!("reason: {reason}\n"));
    }
    body
}
