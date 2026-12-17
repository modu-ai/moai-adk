//! SPEC-20261209-lane-name-resume: what the launcher reads of the card ledger before it plans
//! a lane name. [`scan`] walks the `held` reservations of the `active` and `review` cards and
//! answers the cards whose holder session is proven gone by launcher exit
//! ([`super::early_reclaim::holder_launcher_exit_proof`], the registry lease not looked at,
//! D-1) under a valid holder name: none, one or many, each with the card, its state, the
//! holder name, the holder session id and the worktree the reservation recorded. The launcher
//! resumes the one, plans a fresh name over the many with one counted notice
//! ([`many_notice_lines`], REQ-1, REQ-4), and plans a fresh name when there is none
//! (REQ-1, REQ-3, REQ-4). [`finished_worktree_conflict`] answers the
//! finished card (`done`, withdrawn or folded) whose recorded reservation worktree is the
//! running folder, which refuses a `-a` start there (REQ-5, D-3).
//!
//! Every read here is read-only; an unreadable ledger, an unreadable registry or a project
//! with no ledger is [`scan`]'s `Err` naming what could not be read, `None`, or `None` as the
//! ledger rules of [`crate::lane_registry::held_lane_names`] have it (REQ-2).
//!
//! SPEC-20261213-ended-holder-cards REQ-15, REQ-16 (D-4): of the proven-gone holders the scan
//! offers only the cards the ended-holder classification calls `active_abandoned` or `fail`. A
//! review card the integration tip already holds (`landed_open`), one whose head carries every
//! reviewer's newest PASS (`pass_unlanded`), one whose READY head has no verdict
//! (`awaiting_audit`) and one with an unanswered decision request or a HOLD (`needs_decision`)
//! are the leader's kinds and are never offered. The judgment is evidence only — the same head
//! rule and per-reviewer newest verdicts `card stats --ended-holders` judges with (D-7), git
//! only through `landed::tip_of` and `landed::contained_many`, no worktree read and no process
//! check — and a kind that cannot be judged keeps the card: an unreadable integration tip is
//! UNKNOWN, never read as "landed" (REQ-16), while an unreadable ledger stays `Err` (REQ-2).
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One card whose holder the launcher could resume.
#[derive(Debug)]
pub struct Candidate {
    /// The card's name, `C-<id>`.
    pub card: String,
    /// The card's row id.
    pub card_id: i64,
    /// The card's state: `active` or `review`.
    pub state: String,
    /// The holder session id the `held` reservation names.
    pub holder: String,
    /// The holder's registry name, valid as a session name.
    pub holder_name: String,
    /// The worktree the reservation recorded, when it did.
    pub worktree: Option<String>,
}

/// What the scan of the held reservations found.
#[derive(Debug)]
pub enum Pick {
    /// No card qualifies: the launcher plans a fresh name the way it always has (REQ-4).
    None,
    /// Exactly one qualifying card: the launcher resumes its holder (REQ-1).
    One(Candidate),
    /// Two or more: the launcher refuses the launch naming each one (REQ-3).
    Many(Vec<Candidate>),
}

/// The launcher's stderr line for the one resumed card (REQ-1, D-6): it names the card, its
/// state and the holder name.
pub fn resumed_line(candidate: &Candidate) -> String {
    format!(
        "moai: resuming {} (session {}, card {} {}) from its ended session",
        candidate.holder_name, candidate.holder, candidate.card, candidate.state
    )
}

/// The bound of the per-card listing in the many-ended-holders notice (REQ-4): the first
/// few cards, never one line per card without a bound.
pub const MANY_LISTED: usize = 3;

/// The launcher's notice for two or more qualifying cards (REQ-1, REQ-4, REQ-6): the launch
/// goes on to plan a fresh name, and this stderr notice names the count of ended holders,
/// the exact command that resumes one of them — under the launcher the person actually ran
/// (`cc` or `glm`) — and the first few cards. Reads nothing.
pub fn many_notice_lines(candidates: &[Candidate], launcher: &str) -> String {
    let mut lines = Vec::new();
    if let Some(first) = candidates.first() {
        lines.push(format!(
            "moai: {} ended holders hold cards here: resume one yourself with `moai {launcher} -a -r {}`, or keep this fresh name",
            candidates.len(),
            first.holder,
        ));
    }
    for c in candidates.iter().take(MANY_LISTED) {
        lines.push(format!(
            "moai: {} ({}) is still held by {} (session {})",
            c.card, c.state, c.holder_name, c.holder
        ));
    }
    lines.join("\n")
}

