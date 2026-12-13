//! `moai card stats --ended-holders` (SPEC-20261213-ended-holder-cards): the cards of a holder
//! that has ended, each under one kind, with the evidence of that kind and the next step.
//!
//! The population is the `active` and `review` cards whose reservation (held, held for review or an
//! expired candidate) belongs to an ended holder, and the landed `review` cards with an open
//! criterion that no reservation holds. A card that matches more than one kind takes the first of:
//! `needs_decision`, `fail`, `landed_open`, `needs_rejoin`, `pass_unlanded`, `awaiting_audit`,
//! `active_abandoned`.
//!
//! It reads the ledger, the session registry, the host's session records and git, and writes no
//! ledger row, ref, index or work tree: nothing is released, taken over, landed or finished, the
//! next step is only words. The merge judgment leaves unreferenced tree objects, as `card
//! overlaps` does.

use super::land::{check, queue, receipt};
use super::{dispatch, early_reclaim, input, landed, overlap, stats};
use crate::host_wake::{self, HostProcess, ProcessState};
use crate::lane_registry::Liveness;
use crate::ledger::reservation::{self, Reservation};
use crate::ledger::{self, partial, workflow, LedgerError};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The most commits listed for a branch that is not in the tip.
const LISTED_COMMITS: usize = 20;
/// The part named when the ledger cannot be read.
const LEDGER: &str = "ledger";
/// The part named when the session registry cannot be read.
const REGISTRY: &str = "session_registry";

/// The `ended_holders` object of `card stats`. `Err` names the part that could not be read
/// (REQ-3).
pub(super) fn read(project: &Path, home: &Path) -> std::result::Result<Value, &'static str> {
    crate::lane_registry::session_entries(project).map_err(|_| REGISTRY)?;
    let id = ledger::command::project_id_of(project).map_err(|_| LEDGER)?;
    let opened = match ledger::open_read_only(home, &id) {
        Ok(opened) => opened,
        Err(LedgerError::Absent) => return Ok(answer(&Git::default(), Vec::new(), Vec::new(), 0)),
        Err(_) => return Err(LEDGER),
    };
    classify(project, home, opened.conn()).map_err(|_| LEDGER)
}

fn answer(git: &Git, cards: Vec<Value>, unjudged: Vec<Value>, alive: usize) -> Value {
    json!({
        "integration_branch": git.branch, "tip": git.tip, "git_unchecked": git.unchecked,
        "count": cards.len(), "cards": cards, "unjudged": unjudged, "alive": alive,
    })
}

/// The integration branch and its tip, or why the git test cannot be made (REQ-10).
#[derive(Default)]
struct Git {
    branch: Option<String>,
    tip: Option<String>,
    unchecked: Option<String>,
}

fn git_state(project: &Path) -> Git {
    let mut git = Git::default();
    match landed::integration_branch(project) {
        Ok(branch) => {
            match landed::tip_of(project, &branch) {
                Ok(tip) => git.tip = Some(tip),
                Err(why) => git.unchecked = Some(why),
            }
            git.branch = Some(branch);
        }
        Err(why) => git.unchecked = Some(why),
    }
    git
}

/// How the holder of a reservation stands.
enum Holder {
    /// Ended, with the proof that shows it.
    Ended(Value),
    Alive,
    /// Neither alive nor proven ended while the lease runs, with the reason (REQ-8).
    Unjudged(String),
}

/// Whether something shows the holder alive now: its launcher holds its lock, its recorded host
/// process runs, or a host session record names it for a process that runs or cannot be compared.
fn alive(project: &Path, holder: &str, host: Option<&HostProcess>) -> bool {
    let runs = |pid: u32, start: &str| host_wake::process_state(pid, start);
    matches!(
        crate::lane_registry::liveness_of_session(project, holder).0,
        Liveness::Alive
    ) || host.is_some_and(|h| runs(h.pid, &h.start) == ProcessState::Running)
        || host_wake::host_records_of(&host_wake::host_config_dir(), holder).is_ok_and(|records| {
            records.iter().any(|r| {
                r.start
                    .as_deref()
                    .is_none_or(|start| runs(r.pid, start) != ProcessState::Exited)
            })
        })
}

