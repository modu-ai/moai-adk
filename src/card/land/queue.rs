//! `moai card land-queue` (SPEC-20261207-lean-checks-auto-landing REQ-4 to REQ-8): the leader
//! session runs one command that picks, from the cards in `review`, the heads that qualify,
//! groups them 2 to 8 at a time and lands each group through [`super::batch::land_batch`], so the
//! wide check runs once per group instead of once per card.
//!
//! What a head needs to qualify is what the landing itself asks, read before anything is written:
//!
//! - the card's newest verdict is a PASS and names the head; a card with no verdict, or whose
//!   newest verdict is a FAIL on an older head than its newest READY note, is asked about the head
//!   that note names, which the batch lands only on a passing card-set check, a tier below 2 and
//!   no weakened test ([`super::receipt`], REQ-11, REQ-12); any other card without a PASS is an
//!   exception;
//! - no HOLD is in force on the card;
//! - no failed join check has dropped that head for a named test
//!   ([`super::batch::gate_red`], SPEC-20261213-landing-pipeline-waste): such a head is an
//!   exception (`gate_red:`) until the card has another head;
//! - the head is not the head of another card of the queue;
//! - the batch can join it onto the tip and the landing's read-only refusals pass (a tier 2 head
//!   needs a PASS of that exact head from a session other than its author, a check receipt of the
//!   head, a scan receipt, a fresh tip). The queue asks the batch for these through its own
//!   `--preflight` judgment, so the queue and the batch cannot disagree about a head.
//!
//! Before it groups, the queue reads the integration tip once (SPEC-20261213-land-queue-tip-only):
//! a head the tip already holds is named under `landed_open` (the card needs closing; the queue
//! never closes it) and joins no group, and a head the batch cannot join onto the chain from the
//! tip (the tip, or the tip with the heads of its group before it) is named under `needs_rejoin`
//! with the join's reason, before any check runs for it. A head that clashes only with a head
//! before it in its group is listed too: once that head lands it needs a new join on the new tip.
//!
//! A stale head (the tip is not on its first-parent line) is put on the tip before it is grouped
//! (SPEC-20261219-land-queue-auto-rejoin): a clean merge gets its join as `card rejoin` builds it
//! (`rejoined`), a conflicting one is named under `needs_resolution` with the paths and the
//! `card rejoin --resolve-tree` call, and a pick whose join waits for its reviewer's PASS is kept
//! out of every group under `rejoin_waiting`. A clean stale head that needs no review stays in its
//! group. `--preflight` plans the same and writes no commit, ref, note or assignment.
//!
//! A head whose merge with a head kept before it in the queue conflicts is left out of every group
//! and named under `overlaps` with the earlier card, the paths and the next step
//! (SPEC-20261218-land-overlap-notice); the group sizes count only the heads that stay.
//!
//! A head that does not qualify is left out and printed with its card and the reason; it never
//! stops the rest. A single head that qualifies has no partner: a batch is 2 to 8 heads, so it
//! waits for a partner and is named under `waiting`.
//!
//! The queue moves the integration branch only through the landing of the batch (one
//! compare-and-swap per head). With `--preflight` it reads the ledger and git and writes nothing:
//! no ledger row, no worktree and no process that stays. Only the session of the live leader entry
//! of the lane registry may call it, as for `card land-batch`.

use super::batch::{self, gate_red, land_check, BatchRequest, MAX_HEADS};
use super::receipt;
use crate::card::cleanup;
use crate::card::input;
use crate::card::landed;
use crate::card::overlap;
use crate::card::rejoin::{self, RejoinRequest};
use crate::ledger::{self, workflow, workflow::LEADER_BY, LedgerError};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// What `card land-queue` was given.
pub struct QueueRequest<'a> {
    pub session: Option<&'a str>,
    pub by: &'a str,
    /// `--preflight`: judge every group with the batch's own preflight; write nothing.
    pub preflight: bool,
    /// The check program of the batch (the tests' seam; none runs the wide `check affected`).
    pub check_cmd: Option<&'a Path>,
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card land-queue refused: {why}; nothing was changed")
}