/// The ledger of the project the folder `project` belongs to, opened read-only, the way
/// [`crate::lane_registry::held_lane_names`] opens it. `Ok(None)` when the project has no
/// profile or no ledger (no cards to read); `Err` names what could not be read. `home`
/// names the HOME the ledger lives under; `None` resolves it from the environment, the way
/// the launcher runs.
fn open_ledger_at(
    project: &Path,
    home: Option<&Path>,
) -> Result<Option<crate::ledger::ReadLedger>, String> {
    let ledger = |why: String| format!("card ledger cannot be read: {why}");
    let root = crate::lane_registry::worktree_of(project)
        .map_or_else(|| project.to_path_buf(), PathBuf::from);
    let Some(id) = crate::project_id::read(&root).map_err(ledger)? else {
        return Ok(None);
    };
    let home = crate::ledger::command::resolve_home(home.map(PathBuf::from)).map_err(ledger)?;
    match crate::ledger::open_read_only(&home, &id) {
        Ok(opened) => Ok(Some(opened)),
        Err(crate::ledger::LedgerError::Absent) => Ok(None),
        Err(e) => Err(ledger(e.to_string())),
    }
}

/// The launcher-side resume pick over the held reservations (REQ-1, REQ-3, REQ-4, REQ-6).
/// A card qualifies when its `held` reservation sits under an `active` or `review` card, the
/// card carries no landed record (no `card.landed` event — SPEC-20261210-landed-reservations
/// REQ-1: a landed card's remaining criteria are the leader's to close, not a lane's to
/// resume), the holder session answers gone to the launcher-exit proof, and the holder's
/// registry name is a valid session name. The whole registry is judged once first, so an
/// unreadable one is `Err` naming it — never a silent no (REQ-2). Reads only.
pub fn scan(project: &Path, now: i64) -> Result<Pick, String> {
    scan_at(project, None, now)
}

