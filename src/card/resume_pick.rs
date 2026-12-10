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
/// environment (the card tests judge a fixture ledger this way).
pub fn scan_at(project: &Path, home: Option<&Path>, _now: i64) -> Result<Pick, String> {
    // `_now` stays in the signature because the callers judge at one moment; the
    // qualification itself is the launcher-exit proof alone and does not read the registry
    // lease (D-1).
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
    match found.len() {
        0 => Ok(Pick::None),
        1 => Ok(Pick::One(found.swap_remove(0))),
        _ => Ok(Pick::Many(found)),
    }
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