/// One card of the queue: the head its newest verdict passed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pick {
    name: String,
    head: String,
    /// The event id of the PASS, which orders the queue (the first review first); 0 for a head
    /// that stands on its READY note.
    event: i64,
    /// The head stands on the card-set check its READY note names, not on a verdict.
    by_receipt: bool,
    card_id: i64,
}

/// Which head a card in review stands on. The queue picks with it, and `card stats
/// --ended-holders` judges with the same answer, so the two never disagree about a head
/// (SPEC-20261213-ended-holder-cards D-7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HeadChoice {
    /// The newest verdict of the card is a PASS: its head and that verdict's event.
    Passed { head: String, event: i64 },
    /// No verdict, or a newest FAIL on a head older than the newest READY note: the head that
    /// note names, which the batch judges on its card-set check, tier and the weakened-test scan
    /// (SPEC-20261207-lean-checks-auto-landing REQ-11, REQ-12).
    Ready { head: String },
    /// The newest verdict is a FAIL and no READY note names a different head: the failed head.
    Failed { head: String },
}

/// [`HeadChoice`] from the card's newest verdict and the head its newest READY note names; `None`
/// when it has neither.
pub(crate) fn choose_head(
    newest: Option<&workflow::VerdictEvent>,
    ready: Option<String>,
) -> Option<HeadChoice> {
    match newest {
        Some(newest) if newest.pass => Some(HeadChoice::Passed {
            head: newest.head.clone(),
            event: newest.event_id,
        }),
        Some(newest) => Some(match ready {
            Some(ready) if ready != newest.head => HeadChoice::Ready { head: ready },
            _ => HeadChoice::Failed {
                head: newest.head.clone(),
            },
        }),
        None => ready.map(|head| HeadChoice::Ready { head }),
    }
}

fn exception(card: &str, head: Option<&str>, reason: &str) -> Value {
    match head {
        Some(head) => json!({"card": card, "head": head, "reason": reason}),
        None => json!({"card": card, "reason": reason}),
    }
}

/// The sizes of the groups for `n` qualifying heads: as few groups as the 8-head cap allows, as
/// even as possible, never a group of one. `n < 2` gives no group.
fn group_sizes(n: usize) -> Vec<usize> {
    if n < 2 {
        return Vec::new();
    }
    let groups = n.div_ceil(MAX_HEADS);
    let (base, extra) = (n / groups, n % groups);
    (0..groups)
        .map(|i| if i < extra { base + 1 } else { base })
        .collect()
}

/// The heads of a queue (card and head, in queue order) that stay, the sizes of the groups they
/// make and the entries of the heads left out because their merge with an earlier kept head
/// conflicts (SPEC-20261218-land-overlap-notice REQ-3, REQ-7): a head left out does not count in
/// the sizes.
pub fn sized_groups(
    project: &Path,
    queue: &[(String, String)],
) -> (Vec<usize>, Vec<usize>, Vec<Value>) {
    let (kept, left_out) = overlap::split_conflicting(project, queue);
    let sizes = group_sizes(kept.len());
    (kept, sizes, left_out)
}

/// The cards in `review` that the queue picks, as (card number, card name, head) in queue order;
/// the exceptions of [`picks`] are left out. `card review` reads it to judge the heads that wait
/// (SPEC-20261218-land-overlap-notice).
pub(crate) fn waiting_heads(project: &Path, home: &Path) -> Result<Vec<(i64, String, String)>> {
    let (found, _) = picks(project, home)?;
    Ok(found
        .into_iter()
        .map(|p| (p.card_id, p.name, p.head))
        .collect())
}