/// REQ-1: the launcher exit proof, then the recorded host process, then an ended lease of a holder
/// that nothing shows alive.
fn judge_holder(project: &Path, conn: &Connection, cur: &Reservation, now: i64) -> Holder {
    let why = match early_reclaim::holder_launcher_exit_proof(project, &cur.holder) {
        Ok((name, _)) => {
            return Holder::Ended(json!({"proof": "launcher_exited", "session_name": name}))
        }
        Err(why) => why,
    };
    let host = reservation::host_process_of(conn, cur.card_id, cur.generation, &cur.holder);
    if let Some(host) = &host {
        let exited = early_reclaim::holder_gone_detail(project, cur, now, Some(host))
            .is_ok_and(|detail| detail["liveness"] == "host-process-exited");
        if exited {
            return Holder::Ended(json!({"proof": "host_exited", "host_process": host.to_json()}));
        }
    }
    if alive(project, &cur.holder, host.as_ref()) {
        return Holder::Alive;
    }
    if reservation::lease_ended(cur.lease_until, now) {
        return Holder::Ended(json!({"proof": "lease_ended", "lease_until": cur.lease_until}));
    }
    Holder::Unjudged(why)
}

/// One criterion that is still open.
struct Criterion {
    seq: i64,
    text: String,
    verify: String,
}

