//! `card review-brief` (SPEC-20261211-single-session-review): what a session with no leader needs
//! to make one reviewer teammate of its agent team. It reads the ledger, the lane registry and
//! the git folder, writes nothing and starts no process.
//!
//! The answer carries a fixed-form `instruction` for the teammate and the `spawn` values; the
//! session uses the instruction unchanged as the teammate's spawn prompt, and the teammate, a
//! session of its own, records its verdict with `card verdict` under its own session id. The
//! instruction is built from one template and holds the card's criteria, the SPEC path, the head,
//! the base, the diff command, the check receipt and the verdict command form; no note of the
//! card, no author text and no conversation text reaches it (REQ-4, REQ-5).
//!
//! The command answers only for a card in `review` whose READY range has a tier of 0 or 1 by its
//! changed paths and while no leader is registered; every other case is a refusal that names its
//! reason (`not_in_review`, `no_ready_range`, `leader_registered`, `tier_2`).

use super::auditor_candidates::ready_range;
use super::input;
use super::land::check::floor_tier;
use super::roles;
use super::spec_link;
use crate::lane_registry;
use crate::ledger::{self, LedgerError};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The variable that turns agent teams on (official Claude Code documentation).
pub const TEAMS_VAR: &str = "CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS";
/// The agent type of the reviewer teammate: an agent that has no write tools.
const AGENT_TYPE: &str = "moai-audit";
/// The model the teammate is asked for.
const MODEL: &str = "opus";
/// The commands a person types in another terminal to work with a leader or a lane.
const MODES_HELP: &str =
    "start a leader with `moai cc -l` and a reviewer lane with `moai cc -a` in other terminals";

fn db(e: rusqlite::Error) -> String {
    LedgerError::from(e).to_string()
}

/// A refusal: the reason word first, then what to do.
fn refused(reason: &str, why: &str) -> String {
    format!("card review-brief refused ({reason}): {why}")
}