/// The cards in `review` and what each one's newest verdict says: the heads that may be asked of
/// the batch, in queue order, and the exceptions that stop at this step.
fn picks(project: &Path, home: &Path) -> Result<(Vec<Pick>, Vec<Value>)> {
    let id = ledger::command::project_id_of(project).map_err(refused)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => return Ok((Vec::new(), Vec::new())),
        Err(e) => return Err(refused(format!("the ledger cannot be read ({e})"))),
    };
    let conn = ledger.conn();
    let mut stmt = conn
        .prepare("SELECT card_id FROM card WHERE state = 'review' ORDER BY card_id")
        .map_err(|e| refused(format!("the ledger cannot be read ({e})")))?;
    let ids: Vec<i64> = stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| refused(format!("the ledger cannot be read ({e})")))?
        .filter_map(|r| r.ok())
        .collect();
    let mut found: Vec<Pick> = Vec::new();
    let mut exceptions: Vec<Value> = Vec::new();
    for card_id in ids {
        let name = input::card_name(card_id);
        let events = match workflow::verdict_events(conn, card_id) {
            Ok(events) => events,
            Err(e) => {
                exceptions.push(exception(
                    &name,
                    None,
                    &format!("the verdicts cannot be read ({e})"),
                ));
                continue;
            }
        };
        // The head to ask of the batch: see [`HeadChoice`].
        let ready = match receipt::newest_ready_head(conn, card_id) {
            Ok(head) => head,
            Err(e) => {
                exceptions.push(exception(
                    &name,
                    None,
                    &format!("the notes cannot be read ({e})"),
                ));
                continue;
            }
        };
        let (head, event, by_receipt) = match choose_head(events.last(), ready) {
            Some(HeadChoice::Passed { head, event }) => (head, event, false),
            Some(HeadChoice::Ready { head }) => (head, 0, true),
            Some(HeadChoice::Failed { head }) => {
                exceptions.push(exception(
                    &name,
                    Some(&head),
                    "verdict_fail: the newest verdict of the card is a FAIL",
                ));
                continue;
            }
            None => {
                exceptions.push(exception(
                    &name,
                    None,
                    "no_verdict: no PASS is recorded yet and no READY note names a head",
                ));
                continue;
            }
        };
        match workflow::current_hold(conn, card_id) {
            Ok(None) => {}
            Ok(Some(hold)) => {
                exceptions.push(exception(
                    &name,
                    Some(&head),
                    &format!("hold: {} ({})", hold.reason, hold.category),
                ));
                continue;
            }
            Err(e) => {
                exceptions.push(exception(
                    &name,
                    Some(&head),
                    &format!("the hold cannot be read ({e})"),
                ));
                continue;
            }
        }
        match gate_red::recorded(conn, card_id, &head) {
            Ok(None) => {}
            Ok(Some(tests)) => {
                exceptions.push(exception(
                    &name,
                    Some(&head),
                    &gate_red::held_reason(&tests),
                ));
                continue;
            }
            Err(e) => {
                exceptions.push(exception(
                    &name,
                    Some(&head),
                    &format!("the record of failed checks cannot be read ({e})"),
                ));
                continue;
            }
        }
        if let Some(other) = found.iter().find(|p| p.head == head) {
            exceptions.push(exception(
                &name,
                Some(&head),
                &format!("same_head: the head is also the head of {}", other.name),
            ));
            continue;
        }
        found.push(Pick {
            name,
            head,
            event,
            by_receipt,
            card_id,
        });
    }
    // The cards on a PASS first, by the time of that PASS; the cards on a receipt after them, by
    // card number.
    found.sort_by_key(|p| (p.by_receipt, if p.by_receipt { p.card_id } else { p.event }));
    Ok((found, exceptions))
}

/// The `C-n=<head>` pairs of one group.
fn pairs_of(group: &[Pick]) -> Vec<String> {
    group
        .iter()
        .map(|p| format!("{}={}", p.name, p.head))
        .collect()
}