/// The open criteria of every card, in criterion order.
fn open_criteria(conn: &Connection) -> Result<BTreeMap<i64, Vec<Criterion>>> {
    let mut stmt = conn
        .prepare(
            "SELECT card_id, seq, text, verify FROM card_ac WHERE status = 'open' \
             ORDER BY card_id, seq",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Criterion {
                    seq: r.get(1)?,
                    text: r.get(2)?,
                    verify: r.get(3)?,
                },
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut found: BTreeMap<i64, Vec<Criterion>> = BTreeMap::new();
    for row in rows {
        let (card_id, criterion) = row.map_err(|e| e.to_string())?;
        found.entry(card_id).or_default().push(criterion);
    }
    Ok(found)
}

/// The oldest unanswered decision request of each card (the rows `card stats` lists).
struct Decision {
    note_id: i64,
    age_secs: i64,
    line: String,
}

fn decisions(
    conn: &Connection,
    cards: &BTreeSet<i64>,
    now: i64,
) -> Result<BTreeMap<i64, Decision>> {
    let mut found = BTreeMap::new();
    for (card_id, note_id, age_secs, line) in stats::decisions(conn, cards, now)? {
        found.entry(card_id).or_insert(Decision {
            note_id,
            age_secs,
            line,
        });
    }
    Ok(found)
}

/// A card of the population with what the ledger says of it.
struct Card {
    id: i64,
    state: String,
    /// `None` for a released card.
    reservation: Option<Reservation>,
    holder: String,
    ended: Value,
    events: Vec<workflow::VerdictEvent>,
    ready: Option<String>,
    /// The head `card land-queue` would pick ([`queue::choose_head`]).
    head: Option<String>,
}

impl Card {
    /// Each reviewer's newest verdict on `head`, newest first.
    fn newest_on(&self, head: &str) -> Vec<&workflow::VerdictEvent> {
        let mut newest: Vec<&workflow::VerdictEvent> = Vec::new();
        for event in self.events.iter().rev().filter(|e| e.head == head) {
            if !newest
                .iter()
                .any(|n| n.reviewer.eq_ignore_ascii_case(&event.reviewer))
            {
                newest.push(event);
            }
        }
        newest
    }

    fn name(&self) -> String {
        input::card_name(self.id)
    }

    /// The generation the next command names.
    fn generation(&self) -> i64 {
        self.reservation.as_ref().map_or(0, |r| r.generation)
    }
}

/// How a card is shown to be landed (REQ-10): by git, or by the ledger records when git cannot
/// test the head or there is no head.
struct Landed {
    how: String,
    head: Option<String>,
    keep_open: bool,
}

fn landed_how(
    head: Option<&str>,
    contained: Option<&landed::Containment>,
    fact: Option<&workflow::LandingFacts>,
) -> Option<Landed> {
    let keep_open = fact.is_some_and(|f| f.keep_open);
    match contained {
        Some(landed::Containment::Inside) => {
            return Some(Landed {
                how: "git: the head is inside the integration tip".to_string(),
                head: head.map(str::to_string),
                keep_open,
            })
        }
        Some(landed::Containment::Outside) => return None,
        Some(landed::Containment::NotACommit) | None => {}
    }
    let fact = fact?;
    // A record of another head proves nothing about this one.
    if fact.head.is_some() && (head.is_none() || fact.head.as_deref() == head) {
        return Some(Landed {
            how: "card.landed record".to_string(),
            head: fact.head.clone(),
            keep_open,
        });
    }
    let (pr, merge_ref) = fact.merged_pr.as_ref()?;
    Some(Landed {
        how: format!("merged pull request record {pr} at {merge_ref}"),
        head: head.map(str::to_string),
        keep_open,
    })
}

fn classify(project: &Path, home: &Path, conn: &Connection) -> Result<Value> {
    let db = |e: rusqlite::Error| e.to_string();
    let led = |e: LedgerError| e.to_string();
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let mut git = git_state(project);
    let mut stmt = conn
        .prepare(
            "SELECT card_id, state FROM card WHERE state IN ('active', 'review') ORDER BY card_id",
        )
        .map_err(db)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(db)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(db)?;
    let open = open_criteria(conn)?;
    let facts: BTreeMap<i64, workflow::LandingFacts> = workflow::landing_facts(conn)
        .map_err(led)?
        .into_iter()
        .map(|f| (f.card_id, f))
        .collect();

    let mut cards: Vec<Card> = Vec::new();
    let mut unjudged: Vec<Value> = Vec::new();
    let mut alive_count = 0usize;
    for (id, state) in rows {
        let current = reservation::current(conn, id).map_err(led)?;
        let (holder, ended) = match &current {
            Some(cur) => match judge_holder(project, conn, cur, now) {
                Holder::Ended(proof) => (cur.holder.clone(), proof),
                Holder::Alive => {
                    alive_count += 1;
                    continue;
                }
                Holder::Unjudged(reason) => {
                    unjudged.push(json!({
                        "card": input::card_name(id), "card_id": id,
                        "holder": cur.holder, "reason": reason,
                    }));
                    continue;
                }
            },
            // REQ-4: a released card belongs here only as a landed one, judged below.
            None if state == "review" && open.contains_key(&id) => {
                ("released".to_string(), json!({"proof": "released"}))
            }
            None => continue,
        };
        let events = workflow::verdict_events(conn, id).map_err(led)?;
        let ready = receipt::newest_ready_head(conn, id)?;
        let head = queue::choose_head(events.last(), ready.clone()).map(|choice| match choice {
            queue::HeadChoice::Passed { head, .. }
            | queue::HeadChoice::Ready { head }
            | queue::HeadChoice::Failed { head } => head,
        });
        // With no head, a recorded landing still names one.
        let head = match (&head, &current) {
            (None, None) => facts.get(&id).and_then(|f| f.head.clone()),
            _ => head,
        };
        cards.push(Card {
            id,
            state,
            reservation: current,
            holder,
            ended,
            events,
            ready,
            head,
        });
    }

    let mut contained = BTreeMap::new();
    if let Some(tip) = git.tip.clone() {
        let heads: Vec<&str> = cards.iter().filter_map(|c| c.head.as_deref()).collect();
        match landed::contained_many(project, &heads, &tip) {
            Ok(found) => contained = found,
            // REQ-10: a git test that fails is named, never read as a judgment by git.
            Err(why) => git.unchecked = Some(why),
        }
    }
    let ids: BTreeSet<i64> = cards.iter().map(|c| c.id).collect();
    let decided = decisions(conn, &ids, now)?;

    let mut listed: Vec<Value> = Vec::new();
    let judge = Judge {
        project,
        home,
        conn,
        now,
        git: &git,
        open: &open,
    };
    for card in &cards {
        let inside = card.head.as_ref().and_then(|h| contained.get(h));
        let landing = landed_how(card.head.as_deref(), inside, facts.get(&card.id));
        if card.reservation.is_none() && landing.is_none() {
            continue;
        }
        let hold = workflow::current_hold(conn, card.id).map_err(db)?;
        let (kind, evidence, next) =
            judge.kind(card, decided.get(&card.id), hold, landing, inside)?;
        listed.push(json!({
            "card": card.name(), "card_id": card.id, "state": card.state, "kind": kind,
            "holder": card.holder, "ended": card.ended,
            "reservation": card.reservation.as_ref().map(dispatch::reservation_json),
            "head": card.head, "evidence": evidence, "next": next,
        }));
    }
    Ok(answer(&git, listed, unjudged, alive_count))
}

/// The kind of one card, its evidence and its next step.
type Judged = (&'static str, Value, String);

/// What every kind test reads.
struct Judge<'a> {
    project: &'a Path,
    home: &'a Path,
    conn: &'a Connection,
    now: i64,
    git: &'a Git,
    open: &'a BTreeMap<i64, Vec<Criterion>>,
}

impl Judge<'_> {
    /// The first kind of the fixed order whose test the card passes (REQ-6).
    fn kind(
        &self,
        card: &Card,
        decision: Option<&Decision>,
        hold: Option<workflow::HoldInfo>,
        landing: Option<Landed>,
        inside: Option<&landed::Containment>,
    ) -> Result<Judged> {
        if decision.is_some() || hold.is_some() {
            return Ok(needs_decision(card, decision, hold));
        }
        if card.state == "review" {
            if let Some(head) = card.head.as_deref() {
                let newest = card.newest_on(head);
                if let Some(fail) = newest.iter().find(|e| !e.pass) {
                    return Ok(failed(card, head, fail, landing.is_some()));
                }
            }
            if let Some(landing) = landing {
                return self.landed_open(card, landing);
            }
            if let Some(head) = card.head.as_deref() {
                let newest = card.newest_on(head);
                if let Some(pass) = newest.first() {
                    return self.passed(card, head, pass.event_id, inside);
                }
                if card.ready.as_deref() == Some(head) {
                    return self.awaiting_audit(card, head);
                }
            }
        }
        self.abandoned(card)
    }

    /// The criteria held on `head` and, when it is a merge, on its second parent: the heads
    /// `card land` reads for a landed one. A head git cannot read has no known second parent.
    fn holds_of(&self, card_id: i64, head: &str) -> Result<Vec<check::Hold>> {
        let second = check::second_parent(self.project, head).ok().flatten();
        let mut heads = vec![head];
        heads.extend(second.as_deref());
        check::held(self.conn, card_id, &heads)
    }

    fn landed_open(&self, card: &Card, landing: Landed) -> Result<Judged> {
        let head = landing.head.as_deref();
        let open: &[Criterion] = self.open.get(&card.id).map_or(&[], Vec::as_slice);
        let holds = match head {
            Some(head) => self.holds_of(card.id, head)?,
            None => Vec::new(),
        };
        let seqs: Vec<i64> = open.iter().map(|c| c.seq).collect();
        let notes = match head {
            Some(head) => partial::met_candidates(self.conn, card.id, head, &seqs)
                .map_err(|e| e.to_string())?,
            None => Vec::new(),
        };
        let criteria: Vec<Value> = open
            .iter()
            .map(|c| {
                let waits_for = if let Some(hold) = holds.iter().find(|h| h.seq == c.seq) {
                    format!("verdict_hold({})", hold.reviewer)
                } else if let Some(found) = notes.iter().find(|n| n.criterion == c.seq) {
                    format!("audit_note({})", found.note)
                } else if !c.verify.is_empty() {
                    "verify_command".to_string()
                } else {
                    "unstated".to_string()
                };
                json!({"seq": c.seq, "text": c.text, "verify": c.verify, "waits_for": waits_for})
            })
            .collect();
        let wait_until = card
            .reservation
            .as_ref()
            .map(|r| r.lease_until)
            .filter(|until| !reservation::lease_ended(*until, self.now));
        // With an integration branch a finish proves a landed commit, so one is named even when
        // no record holds it; without a branch `--head` is refused.
        let head_option = match head {
            Some(head) => Some(format!(" --head {head}")),
            None => self
                .git
                .branch
                .as_ref()
                .map(|_| " --head <landed commit>".to_string()),
        };
        // @cc:careful `card finish` checks no hold, so a held number is never printed for it:
        // only that reviewer's newer PASS of the head without it frees the criterion. A held
        // one already marked met is not open to finish, which can then close over the hold.
        let unheld: Vec<i64> = seqs
            .iter()
            .copied()
            .filter(|seq| !holds.iter().any(|h| h.seq == *seq))
            .collect();
        let held_met = holds.iter().any(|h| !seqs.contains(&h.seq));
        let held_by: Vec<String> = holds
            .iter()
            .map(|h| {
                let met = if seqs.contains(&h.seq) {
                    ""
                } else {
                    ", marked met"
                };
                format!("criterion {} held by {}{met}", h.seq, h.reviewer)
            })
            .collect();
        let waiting = (!held_by.is_empty()).then(|| {
            format!(
                "waiting for that reviewer's newer PASS of the head which omits it: {}",
                held_by.join(", ")
            )
        });
        let next = match &waiting {
            // No command is safe to run: a held criterion is marked met, or each open one is
            // held.
            Some(waiting) if held_met || unheld.is_empty() => {
                format!("nothing closes this card yet, {waiting}")
            }
            _ => {
                let mut next = format!("moai card finish {}", card.name());
                next.push_str(head_option.as_deref().unwrap_or(""));
                for seq in &unheld {
                    next.push_str(&format!(" --met {seq}=<ref>"));
                }
                next.push_str(" --by leader");
                if let Some(waiting) = &waiting {
                    // A finish that leaves a criterion out records the landing and nothing else.
                    next.push_str(&format!(
                        "; {waiting}. Until then this call records the landing, closes nothing \
                         and marks no criterion met"
                    ));
                }
                if let Some(until) = wait_until {
                    // What `ledger::workflow::finish` and `ledger::reservation::reclaim` allow
                    // while a lease runs: the leader's finish of a head git proves, not one by a
                    // merged pull request link; a reclaim only with the early proof that the
                    // holder is gone.
                    let finish = match head_option {
                        Some(_) => {
                            "The leader's `card finish` of a head that git shows inside the \
                             integration branch passes that lease, so finishing needs no reclaim"
                        }
                        None => {
                            "Until then `card finish` by a merged pull request link alone is \
                             refused"
                        }
                    };
                    next.push_str(&format!(
                        "; the holder's lease ends at {}. {finish}. Withdrawing a criterion \
                         needs a reservation of your own: `moai card reclaim` can give another \
                         session one from then, and before then only when the holder is proven \
                         gone",
                        crate::forge::policy::format_utc(until)
                    ));
                }
                next
            }
        };
        let evidence = json!({
            "head": head, "how": landing.how, "keep_open": landing.keep_open,
            "open_criteria": criteria, "wait_until": wait_until,
        });
        Ok(("landed_open", evidence, next))
    }

    /// REQ-11, REQ-12: a passed head that is not landed, split by its merge with the tip.
    fn passed(
        &self,
        card: &Card,
        head: &str,
        verdict_event: i64,
        inside: Option<&landed::Containment>,
    ) -> Result<Judged> {
        let merge = match (&self.git.tip, inside) {
            (Some(tip), Some(landed::Containment::Outside)) => {
                overlap::judge_merge(self.project, tip, head)
            }
            (_, Some(landed::Containment::NotACommit)) => {
                overlap::Merge::Unjudged("the head names no commit of this repository".to_string())
            }
            _ => overlap::Merge::Unjudged(format!(
                "the git test is unchecked: {}",
                self.git.unchecked.as_deref().unwrap_or("no reason given")
            )),
        };
        if let overlap::Merge::Conflict(paths) = &merge {
            let next = format!(
                "merge the head onto the tip in a worktree of its own, then `moai card land {} \
                 --head {head} --resolve-tree <tree> --by leader`",
                card.name()
            );
            let evidence = json!({
                "head": head, "tip": self.git.tip, "conflicts": paths,
                "verdict_event": verdict_event,
            });
            return Ok(("needs_rejoin", evidence, next));
        }
        let held: Vec<Value> = self
            .holds_of(card.id, head)?
            .iter()
            .map(check::Hold::json)
            .collect();
        let mut evidence = json!({
            "head": head, "tip": self.git.tip, "verdict_event": verdict_event,
            "held_criteria": held, "branch_moved_past_head": self.moved_past(card, head),
        });
        match merge {
            overlap::Merge::Unjudged(why) => evidence["merge_unjudged"] = json!(why),
            _ => evidence["merge"] = json!("clean"),
        }
        Ok((
            "pass_unlanded",
            evidence,
            "moai card land-queue --by leader".to_string(),
        ))
    }

    /// Whether the reserved branch holds commits after `head`; `None` when it cannot be read.
    fn moved_past(&self, card: &Card, head: &str) -> Option<bool> {
        let branch = card.reservation.as_ref()?.branch.as_deref()?;
        let at = landed::tip_of(self.project, branch).ok()?;
        if at == head {
            return Some(false);
        }
        let inside = landed::contained(self.project, head, &at).ok()?;
        Some(inside == landed::Containment::Inside)
    }

    fn awaiting_audit(&self, card: &Card, head: &str) -> Result<Judged> {
        let auditor = stats::assigned_auditor(self.conn, card.id)?;
        let next = match &auditor {
            Some(auditor) => format!(
                "wait for the verdict of {auditor}; `moai card land-queue --by leader` judges a \
                 head of tier 0 or 1 on its check result"
            ),
            None => format!(
                "moai card assign {} --auditor <session id> --by leader; `moai card land-queue \
                 --by leader` judges a head of tier 0 or 1 on its check result",
                card.name()
            ),
        };
        let evidence = json!({"ready_head": head, "assigned_auditor": auditor});
        Ok(("awaiting_audit", evidence, next))
    }

    fn abandoned(&self, card: &Card) -> Result<Judged> {
        let cur = card.reservation.as_ref();
        let worktree = cur.and_then(|c| c.worktree.clone());
        let branch = cur.and_then(|c| c.branch.clone());
        let branch_head = branch
            .as_deref()
            .and_then(|b| landed::tip_of(self.project, b).ok());
        let (commits, count) = match (&branch_head, &self.git.tip) {
            (Some(at), Some(tip)) => (
                landed::dropped_by(self.project, at, tip, LISTED_COMMITS).ok(),
                dispatch::git_output(self.project, &["rev-list", "--count", at, "--not", tip])
                    .and_then(|n| n.trim().parse::<u64>().ok()),
            ),
            _ => (None, None),
        };
        // The changes of a recorded folder that is there and reads; unknown otherwise.
        let uncommitted = worktree
            .as_deref()
            .filter(|wt| {
                matches!(
                    dispatch::recorded_worktree(self.project, Some(wt)),
                    Ok(Some(_))
                )
            })
            .and_then(|wt| {
                dispatch::worktree_gate_or_handover(self.project, Some(wt))
                    .ok()
                    .map(|h| h.map_or(0, |h| h.uncommitted))
            });
        let (state, reason) = self.takeover(card)?;
        let last_verdict = card.events.last().map(|v| {
            json!({
                "event": v.event_id, "reviewer": v.reviewer, "head": v.head,
                "verdict": if v.pass { "pass" } else { "fail" },
            })
        });
        let name = card.name();
        let generation = card.generation();
        let reclaim = format!(
            "moai card reclaim {name} --generation {generation} --by <lane> --reason \"holder \
             session ended\""
        );
        let next = match state {
            "reclaimable" => format!("dispatch it to a lane, which runs `{reclaim}`"),
            "rescue_first" => format!(
                "moai card rescue {name} --generation {generation} --by leader --reason <why>, \
                 then dispatch it to a lane, which runs `{reclaim}`"
            ),
            "worktree_gone" => format!(
                "dispatch it to a lane, which runs `{reclaim}` and makes a new worktree of the \
                 branch"
            ),
            _ => format!(
                "clear the block first: {reason}; clearing it never means deleting drafts or \
                 stashes or killing a process"
            ),
        };
        let evidence = json!({
            "worktree": worktree, "branch": branch, "branch_head": branch_head,
            "commits_not_in_tip": commits, "commits_not_in_tip_count": count,
            "uncommitted": uncommitted, "last_verdict": last_verdict,
            "takeover": {"state": state, "reason": reason},
        });
        Ok(("active_abandoned", evidence, next))
    }

    /// REQ-13, REQ-14: what `card reclaim` would meet, read the way its gates read. A prediction:
    /// the reclaim judges again.
    fn takeover(&self, card: &Card) -> Result<(&'static str, String)> {
        let blocked = |why: String| Ok(("blocked", why.replace("card conflict in ", "")));
        let Some(cur) = card.reservation.as_ref() else {
            return blocked("the card holds no reservation".to_string());
        };
        if let Some(reclaims) = self.spent_allowance(card.id)? {
            return blocked(format!(
                "the card was already reclaimed {reclaims} time(s), the most a card allows"
            ));
        }
        if cur.status != "held" {
            return blocked(format!(
                "the reservation is `{}`, and only a `held` one is reclaimed",
                cur.status
            ));
        }
        let Some(worktree) = cur.worktree.as_deref().filter(|w| !w.is_empty()) else {
            return blocked(
                "the reservation records no worktree, so nothing shows what work is left"
                    .to_string(),
            );
        };
        let live = !reservation::lease_ended(cur.lease_until, self.now);
        if live {
            if let Err(why) = early_reclaim::holder_gone_detail(self.project, cur, self.now, None) {
                return blocked(format!(
                    "the lease still runs and the holder is not proven gone: {why}"
                ));
            }
        }
        let path = match dispatch::recorded_worktree(self.project, Some(worktree)) {
            Ok(Some(path)) => path,
            // REQ-14: the next holder makes the worktree again from the branch, so a branch
            // that cannot be read blocks the takeover.
            Ok(None) => {
                let Some(branch) = cur.branch.as_deref().filter(|b| !b.is_empty()) else {
                    return blocked(
                        "the recorded worktree folder is gone and the reservation records no \
                         branch"
                            .to_string(),
                    );
                };
                if landed::tip_of(self.project, branch).is_err() {
                    return blocked(format!(
                        "the recorded worktree folder is gone and the branch {branch} cannot be \
                         read"
                    ));
                }
                return Ok((
                    "worktree_gone",
                    "the recorded worktree folder is gone".to_string(),
                ));
            }
            Err(why) => return blocked(why),
        };
        if let Err(why) = early_reclaim::on_reserved_branch(&path, cur.branch.as_deref()) {
            return blocked(why);
        }
        match dispatch::worktree_gate_or_handover(self.project, Some(worktree)) {
            Ok(Some(found)) if found.uncommitted > 0 => {
                return Ok((
                    "rescue_first",
                    format!(
                        "the worktree holds {} uncommitted change(s)",
                        found.uncommitted
                    ),
                ))
            }
            Ok(_) => {}
            Err(why) => return blocked(why),
        }
        match early_reclaim::processes_in(&path) {
            Ok(0) => {}
            Ok(running) => {
                return blocked(format!(
                    "{running} running process(es) have the worktree as their working folder"
                ))
            }
            Err(why) => return blocked(why),
        }
        if live {
            // The remaining gates of a takeover inside the lease: stash entries and drafts.
            if let early_reclaim::Early::Unproven(why) =
                early_reclaim::assess(self.project, self.home, card.id, "")
            {
                return blocked(why);
            }
        }
        Ok(("reclaimable", "the takeover gates pass now".to_string()))
    }

    /// The counted reclaims when the card's allowance is spent, as `reservation::reclaim` counts
    /// them: the first reclaim after a FAIL verdict is free.
    fn spent_allowance(&self, card_id: i64) -> Result<Option<i64>> {
        let db = |e: rusqlite::Error| e.to_string();
        let reclaims: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM event WHERE card_id = ?1 AND kind = 'card.reclaim' \
                 AND COALESCE(json_extract(payload, '$.counted'), 1) <> 0",
                [card_id],
                |r| r.get(0),
            )
            .map_err(db)?;
        let after_fail: bool = self
            .conn
            .query_row(
                "SELECT EXISTS ( \
                   SELECT 1 FROM event v WHERE v.card_id = ?1 AND v.kind = ?2 \
                     AND json_extract(v.payload, '$.verdict') = 'fail' \
                     AND NOT EXISTS ( \
                       SELECT 1 FROM event r WHERE r.card_id = ?1 AND r.kind = 'card.reclaim' \
                         AND r.event_id > v.event_id))",
                params![card_id, workflow::VERDICT_KIND],
                |r| r.get(0),
            )
            .map_err(db)?;
        Ok((!after_fail && reclaims >= reservation::RECLAIM_ALLOWANCE).then_some(reclaims))
    }
}