/// [`scan`] with the ledger HOME named, for a caller that runs outside the launcher's
/// environment (the card tests judge a fixture ledger this way). `now` is the moment the
/// candidate kinds are judged at.
pub fn scan_at(project: &Path, home: Option<&Path>, now: i64) -> Result<Pick, String> {
    crate::lane_registry::session_entries(project)?;
    let Some(opened) = open_ledger_at(project, home)? else {
        return Ok(Pick::None);
    };
    let mut stmt = opened
        .conn()
        .prepare(
            "SELECT r.card_id, c.state, r.holder, r.worktree \
             FROM reservation r JOIN card c ON c.card_id = r.card_id \
             WHERE r.status = 'held' AND c.state IN ('active', 'review') \
               AND NOT EXISTS (SELECT 1 FROM event le \
                               WHERE le.card_id = c.card_id AND le.kind = 'card.landed') \
             ORDER BY r.card_id",
        )
        .map_err(|e| format!("card ledger cannot be read: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(|e| format!("card ledger cannot be read: {e}"))?;
    let mut found: Vec<Candidate> = Vec::new();
    for row in rows {
        let (card_id, state, holder, worktree) =
            row.map_err(|e| format!("card ledger cannot be read: {e}"))?;
        let Ok((holder_name, _trace)) =
            super::early_reclaim::holder_launcher_exit_proof(project, &holder)
        else {
            // The holder is alive, unknown or unreadable: the card is not offered (REQ-6).
            continue;
        };
        if !crate::lane_registry::valid_name(&holder_name) {
            continue;
        }
        found.push(Candidate {
            card: format!("C-{card_id}"),
            card_id,
            state,
            holder,
            holder_name,
            worktree,
        });
    }
    let mut found = judge_kinds(project, opened.conn(), found, now)?;
    match found.len() {
        0 => Ok(Pick::None),
        1 => Ok(Pick::One(found.swap_remove(0))),
        _ => Ok(Pick::Many(found)),
    }
}

/// A card in review that passed the decision and fail tests and waits for its landing
/// judgment (REQ-15): the head the shared rule picks, the card's verdicts and its newest
/// READY note, each read once.
struct LandingCheck {
    candidate: Candidate,
    head: Option<String>,
    events: Vec<crate::ledger::workflow::VerdictEvent>,
    ready: Option<String>,
}

/// What remains of a candidate after the tests that read no git, in the candidates' order.
enum Stage {
    /// The card stays (`active_abandoned`, or `fail` for a review card).
    Kept(Candidate),
    /// The card is dropped: `needs_decision` already judged.
    Gone,
    /// The landing judgment of `landing[index]` decides.
    Landing(usize),
}

/// REQ-15, REQ-16 (D-4): of the candidates whose holder is proven gone, only the cards the
/// ended-holder classification calls `active_abandoned` or `fail` stay, judged in the
/// classification's fixed order from evidence only — no worktree read, no process check. An
/// unanswered decision request or a HOLD is `needs_decision` and stops first, an `active`
/// card is `active_abandoned` whatever its verdicts say (a FAIL never makes it `fail`), and
/// a `review` card is `fail` on any reviewer's newest FAIL of its head — judged before the
/// landing judgment — or otherwise what the landing judgment and the head's verdicts say.
/// A ledger read that fails is `Err` (REQ-2); a git read that fails is REQ-16's UNKNOWN and
/// keeps the card.
fn judge_kinds(
    project: &Path,
    conn: &rusqlite::Connection,
    candidates: Vec<Candidate>,
    now: i64,
) -> Result<Vec<Candidate>, String> {
    let ledger = |e: String| format!("card ledger cannot be read: {e}");
    let db = |e: rusqlite::Error| ledger(e.to_string());
    let led = |e: crate::ledger::LedgerError| ledger(e.to_string());
    let ids: BTreeSet<i64> = candidates.iter().map(|c| c.card_id).collect();
    let mut decided: BTreeSet<i64> = BTreeSet::new();
    for (card_id, ..) in super::stats::decisions(conn, &ids, now).map_err(ledger)? {
        decided.insert(card_id);
    }
    let mut stages: Vec<Stage> = Vec::with_capacity(candidates.len());
    let mut landing: Vec<Option<LandingCheck>> = Vec::new();
    for candidate in candidates {
        if decided.contains(&candidate.card_id)
            || crate::ledger::workflow::current_hold(conn, candidate.card_id)
                .map_err(db)?
                .is_some()
        {
            // needs_decision: the classification's first kind, the leader's to answer.
            stages.push(Stage::Gone);
            continue;
        }
        if candidate.state != "review" {
            // active_abandoned: no git is read for it (SPEC-20261213-ended-holder-cards
            // Result: a FAIL never makes an `active` card `fail`).
            stages.push(Stage::Kept(candidate));
            continue;
        }
        let events =
            crate::ledger::workflow::verdict_events(conn, candidate.card_id).map_err(led)?;
        let ready =
            super::land::receipt::newest_ready_head(conn, candidate.card_id).map_err(ledger)?;
        let head =
            super::land::queue::choose_head(events.last(), ready.clone()).map(
                |choice| match choice {
                    super::land::queue::HeadChoice::Passed { head, .. }
                    | super::land::queue::HeadChoice::Ready { head }
                    | super::land::queue::HeadChoice::Failed { head } => head,
                },
            );
        if let Some(head) = head.as_deref() {
            if newest_on(&events, head).iter().any(|e| !e.pass) {
                // fail: judged before the landing judgment, the classification's order.
                stages.push(Stage::Kept(candidate));
                continue;
            }
        }
        stages.push(Stage::Landing(landing.len()));
        landing.push(Some(LandingCheck {
            candidate,
            head,
            events,
            ready,
        }));
    }
    // The landing judgment's git reads, once for the whole scan: the integration tip and the
    // containment of every head it tests. A read that fails is UNKNOWN (REQ-16), never a
    // judgment by git, and a scan where no review card reaches this judgment reads no git at
    // all.
    let mut contained: BTreeMap<String, super::landed::Containment> = BTreeMap::new();
    let mut unknown = false;
    let heads: Vec<&str> = landing
        .iter()
        .filter_map(|l| l.as_ref().unwrap().head.as_deref())
        .collect();
    if !heads.is_empty() {
        let tip = super::landed::integration_branch(project)
            .and_then(|branch| super::landed::tip_of(project, &branch));
        match tip {
            Ok(tip) => match super::landed::contained_many(project, &heads, &tip) {
                Ok(found) => contained = found,
                Err(_) => unknown = true,
            },
            Err(_) => unknown = true,
        }
    }
    // The ledger's own landing records, one query, for the cards whose head git cannot
    // answer about (no head, or a head that names no commit of this repository): a
    // `card.landed` record is out of reach for a scan candidate — the SQL above leaves
    // landed cards out — so a merged pull request record is what can decide (D-7: the scan
    // answers like `card stats --ended-holders`).
    let facts: BTreeMap<i64, crate::ledger::workflow::LandingFacts> = if landing.is_empty() {
        BTreeMap::new()
    } else {
        crate::ledger::workflow::landing_facts(conn)
            .map_err(led)?
            .into_iter()
            .map(|f| (f.card_id, f))
            .collect()
    };
    let mut kept: Vec<Candidate> = Vec::new();
    for stage in stages {
        match stage {
            Stage::Kept(candidate) => kept.push(candidate),
            Stage::Gone => {}
            Stage::Landing(index) => {
                let check = landing[index]
                    .take()
                    .expect("each landing index resolves once");
                if unknown && check.head.is_some() {
                    // REQ-16: the tip cannot be read, the landing kind is UNKNOWN, and no
                    // later test of the order may exclude what might be landed: the card
                    // stays. A card without a head never asked git, so its judgment reads
                    // the records either way.
                    kept.push(check.candidate);
                    continue;
                }
                let landed = match check.head.as_deref() {
                    Some(head) => match contained.get(head) {
                        Some(super::landed::Containment::Inside) => true,
                        Some(super::landed::Containment::Outside) => false,
                        _ => facts_landed(&facts, check.candidate.card_id, Some(head)),
                    },
                    None => facts_landed(&facts, check.candidate.card_id, None),
                };
                if landed {
                    // landed_open: the leader closes it, the lane does not resume it.
                    continue;
                }
                if let Some(head) = check.head.as_deref() {
                    let newest = newest_on(&check.events, head);
                    // pass_unlanded (needs_rejoin with it): the fail test ran first, so any
                    // verdict here is a PASS.
                    if !newest.is_empty() {
                        continue;
                    }
                    // awaiting_audit: no verdict on the head and the READY note names it.
                    if check.ready.as_deref() == Some(head) {
                        continue;
                    }
                }
                // Otherwise the classification calls it `active_abandoned`: the lane resumes.
                kept.push(check.candidate);
            }
        }
    }
    Ok(kept)
}

/// Each reviewer's newest verdict on `head`, newest first — the verdicts
/// `ended_holders::Card::newest_on` judges with (D-7), so a FAIL that follows a reviewer's
/// PASS of the same head keeps the card a `fail`, and a PASS that follows a FAIL excludes it.
fn newest_on<'a>(
    events: &'a [crate::ledger::workflow::VerdictEvent],
    head: &str,
) -> Vec<&'a crate::ledger::workflow::VerdictEvent> {
    let mut newest: Vec<&crate::ledger::workflow::VerdictEvent> = Vec::new();
    for event in events.iter().rev().filter(|e| e.head == head) {
        if !newest
            .iter()
            .any(|n| n.reviewer.eq_ignore_ascii_case(&event.reviewer))
        {
            newest.push(event);
        }
    }
    newest
}