/// The picks the tip does not hold, in their order, and the entries (card and head) of the picks it
/// already holds: those are landed and their cards still open, so they join no group. A head that
/// names no commit stays in the queue, where the batch drops it with its own reason.
fn split_held(project: &Path, tip: &str, picked: Vec<Pick>) -> Result<(Vec<Pick>, Vec<Value>)> {
    if picked.is_empty() {
        return Ok((picked, Vec::new()));
    }
    let heads: Vec<&str> = picked.iter().map(|p| p.head.as_str()).collect();
    let held = landed::contained_many(project, &heads, tip)
        .map_err(|why| refused(format!("the heads cannot be read against the tip ({why})")))?;
    let (open, queue): (Vec<Pick>, Vec<Pick>) = picked
        .into_iter()
        .partition(|p| matches!(held.get(&p.head), Some(landed::Containment::Inside)));
    let landed_open = open
        .iter()
        .map(|p| {
            json!({
                "card": p.name,
                "head": p.head,
                "reason": "landed: the integration tip already holds the head, so the card needs closing",
            })
        })
        .collect();
    Ok((queue, landed_open))
}

/// What the queue made of its stale picks (SPEC-20261219-land-queue-auto-rejoin REQ-11 to REQ-13).
struct Rejoins {
    /// The picks that stay in the queue.
    queue: Vec<Pick>,
    /// The joins built (or, with `--preflight`, planned) for a stale clean pick.
    rejoined: Vec<Value>,
    /// The stale picks whose merge with the tip conflicts, with the call that resolves them.
    needs_resolution: Vec<Value>,
    /// The picks whose join waits for its reviewer's PASS; they join no group.
    rejoin_waiting: Vec<Value>,
    /// The picks a rejoin refused, left out with the reason.
    refused: Vec<Value>,
}

/// Puts each stale pick on the tip: a clean merge gets a join built as `card rejoin` does it, a
/// conflicting one is named with the call that takes the leader's resolution tree. A clean stale
/// pick that needs no review (it shares no file with what the tip gained) and a pick whose merge
/// cannot be judged stay in the queue: the landing's own join covers them. `--preflight` only
/// plans: no commit, ref, note or assignment is written.
fn rejoin_stale(
    project: &Path,
    home: &Path,
    req: &QueueRequest<'_>,
    tip: &str,
    picked: Vec<Pick>,
) -> Rejoins {
    let mut out = Rejoins {
        queue: Vec::new(),
        rejoined: Vec::new(),
        needs_resolution: Vec::new(),
        rejoin_waiting: Vec::new(),
        refused: Vec::new(),
    };
    for pick in picked {
        let stale = matches!(
            landed::standing(project, &pick.head, tip),
            Ok(landed::Standing::Stale)
        );
        if !stale {
            out.queue.push(pick);
            continue;
        }
        match overlap::judge_merge(project, tip, &pick.head) {
            overlap::Merge::Conflict(paths) => {
                out.needs_resolution.push(json!({
                    "card": pick.name,
                    "head": pick.head,
                    "paths": paths,
                    "call": format!(
                        "card rejoin {} --head {} --by leader --resolve-tree <tree>",
                        pick.name, pick.head
                    ),
                }));
            }
            overlap::Merge::Unjudged(_) => out.queue.push(pick),
            overlap::Merge::Clean => {
                let request = RejoinRequest {
                    session: req.session,
                    head: &pick.head,
                    resolve_tree: None,
                    preflight: true,
                };
                let planned = match rejoin::plan(project, home, &pick.name, &request) {
                    Ok(planned) => planned,
                    Err(why) => {
                        out.refused.push(exception(
                            &pick.name,
                            Some(&pick.head),
                            &format!("rejoin_refused: {why}"),
                        ));
                        continue;
                    }
                };
                if planned["review"] == "none" {
                    out.queue.push(pick);
                    continue;
                }
                let answer = if req.preflight {
                    planned
                } else {
                    let request = RejoinRequest {
                        preflight: false,
                        ..request
                    };
                    match rejoin::build(project, home, &pick.name, &request) {
                        Ok(built) => built,
                        Err(why) => {
                            out.refused.push(exception(
                                &pick.name,
                                Some(&pick.head),
                                &format!("rejoin_refused: {why}"),
                            ));
                            continue;
                        }
                    }
                };
                let mut entry = answer.clone();
                entry["card"] = json!(pick.name);
                if answer["reused"] != json!(true) {
                    out.rejoined.push(entry);
                }
                out.rejoin_waiting.push(json!({
                    "card": pick.name,
                    "head": pick.head,
                    "join": answer["join"],
                    "review": answer["review"],
                    "reviewer": answer["reviewer"],
                    "reason": answer["reason"],
                    "diff": answer["diff"],
                }));
            }
        }
    }
    out
}