fn needs_decision(
    card: &Card,
    decision: Option<&Decision>,
    hold: Option<workflow::HoldInfo>,
) -> Judged {
    let next = match (&hold, decision) {
        (Some(_), _) => "ask the user: a HOLD is lifted only on the user's word".to_string(),
        _ => format!(
            "answer the decision with a leader note on {}, or ask the user",
            card.name()
        ),
    };
    let evidence = json!({
        "decision": decision.map(|d| json!({
            "note_id": d.note_id, "line": d.line, "age_secs": d.age_secs,
        })),
        "hold": hold.map(|h| json!({
            "category": h.category, "reason": h.reason, "by": h.by, "at": h.at,
        })),
    });
    ("needs_decision", evidence, next)
}

fn failed(card: &Card, head: &str, fail: &workflow::VerdictEvent, is_landed: bool) -> Judged {
    let fails = card.events.iter().filter(|e| !e.pass).count();
    let mut next = if is_landed {
        "the failed head is already in the integration tip: open a repair for it".to_string()
    } else {
        format!("dispatch the repair of {} to a lane", card.name())
    };
    if fails >= 2 {
        next.push_str(&format!(
            "; the card has {fails} FAIL verdicts, so the leader decides and no new audit is asked"
        ));
    }
    let evidence = json!({
        "verdict_event": fail.event_id, "reviewer": fail.reviewer, "head": head,
        "fail_count": fails, "landed": is_landed,
    });
    ("fail", evidence, next)
}