/// The criteria of the card, `(seq, text)` in order.
fn criteria(conn: &Connection, card_id: i64) -> Result<Vec<(i64, String)>> {
    let mut stmt = conn
        .prepare("SELECT seq, text FROM card_ac WHERE card_id = ?1 ORDER BY seq")
        .map_err(db)?;
    let rows = stmt
        .query_map([card_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(db)?;
    rows.collect::<std::result::Result<Vec<_>, _>>().map_err(db)
}

/// The worktree of the card's newest reservation, when the ledger knows it.
fn worktree_of(conn: &Connection, card_id: i64) -> Result<Option<String>> {
    conn.query_row(
        "SELECT worktree FROM reservation WHERE card_id = ?1 AND worktree IS NOT NULL \
         ORDER BY generation DESC LIMIT 1",
        [card_id],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(db)
}

/// The fixed-form instruction of the reviewer teammate. Every value comes from the ledger rows of
/// the card, the SPEC link and git; nothing a session wrote about the change enters it.
fn instruction(
    name: &str,
    head: &str,
    base: &str,
    tier: u8,
    criteria: &[(i64, String)],
    spec: Option<&str>,
    receipt: Option<&str>,
) -> String {
    let mut text = String::new();
    text.push_str(&format!(
        "You are the independent reviewer of card {name}. You did not write this change and you \
         hold no reservation of this card. Review exactly head {head} against base {base} and the \
         criteria below.\n\n"
    ));
    text.push_str(
        "Work read-only: read files, run read-only git commands and the tests the criteria name. \
         Write nothing except the verdict command at the end. Trust only the diff and the commands \
         you ran yourself, never a claim about the change.\n\n",
    );
    text.push_str(&format!("Criteria of {name}:\n"));
    for (seq, line) in criteria {
        text.push_str(&format!("{seq}. {line}\n"));
    }
    text.push('\n');
    if let Some(spec) = spec {
        text.push_str(&format!("SPEC: .moai/specs/{spec}/spec.md\n"));
    }
    text.push_str(&format!("Diff: git diff {base}..{head}\n"));
    if let Some(receipt) = receipt {
        text.push_str(&format!("Check receipt: {receipt}\n"));
    }
    text.push_str(&format!(
        "Tier of this range by its changed paths: {tier}.\n\n"
    ));
    text.push_str(
        "Judge four things only: behaviour that differs from the criteria, data loss, a security \
         problem, a weakened gate. Any of them is a FAIL; every other finding is a non-blocking \
         line and the verdict stays PASS.\n\n",
    );
    text.push_str(&format!(
        "Record the verdict yourself, from your own session, with:\n\
         moai card verdict {name} --head {head} --base {base} --verdict <pass|fail> --tier {tier} \
         --evidence \"<one line: what you read and ran>\"\n\
         A PASS above tier 0 also takes `--receipt-head {head}` and one `--receipt-step NAME=EXIT` \
         for each step of the check receipt. If the command refuses your session, stop and say so; \
         do not try another way to record it.\n\
         Then send the team lead one message: PASS or FAIL, the head, and your non-blocking lines."
    ));
    text
}

/// A live leader entry in the registry: its mode is `leader` and its lease has not ended. A
/// registry that cannot be read counts as no leader and the reason comes back.
fn leader_registered(project: &Path, now: i64) -> (bool, Option<String>) {
    match lane_registry::session_entries(project) {
        Ok(entries) => (
            entries
                .iter()
                .any(|e| e.mode.as_deref() == Some("leader") && e.lease_until > now),
            None,
        ),
        Err(why) => (false, Some(why)),
    }
}

/// `card review-brief <card>`: see the module text. `teams` is the value of [`TEAMS_VAR`] in the
/// caller's environment.
pub fn brief(project: &Path, home: &Path, reference: &str, teams: Option<&str>) -> Result<Value> {
    let card_id = roles::card_id_of("review-brief", reference)?;
    let id = ledger::command::project_id_of(project)?;
    let reader = ledger::open_read_only(home, &id).map_err(|e| match e {
        LedgerError::Absent => super::command::ABSENT_HINT.to_string(),
        other => other.to_string(),
    })?;
    let conn = reader.conn();
    let name = input::card_name(card_id);
    let state = roles::state_of(conn, "review-brief", card_id)?;
    if state != "review" {
        return Err(refused(
            "not_in_review",
            &format!("{name} is in state `{state}`; only a card in `review` has a range to review"),
        ));
    }
    let now: i64 = conn
        .query_row("SELECT unixepoch()", [], |r| r.get(0))
        .map_err(db)?;
    let (leader, registry_error) = leader_registered(project, now);
    if leader {
        return Err(refused(
            "leader_registered",
            "a leader is registered: it assigns the reviewer (`card auditor-candidates`), a \
             teammate of this session is not the review",
        ));
    }
    let Some(range) = ready_range(project, conn, card_id)? else {
        return Err(refused(
            "no_ready_range",
            &format!("{name} has no READY note that names a head"),
        ));
    };
    let Some(base) = range.base.clone() else {
        return Err(refused(
            "no_ready_range",
            &format!("the READY note of {name} names no base"),
        ));
    };
    // The tier is computed from the changed paths; no note is read for it (REQ-3).
    let tier = floor_tier(project, &base, &range.head, 0)?;
    if tier >= 2 {
        return Err(refused(
            "tier_2",
            &format!(
                "the range of {name} changes a tier 2 path (deleting, permissions, gates, HOME \
                 or hook code); it is not reviewed by a teammate: {MODES_HELP}"
            ),
        ));
    }
    let criteria = criteria(conn, card_id)?;
    let spec = spec_link::kind_and_spec(conn, card_id)
        .map_err(db)?
        .and_then(|(_, spec)| spec);
    let short: String = range.head.chars().take(12).collect();
    let receipt = worktree_of(conn, card_id)?
        .map(|wt| format!("{wt}/target/check-affected-{short}/summary.txt"));
    let text = instruction(
        &name,
        &range.head,
        &base,
        tier,
        &criteria,
        spec.as_deref(),
        receipt.as_deref(),
    );
    let enabled = teams == Some("1");
    let mut teams_json = json!({"enabled": enabled});
    if !enabled {
        teams_json["how"] = json!(format!(
            "set {TEAMS_VAR}=1 in the environment before the session starts (or in the `env` \
             block of settings.json); moai never writes it"
        ));
    }
    let mut answer = json!({
        "action": "review-brief",
        "project_id": id,
        "name": name,
        "card_id": card_id,
        "state": "ok",
        "head": range.head,
        "base": base,
        "tier": tier,
        "instruction": text,
        "spawn": {
            "agent_type": AGENT_TYPE,
            "name": format!("reviewer-c{card_id}"),
            "model": MODEL,
        },
        "teams": teams_json,
        "writes": false,
    });
    if let Some(why) = registry_error {
        answer["registry"] = json!(format!("unread: {why}"));
    }
    Ok(answer)
}