/// The most failures the stop names in its sentence; the answer holds them all.
const STOP_SHOWN: usize = 5;

/// The stop of a repeated failure: set when the two newest landing checks of the ledger are both
/// red and name a failure in common (SPEC-20261214-land-gate-precompile REQ-7, REQ-8). A newest
/// check that is green, or two reds with no failure in common, set none.
fn repeated_stop(project: &Path, home: &Path) -> Result<Option<Value>> {
    let id = ledger::command::project_id_of(project).map_err(refused)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => return Ok(None),
        Err(e) => return Err(refused(format!("the ledger cannot be read ({e})"))),
    };
    let entries = land_check::newest_two(ledger.conn())
        .map_err(|e| refused(format!("the ledger cannot be read ({e})")))?;
    let Some(repeat) = land_check::repeated(&entries) else {
        return Ok(None);
    };
    let mut named: Vec<&str> = repeat
        .signatures
        .iter()
        .take(STOP_SHOWN)
        .map(String::as_str)
        .collect();
    if repeat.signatures.len() > STOP_SHOWN {
        named.push("...");
    }
    let named = named.join(", ");
    Ok(Some(json!({
        "code": "repeated_failure",
        "why": format!(
            "the two newest landing checks both failed with {named}: the same failure would stop \
             this queue again, so no group is sent and no check runs; fix it first, then run the \
             queue again"
        ),
        "signatures": repeat.signatures,
        "checks": entries
            .iter()
            .map(|e| json!({"at": e.at, "cards": e.cards}))
            .collect::<Vec<_>>(),
        "next": format!("open a fix card for {}", repeat.signatures[0]),
    })))
}