/// Whether the ledger's own landing records land the card, read the way
/// `ended_holders::landed_how` reads them (D-7): a `card.landed` record that names this head
/// — or names one when the judgment has none — or an active merged pull request record.
fn facts_landed(
    facts: &BTreeMap<i64, crate::ledger::workflow::LandingFacts>,
    card_id: i64,
    head: Option<&str>,
) -> bool {
    let Some(fact) = facts.get(&card_id) else {
        return false;
    };
    if fact.head.is_some() && (head.is_none() || fact.head.as_deref() == head) {
        return true;
    }
    fact.merged_pr.is_some()
}

/// The finished card whose recorded reservation worktree is the running folder's git worktree
/// top: `done`, or a `hold` card a withdraw or a fold closed (REQ-5, D-3). The primary
/// checkout of the repository never conflicts (SPEC-20261210-lane-start-primary-checkout
/// REQ-1): lanes start there by default, and a done card that recorded it (the mo.ai.kr
/// incident) must not block every start. `None` when no
/// record matches, when the folder is no git worktree, or when the ledger cannot be read — a
/// refusal needs its record. Reads only.
pub fn finished_worktree_conflict(project: &Path) -> Option<(String, String)> {
    let running = crate::lane_registry::running_worktree()?;
    // The primary checkout never conflicts (REQ-1): the judgment is git's own — the worktree
    // whose git dir is the git common dir — through the repository's own helpers, and a
    // judgment that cannot be made keeps today's refusal (REQ-2, the safe side).
    let primary = crate::worktree_slot::common_dir(project)
        .ok()
        .and_then(|common| crate::worktree_slot::primary_of(&common).ok());
    if primary
        .as_deref()
        .is_some_and(|primary| crate::worktree_slot::same(Path::new(running.as_str()), primary))
    {
        return None;
    }
    let opened = open_ledger_at(project, None).ok()??;
    let mut stmt = opened
        .conn()
        .prepare(&format!(
            "SELECT card.card_id, card.state, r.worktree, {} \
             FROM reservation r JOIN card ON card.card_id = r.card_id \
             WHERE r.worktree IS NOT NULL \
               AND r.reservation_id = (SELECT MAX(r2.reservation_id) FROM reservation r2 \
                                       WHERE r2.card_id = card.card_id AND r2.worktree IS NOT NULL)",
            crate::ledger::close::CLOSE_KIND_COLUMN,
        ))
        .ok()?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .ok()?;
    for row in rows {
        let Ok((card_id, state, worktree, close_kind)) = row else {
            return None;
        };
        let label = crate::ledger::close::display_state(&state, close_kind.as_deref());
        if matches!(label, "done" | "withdrawn" | "folded") && worktree == running {
            return Some((format!("C-{card_id}"), label.to_string()));
        }
    }
    None
}