/// `card land-queue`: see the module comment.
pub fn land_queue(project: &Path, home: &Path, req: &QueueRequest<'_>) -> Result<Value> {
    if req.by != LEADER_BY {
        return Err(refused(format!(
            "only the leader lands a card until the typed verdict exists: give --by {LEADER_BY}"
        )));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    batch::leader_reason(project, req.session, now, "land-queue")?;
    let branch = landed::integration_branch(project).map_err(|why| {
        refused(format!(
            "a landing is made on the integration branch, and the profile gives none ({why})"
        ))
    })?;
    let (picked, mut exceptions) = picks(project, home)?;
    // One tip, read once: the heads it already holds leave the queue and are named for the leader
    // to close (SPEC-20261213-land-queue-tip-only REQ-1, REQ-2).
    let tip = landed::tip_of(project, &branch)
        .map_err(|why| refused(format!("the integration tip cannot be read ({why})")))?;
    let (held_queue, landed_open) = split_held(project, &tip, picked)?;
    // A stale pick gets its join, or is named for the leader's resolution; a pick that waits for
    // its join's review joins no group (SPEC-20261219-land-queue-auto-rejoin REQ-11 to REQ-13).
    let Rejoins {
        queue: held_queue,
        rejoined,
        needs_resolution,
        rejoin_waiting,
        refused: rejoin_refused,
    } = rejoin_stale(project, home, req, &tip, held_queue);
    exceptions.extend(rejoin_refused);
    // A head whose merge with a head kept before it conflicts leaves the groups and is named for
    // the leader; the groups are sized on the heads that stay (SPEC-20261218-land-overlap-notice
    // REQ-3 to REQ-7). `--preflight` judges the same way.
    let (queue, sizes, overlaps) = {
        let heads: Vec<(String, String)> = held_queue
            .iter()
            .map(|p| (p.name.clone(), p.head.clone()))
            .collect();
        let (kept, sizes, left_out) = sized_groups(project, &heads);
        let queue: Vec<Pick> = kept.iter().map(|&at| held_queue[at].clone()).collect();
        (queue, sizes, left_out)
    };
    // The old key keeps naming a head that does not join the tip, now also for a stale conflicting
    // pick that never reaches the batch.
    let mut needs_rejoin: Vec<Value> = needs_resolution
        .iter()
        .map(|n| {
            let paths = n["paths"]
                .as_array()
                .map(|p| {
                    p.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            json!({
                "card": n["card"],
                "head": n["head"],
                "reason": format!(
                    "join_failed: the merge with the tip conflicts in {paths}; see needs_resolution"
                ),
            })
        })
        .collect();
    // The same failure in the two newest landing checks stops the queue before any group is sent
    // (SPEC-20261214-land-gate-precompile REQ-7 to REQ-9): read from the ledger only, so
    // `--preflight` answers the same and `card land-batch` by hand never reads it.
    let repeat = if queue.len() >= 2 {
        repeated_stop(project, home)?
    } else {
        None
    };
    let sizes = if repeat.is_some() { Vec::new() } else { sizes };
    let waiting: Vec<Value> = if queue.len() == 1 {
        vec![json!({
            "card": queue[0].name,
            "head": queue[0].head,
            "reason": "alone: a batch is 2 to 8 heads, so this head waits for a partner",
        })]
    } else {
        Vec::new()
    };
    let mut at = 0usize;
    let mut groups: Vec<Value> = Vec::new();
    let mut landed_cards: Vec<Value> = Vec::new();
    let mut stopped = Value::Null;
    let mut not_run: Vec<Value> = Vec::new();
    if let Some(stop) = repeat {
        not_run = queue
            .iter()
            .map(|p| exception(&p.name, Some(&p.head), "repeated_failure"))
            .collect();
        stopped = stop;
    }
    for size in sizes {
        let group = &queue[at..at + size];
        at += size;
        if !stopped.is_null() {
            not_run.extend(
                group
                    .iter()
                    .map(|p| exception(&p.name, Some(&p.head), "not_run")),
            );
            continue;
        }
        let pairs = pairs_of(group);
        let asked = batch::land_batch(
            project,
            home,
            &BatchRequest {
                session: req.session,
                by: req.by,
                pairs: &pairs,
                check_cmd: req.check_cmd,
                preflight: req.preflight,
            },
        );
        match asked {
            Ok(answer) => {
                for dropped in answer["dropped"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(answer["unjudged"].as_array().into_iter().flatten())
                {
                    // A head that does not join the tip is no exception: it needs a new join
                    // before it can land again (REQ-4, REQ-5); the batch dropped it before any
                    // check ran.
                    if dropped["reason"]
                        .as_str()
                        .is_some_and(|why| why.starts_with("join_failed"))
                    {
                        needs_rejoin.push(dropped.clone());
                    } else {
                        exceptions.push(dropped.clone());
                    }
                }
                if let Some(landed_now) = answer["landed"].as_array() {
                    landed_cards.extend(landed_now.iter().cloned());
                }
                if !answer["stopped"].is_null() {
                    stopped = answer["stopped"].clone();
                }
                groups.push(json!({"cards": pairs, "answer": answer}));
            }
            Err(why) => {
                stopped = json!({"reason": why});
                groups.push(json!({"cards": pairs, "error": why}));
            }
        }
    }
    // SPEC-20261231-landing-cleanup-same-rules REQ-9, REQ-10: the queue's cleanup block. A run
    // that is no preflight and lands no head retries every pending cleanup request once,
    // without the sweep over the place (a landing that closes a card already runs
    // [`cleanup::run_pending`]); a problem of the retry is the block's `error` and the rest of
    // the answer stands. A preflight only reads ([`cleanup::standing`]).
    let retried = if !req.preflight && landed_cards.is_empty() {
        Some(cleanup::retry_pending(
            project,
            home,
            req.session.unwrap_or(LEADER_BY),
            &cleanup::Options::default(),
        ))
    } else {
        None
    };
    // A retry that removed a worktree or a branch wrote, as a landing of this run did.
    let wrote = (!req.preflight && !landed_cards.is_empty())
        || retried.as_ref().is_some_and(cleanup::wrote);
    let retried_error = retried.as_ref().and_then(|r| r["error"].as_str());
    let cleanup_block = match cleanup::standing(project, home) {
        Ok(stand) => {
            let mut rows = stand["rows"].as_array().cloned().unwrap_or_default();
            rows.truncate(20);
            json!({
                "counts": stand["counts"],
                "total": stand["total"],
                "rows": rows,
                "retried": retried,
                "error": stand["error"].as_str().map(str::to_string).or(retried_error.map(str::to_string)),
            })
        }
        Err(why) => json!({
            "counts": {}, "total": 0, "rows": [],
            "retried": retried,
            "error": Value::from(why),
        }),
    };
    let mut answer = json!({
        "action": "land-queue",
        "preflight": req.preflight,
        "branch": branch,
        "queued": queue.iter().map(|p| json!({"card": p.name, "head": p.head})).collect::<Vec<_>>(),
        "groups": groups,
        "landed": landed_cards,
        "exceptions": exceptions,
        "landed_open": landed_open,
        "needs_rejoin": needs_rejoin,
        "rejoined": rejoined,
        "needs_resolution": needs_resolution,
        "rejoin_waiting": rejoin_waiting,
        "overlaps": overlaps,
        "waiting": waiting,
        "not_run": not_run,
        "stopped": stopped,
        "cleanup": cleanup_block,
        "writes": wrote,
    });
    if queue.is_empty() {
        let rejoining = !answer["needs_resolution"]
            .as_array()
            .is_none_or(|a| a.is_empty())
            || !answer["rejoin_waiting"]
                .as_array()
                .is_none_or(|a| a.is_empty());
        answer["note"] = if rejoining && landed_open.is_empty() {
            json!("nothing to land yet: see rejoin_waiting and needs_resolution")
        } else if landed_open.is_empty() {
            json!("nothing qualifies: no card in review has a PASS to land")
        } else {
            json!("nothing to land: every head that qualifies is already in the integration tip, see landed_open")
        };
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_are_as_few_and_as_even_as_the_cap_allows_and_never_a_single_head() {
        assert_eq!(group_sizes(0), Vec::<usize>::new());
        assert_eq!(group_sizes(1), Vec::<usize>::new());
        assert_eq!(group_sizes(2), vec![2]);
        assert_eq!(group_sizes(4), vec![4]);
        assert_eq!(group_sizes(5), vec![5]);
        assert_eq!(group_sizes(8), vec![8]);
        assert_eq!(group_sizes(9), vec![5, 4]);
        assert_eq!(group_sizes(16), vec![8, 8]);
        assert_eq!(group_sizes(17), vec![6, 6, 5]);
        for n in 2..40 {
            let sizes = group_sizes(n);
            assert_eq!(sizes.iter().sum::<usize>(), n);
            assert!(sizes.iter().all(|s| (2..=MAX_HEADS).contains(s)), "{n}");
        }
    }
}
