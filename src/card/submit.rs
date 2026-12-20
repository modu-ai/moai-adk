//! `moai card submit <card> --generation <g>`: the whole hand-in of a lane in one command (card
//! C-503, NeXT-Flow 2 step 1).
//!
//! In this order, and the ledger is written only after every step before it passed:
//!
//! 1. the preconditions: the caller holds the card at the generation, the reserved worktree is
//!    clean, its HEAD is the tip of the reserved branch, no criterion is still `open` (except
//!    those `--keep-open N,M` names: a slice of a card hands in with the rest left open, and the
//!    note lists each as `open (kept)`);
//! 2. the fast gates, all of them, so one refusal lists every failure: `diff_check`, `fmt`,
//!    `ops_rustfmt`, `tables` and `trailers`. A failing gate starts no long step;
//! 3. the receipt: a PASS summary of the same head and base is quoted, otherwise
//!    `moai check affected --card <base>..<head>` runs once;
//! 4. the READY note, built from the receipt and written through `card note`, so the receipt
//!    gate and the `leftovers:` rule judge it as they judge a hand-written one;
//! 5. `card review` (state `review`, the reserved paths given back).
//!
//! A path outside the reservation's scope is never refused: it is the `outside-scope:` line of
//! the note, which the auditor reads. The tier is the floor of the changed paths, the rule of
//! `moai bundle check`; a tier 2 head needs the lane's `guard-mutant:` lines (`--mutants FILE`).
//! The command writes no verdict and lands nothing.

use super::input;
use super::land::check::floor_tier;
use super::landed;
use super::note_terms;
use super::spec_link;
use super::work;
use crate::check_affected;
use crate::ledger::reservation;
use crate::ledger::workflow::covers;
use crate::ledger::{self, LedgerError};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

/// What the caller typed (and the tests' check program, never a flag).
pub struct SubmitRequest<'a> {
    pub card: &'a str,
    /// This session's id: the holder the reservation is fenced to.
    pub holder: &'a str,
    pub generation: i64,
    /// `--mutants FILE`: the lane's `guard-mutant:` lines, needed for a tier 2 head.
    pub mutants: Option<&'a Path>,
    /// `--keep-open N,M`: the open criteria this hand-in leaves open (SPEC-20261206-dead-session-
    /// blockers D-6). Empty means the option is absent and an open criterion is refused.
    pub keep_open: &'a [i64],
    /// A program that stands in for `moai check affected` (a debug build's test seam): run as
    /// `<program> <worktree> <base> <head> <out folder>`.
    pub check_cmd: Option<PathBuf>,
}

/// The most bytes of a `--mutants` file.
const MAX_MUTANTS_BYTES: u64 = 64 * 1024;

/// One criterion as the ledger holds it.
struct Criterion {
    seq: i64,
    text: String,
    status: String,
    evidence: Option<String>,
    reason: Option<String>,
}

/// One fast gate's result.
struct Gate {
    label: &'static str,
    /// `None` when the gate had nothing to check.
    code: Option<i32>,
    log: PathBuf,
}

fn short(rev: &str) -> &str {
    rev.get(..12).unwrap_or(rev)
}

/// One git command in `dir`: its trimmed standard output, or its failure in words.
fn git_out(dir: &Path, args: &[&str]) -> Result<String> {
    let out = landed::git(dir, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// `card submit`: see the module text.
pub fn submit(project: &Path, home: &Path, req: &SubmitRequest<'_>) -> Result<Value> {
    let refuse = |why: String| format!("card submit refused: {why}");
    let card_id = match input::parse_ref(req.card).map_err(|e| refuse(e.to_string()))? {
        input::CardRef::Id(n) => n,
        input::CardRef::SourceNumber(_) => {
            return Err(refuse(
                "name the card by its C-number (`card show #N` finds it)".to_string(),
            ))
        }
    };
    let name = input::card_name(card_id);

    // ---- 1. what the ledger holds, read once ------------------------------------------------
    let (held, criteria) = read_card(project, home, card_id)?;
    if held.holder != req.holder || held.generation != req.generation || held.status != "held" {
        return Err(refuse(format!(
            "{name} is not held by this session at generation {} (it is held by {} at generation {}, \
             status {}); `card show {name}` reads the reservation",
            req.generation, held.holder, held.generation, held.status
        )));
    }
    let worktree = PathBuf::from(
        held.worktree
            .clone()
            .ok_or_else(|| refuse(format!("{name}'s reservation names no worktree")))?,
    );
    let branch = held
        .branch
        .clone()
        .ok_or_else(|| refuse(format!("{name}'s reservation names no branch")))?;
    if !worktree.is_dir() {
        return Err(refuse(format!(
            "the reserved worktree {} is not a folder",
            worktree.display()
        )));
    }

    // ---- 2. preconditions, listed together --------------------------------------------------
    let mut problems: Vec<String> = Vec::new();
    let status = git_out(
        &worktree,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )
    .map_err(refuse)?;
    // The tool's own untracked output (the runtime state folder, the root `target/`) is no work:
    // the same judgment as the reclaim gate (SPEC-20261218-target-output-clean REQ-3, REQ-4).
    let state = super::early_reclaim::state_prefix(&worktree);
    let dirty: Vec<&str> = status
        .lines()
        .filter(|l| !super::early_reclaim::is_tool_cache_entry(&state, l))
        .collect();
    if !dirty.is_empty() {
        let listed: Vec<&str> = dirty.iter().copied().take(20).collect();
        problems.push(format!(
            "the worktree is not clean ({} path(s); commit or remove them): {}",
            dirty.len(),
            listed.join(" | ")
        ));
    }
    let head = git_out(&worktree, &["rev-parse", "HEAD"]).map_err(refuse)?;
    let on = git_out(&worktree, &["symbolic-ref", "--short", "-q", "HEAD"]).unwrap_or_default();
    let tip =
        git_out(&worktree, &["rev-parse", &format!("refs/heads/{branch}")]).unwrap_or_default();
    if on != branch || tip != head {
        problems.push(format!(
            "HEAD ({}) is not the tip of the reserved branch {branch} (on `{on}`, tip {})",
            short(&head),
            short(&tip)
        ));
    }
    let mut kept: Vec<i64> = req.keep_open.to_vec();
    kept.sort_unstable();
    kept.dedup();
    if kept.is_empty() {
        for c in criteria.iter().filter(|c| c.status == "open") {
            problems.push(format!(
                "criterion {} is still open (\"{}\"); mark it with `card criterion {name} {} --generation {} --met --evidence REF` or withdraw it",
                c.seq, c.text, c.seq, req.generation
            ));
        }
    } else {
        // `--keep-open` names the open criteria this hand-in leaves open, all of them: a number
        // that is no criterion or not open, and an open criterion left out, each stop the command
        // here, before any gate or check, with the ledger unchanged (REQ-21).
        for n in &kept {
            match criteria.iter().find(|c| c.seq == *n) {
                None => problems.push(format!(
                    "--keep-open names criterion {n}, which {name} does not have"
                )),
                Some(c) if c.status != "open" => problems.push(format!(
                    "--keep-open names criterion {n}, which is {} and not open; it keeps open criteria only",
                    c.status
                )),
                Some(_) => {}
            }
        }
        for c in criteria
            .iter()
            .filter(|c| c.status == "open" && !kept.contains(&c.seq))
        {
            problems.push(format!(
                "criterion {} is open and not named in --keep-open (\"{}\"); name it there, or mark it with `card criterion {name} {} --generation {} --met --evidence REF` or withdraw it",
                c.seq, c.text, c.seq, req.generation
            ));
        }
    }
    if criteria.iter().all(|c| c.status != "met") && problems.is_empty() {
        problems.push("no criterion of the card is met".to_string());
    }
    if !problems.is_empty() {
        return Err(refuse(format!(
            "the card is not ready to hand in (ledger unchanged):\n  - {}",
            problems.join("\n  - ")
        )));
    }

    // ---- 3. the range, the tier and the paths outside the scope ------------------------------
    // The hand-in runs on NeXT-Flow (card C-971): a profile that names another flow stops here
    // with the way back, instead of the bare branch refusal. A profile that cannot be read, or
    // names no work_flow, falls through: `landed::integration_branch` refuses below, as it did.
    if let Ok((profile, _)) = crate::profile::read_profile(project) {
        if let Some(w) = profile
            .work_flow
            .filter(|w| !crate::profile::is_local_flow(&w.flow))
        {
            return Err(refuse(format!(
                "the profile's work_flow is `{}`, not NeXT-Flow; the hand-in runs on NeXT-Flow, \
                 so pick NeXT-Flow when `/moai project` asks for the git work flow, or set \
                 `work_flow.flow: next-flow` in `.moai/project.yaml`, then submit again",
                w.flow
            )));
        }
    }
    let integration = landed::integration_branch(project).map_err(refuse)?;
    let base = git_out(&worktree, &["merge-base", &integration, &head]).map_err(|e| {
        refuse(format!(
            "no merge base of {integration} and {} ({e})",
            short(&head)
        ))
    })?;
    let range = format!("{base}..{head}");
    let changed = changed_paths(&worktree, &base, &head).map_err(refuse)?;
    // A path a recorded line-lease of this card covers is an accounted write, not an outside one
    // (SPEC-20261204-stale-base-join-guidance REQ-5): the reopen refill leaves shared files out
    // of the reservation, and the lease events are the record of the legal write.
    let leased = lease_covered(project, home, card_id).map_err(refuse)?;
    let outside: Vec<String> = changed
        .iter()
        .filter(|p| !held.write_scope.iter().any(|s| covers(s, p)))
        .filter(|p| !leased.iter().any(|l| l.eq_ignore_ascii_case(p)))
        .cloned()
        .collect();
    let tier = floor_tier(project, &base, &head, 0).map_err(refuse)?;
    // SPEC-20261216-landing-ledger-rules REQ-6: a hand-in of a card linked to a SPEC (any tier)
    // refuses when that SPEC's `## Result` lacks an `AC-<n>` line for a criterion — the
    // `result_missing` rule `moai bundle check` applies — before the fast gates, so no check is
    // started and the ledger is unchanged. A card with no SPEC link is not touched.
    let (kind, linked) = card_kind_spec(project, home, card_id, &name).map_err(refuse)?;
    if let Some(why) = super::finish::result_line_refusal(project, linked.as_deref(), &head) {
        return Err(refuse(format!(
            "{why}; no check was started and the ledger is unchanged"
        )));
    }
    // A tier 2 change lands under an approved SPEC (SPEC-20261206-land-preflight REQ-7): the hand-in
    // says so now, before any check, instead of the landing saying so an hour later. Paths that
    // cannot be read refuse above, as they always did.
    if tier >= 2 {
        // The gate `card review` runs too (SPEC-20261209-card-review-spec-link REQ-5).
        let gate = spec_link::spec_gate(project, &name, &kind, linked.as_deref(), &head);
        if let Some(why) = gate.refusal(&name) {
            return Err(refuse(format!(
                "{why}; no check was started and the ledger is unchanged"
            )));
        }
        if !gate.checked {
            return Err(refuse(format!(
                "the SPEC link of a tier 2 range could not be read ({}); no check was started and \
                 the ledger is unchanged",
                gate.reason.unwrap_or_default()
            )));
        }
    }
    let mutants = read_mutants(req.mutants, tier).map_err(refuse)?;
    // The size of the hand-in: advice only, never a refusal (SPEC-20261215-card-size-cap).
    let size = super::size_cap::count(&worktree, &base, &head);
    let size_cap = super::size_cap::cap(project);
    // ---- 3b. the stale and copy warnings: advisory, never a refusal --------------------------
    // The warnings compare commits, so the tip is resolved to its hash here: the branch name
    // compares unequal to every hash and made the stale_base warnings fire on a head whose
    // base equals the local integration tip (four lanes re-measured the same misfire).
    let tip = git_out(project, &["rev-parse", &integration])
        .map_err(refuse)?
        .trim()
        .to_string();
    let stale = stale_warnings(project, &worktree, &head, &base, &tip).map_err(refuse)?;

    // ---- 4. the fast gates, every one, before any long step ---------------------------------
    let logs = worktree
        .join("target")
        .join(format!("submit-{}", short(&head)));
    fs::create_dir_all(&logs)
        .map_err(|e| refuse(format!("cannot create {}: {e}", logs.display())))?;
    let gates = fast_gates(&worktree, &range, &changed, &branch, &logs);
    let failed: Vec<&Gate> = gates
        .iter()
        .filter(|g| g.code.is_some_and(|c| c != 0))
        .collect();
    if !failed.is_empty() {
        let lines: Vec<String> = failed
            .iter()
            .map(|g| {
                format!(
                    "{} exit {} (log {})",
                    g.label,
                    g.code.unwrap_or(1),
                    g.log.display()
                )
            })
            .collect();
        return Err(refuse(format!(
            "{} fast gate(s) failed; no long step was started and the ledger is unchanged:\n  - {}",
            failed.len(),
            lines.join("\n  - ")
        )));
    }

    // ---- 5. the receipt: quote a PASS of this head and base, or run the check once ---------
    let receipt_dir = worktree
        .join("target")
        .join(format!("check-affected-{}", short(&head)));
    let summary_path = receipt_dir.join(super::ready_receipt::SUMMARY_FILE);
    let (summary, reused) = match pass_summary(&summary_path, &head, &base) {
        Some(line) => (line, true),
        None => {
            renew_before_check(project, home, &name, req.holder, req.generation)?;
            let code = run_check(&worktree, &base, &head, &receipt_dir, &logs, req)?;
            match pass_summary(&summary_path, &head, &base) {
                Some(line) => (line, false),
                None => {
                    let said = fs::read_to_string(&summary_path)
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|_| "no summary was written".to_string());
                    let mut message = format!(
                        "the check did not end in result=PASS; no note and no review were written (only the lease renewal before the check is in the ledger)\n  - summary: {said}\n  - check program exit {code} (the summary decides)\n  - log folder: {}",
                        receipt_dir.display()
                    );
                    // A FAIL gets the failing tests that the base's recorded check lists too
                    // (SPEC-20261206-dead-session-blockers REQ-7, REQ-8); the refusal is the
                    // same with or without them (REQ-9).
                    let words: Vec<&str> = said.split(' ').collect();
                    if super::ready_receipt::result_of(&words) == Ok("FAIL") {
                        message.push_str("\n  - ");
                        message.push_str(&super::base_failures::diagnosis(
                            project,
                            &base,
                            &receipt_dir,
                        ));
                    }
                    return Err(refuse(message));
                }
            }
        }
    };

    // ---- 6. the READY note, then the hand-in -------------------------------------------------
    // SPEC-20261217-release-rehearsal REQ-15: a head that changes a path of the release set
    // carries the rehearsal run of this head, or a gap line (observe mode: recorded, never refused).
    let rehearsal = rehearsal_lines(&worktree, &name, req.generation, &head, &changed);
    let text = ready_text(&NoteParts {
        rehearsal: &rehearsal,
        card: &name,
        head: &head,
        base: &base,
        branch: &branch,
        tier,
        summary: &summary,
        reused,
        gates: &gates,
        receipt_dir: &receipt_dir,
        criteria: &criteria,
        outside: &outside,
        mutants: &mutants,
        kept: &kept,
        size: &size,
        size_cap,
    });
    let noted = work::note(
        project,
        home,
        &name,
        &work::NoteRequest {
            kind: "report",
            text: text.as_bytes(),
            reference: None,
            by: None,
            session: Some(req.holder),
        },
    )?;
    let moved = work::review_keeping(project, home, &name, req.holder, req.generation, &[])?;
    let next = work::next(project, home, Some(req.holder))
        .ok()
        .and_then(|v| v.get("next").cloned())
        .unwrap_or(Value::Null);
    let mut answer = json!({
        "action": "submit", "name": name, "card_id": card_id,
        "head": head, "base": base, "tier": tier, "state": "review",
        "note_id": noted["note_id"],
        "receipt": {"reused": reused, "summary": summary, "folder": receipt_dir},
        "outside_scope": outside,
        "given_back": moved["given_back"],
        "next": next,
        "writes": true,
    });
    // The review is recorded even when the lease could not be held for the audit; the answer
    // says so (SPEC-20261125-review-lease-hold REQ-1) instead of dropping the warning.
    let mut warnings: Vec<Value> = stale.iter().map(|w| json!(w)).collect();
    if let Some(w) = super::size_cap::warning(&size, size_cap) {
        warnings.push(json!(w));
    }
    if let Some(more) = moved.get("warnings").and_then(Value::as_array) {
        warnings.extend(more.iter().cloned());
    }
    if !warnings.is_empty() {
        answer["warnings"] = Value::Array(warnings);
    }
    Ok(answer)
}

/// The reservation the card holds and its criteria, from a read-only ledger.
fn read_card(
    project: &Path,
    home: &Path,
    card_id: i64,
) -> Result<(reservation::Reservation, Vec<Criterion>)> {
    let id = ledger::command::project_id_of(project)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => {
            return Err("card submit refused: the project has no ledger".to_string())
        }
        Err(e) => return Err(e.to_string()),
    };
    let held = reservation::current(ledger.conn(), card_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            format!(
                "card submit refused: {} holds no reservation",
                input::card_name(card_id)
            )
        })?;
    let mut st = ledger
        .conn()
        .prepare(
            "SELECT seq, text, status, evidence_ref, withdrawn_reason FROM card_ac \
             WHERE card_id = ?1 ORDER BY seq",
        )
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([card_id], |r| {
            Ok(Criterion {
                seq: r.get(0)?,
                text: r.get(1)?,
                status: r.get(2)?,
                evidence: r.get(3)?,
                reason: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok((held, rows))
}

/// The card's kind and the SPEC id it names, for the SPEC link gate. `Err` when the ledger cannot
/// answer.
fn card_kind_spec(
    project: &Path,
    home: &Path,
    card_id: i64,
    name: &str,
) -> Result<(String, Option<String>)> {
    let id = ledger::command::project_id_of(project)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        Err(LedgerError::Absent) => return Err("the project has no ledger".to_string()),
        Err(e) => return Err(e.to_string()),
    };
    let Some((kind, spec)) =
        super::spec_link::kind_and_spec(ledger.conn(), card_id).map_err(|e| e.to_string())?
    else {
        return Err(format!("{name} is not in the ledger"));
    };
    Ok((kind, spec))
}

/// The paths a recorded line-lease of the card covers: every `card.scope` event whose reason is
/// `line lease` contributes the paths its `to` list adds over `from`, and one whose reason is
/// `line lease ended` contributes its `given_back` list (SPEC-20261204-stale-base-join-guidance
/// REQ-5).
fn lease_covered(project: &Path, home: &Path, card_id: i64) -> Result<Vec<String>> {
    let id = ledger::command::project_id_of(project)?;
    let ledger = match ledger::open_read_only(home, &id) {
        Ok(l) => l,
        // No ledger cannot happen here (the card was read above), but a missing file reads as no
        // lease rather than as a failure.
        Err(LedgerError::Absent) => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut st = ledger
        .conn()
        .prepare(
            "SELECT payload FROM event WHERE card_id = ?1 AND kind = 'card.scope' \
             ORDER BY event_id",
        )
        .map_err(|e| e.to_string())?;
    let mut leased: Vec<String> = Vec::new();
    let rows = st
        .query_map([card_id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    for row in rows {
        let payload: Value =
            serde_json::from_str(&row.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        match payload["reason"].as_str().unwrap_or("") {
            "line lease" => {
                let from = string_list(&payload["from"]);
                for p in string_list(&payload["to"]) {
                    let known = |list: &[String]| list.iter().any(|l| l.eq_ignore_ascii_case(&p));
                    if !known(&from) && !known(&leased) {
                        leased.push(p);
                    }
                }
            }
            "line lease ended" => {
                for p in string_list(&payload["given_back"]) {
                    if !leased.iter().any(|l| l.eq_ignore_ascii_case(&p)) {
                        leased.push(p);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(leased)
}

/// The strings of a JSON array value.
fn string_list(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The paths `base..head` changes (new names of renames included), sorted.
fn changed_paths(dir: &Path, base: &str, head: &str) -> Result<Vec<String>> {
    let out = git_out(
        dir,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            &format!("{base}..{head}"),
        ],
    )?;
    let mut paths: Vec<String> = out.lines().map(str::to_string).collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// How many commits of one side the patch-id copy scan reads at most.
const COPY_SCAN_COMMITS: usize = 200;

/// The advisory warnings of a head the integration branch left behind (SPEC-20261204-stale-base-join-guidance
/// REQ-3, REQ-4): the tip off the head's first-parent line, a merge base older than the tip, and
/// a range commit whose patch-id equals a commit already on the integration branch. A warning
/// never refuses: the leader's join landing works as before.
fn stale_warnings(
    project: &Path,
    worktree: &Path,
    head: &str,
    base: &str,
    tip: &str,
) -> Result<Vec<String>> {
    let mut warnings: Vec<String> = Vec::new();
    if landed::standing(project, head, tip)
        .map_err(|e| format!("git could not place {head} against {tip}: {e}"))?
        == landed::Standing::Stale
    {
        warnings.push(format!(
            "stale_base ahead of the audit: the integration tip {tip} is not on the first-parent \
             line of {head}; a merge with the tip as its first parent passes — from a fresh \
             worktree at the tip run `git merge --no-ff <head>`, then land that merge head"
        ));
    }
    if base != tip && is_ancestor_of_tip(project, base, tip) {
        warnings.push(format!(
            "the merge base {base} is older than the integration tip {tip}: the head does not \
             sit on the tip"
        ));
    }
    if let Some(sha) = patch_id_copy(project, worktree, base, head, tip)? {
        warnings.push(format!(
            "{sha} of the range is a patch-id copy of a commit already on the integration branch"
        ));
    }
    Ok(warnings)
}

/// `merge-base --is-ancestor` answers 0 when `a` is an ancestor of `b`.
fn is_ancestor_of_tip(project: &Path, a: &str, b: &str) -> bool {
    crate::landcore::is_ancestor(project, a, b)
        .map(|out| out.status.code() == Some(0))
        .unwrap_or(false)
}

/// The first range commit whose `git patch-id` equals a patch-id of a commit on the integration
/// branch (the recent `COPY_SCAN_COMMITS` of its first-parent line), if any.
fn patch_id_copy(
    project: &Path,
    worktree: &Path,
    base: &str,
    head: &str,
    tip: &str,
) -> Result<Option<String>> {
    let range = format!("{base}..{head}");
    let lane = crate::landcore::log_patch_text(worktree, &range, COPY_SCAN_COMMITS)
        .map_err(|e| refuse_text("the range's patches", &e))?;
    if !lane.status.success() {
        return Err(format!(
            "git log of {range} failed: {}",
            String::from_utf8_lossy(&lane.stderr).trim()
        ));
    }
    let lane_ids = patch_id_pairs(project, &String::from_utf8_lossy(&lane.stdout))?;
    if lane_ids.is_empty() {
        return Ok(None);
    }
    let tip_text = crate::landcore::log_patch_text(project, tip, COPY_SCAN_COMMITS)
        .map_err(|e| refuse_text("the integration branch's patches", &e))?;
    if !tip_text.status.success() {
        return Err(format!(
            "git log of {tip} failed: {}",
            String::from_utf8_lossy(&tip_text.stderr).trim()
        ));
    }
    let tip_ids = patch_id_pairs(project, &String::from_utf8_lossy(&tip_text.stdout))?;
    for (patch, sha) in lane_ids {
        if tip_ids.iter().any(|(t, _)| t == &patch) {
            return Ok(Some(sha));
        }
    }
    Ok(None)
}

fn refuse_text(what: &str, e: &str) -> String {
    format!("git could not read {what}: {e}")
}

/// The `(patch id, commit id)` pairs `git patch-id --stable` answers for a log text. The filter
/// reads no repository, so it runs in `project` for a valid working folder only.
fn patch_id_pairs(project: &Path, log_text: &str) -> Result<Vec<(String, String)>> {
    let out = crate::landcore::patch_ids_of(project, log_text)
        .map_err(|e| format!("git patch-id failed: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git patch-id failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some((parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect())
}

/// The `guard-mutant:` lines of `--mutants`: required for tier 2, read for any tier when given,
/// and every line of the file must be one such line.
fn read_mutants(file: Option<&Path>, tier: u8) -> Result<Vec<String>> {
    let Some(file) = file else {
        if tier >= 2 {
            return Err(format!(
                "the head is tier {tier} (a path under the tier 2 floor): pass `--mutants FILE` with one \
                 `guard-mutant: <test> | <code removed> | exit <n>` line per new guard test, or \
                 `guard-mutant: none | <reason>`"
            ));
        }
        return Ok(Vec::new());
    };
    let meta =
        fs::metadata(file).map_err(|e| format!("cannot read --mutants {}: {e}", file.display()))?;
    if !meta.is_file() || meta.len() > MAX_MUTANTS_BYTES {
        return Err(format!(
            "--mutants {} is not a regular file of at most {MAX_MUTANTS_BYTES} bytes",
            file.display()
        ));
    }
    let text = fs::read_to_string(file)
        .map_err(|e| format!("cannot read --mutants {}: {e}", file.display()))?;
    let mut lines = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !line.starts_with("guard-mutant: ") {
            return Err(format!(
                "--mutants holds a line that is not `guard-mutant: <test> | <code removed> | exit <n>`: {line}"
            ));
        }
        lines.push(line.to_string());
    }
    if lines.is_empty() && tier >= 2 {
        return Err("--mutants holds no `guard-mutant:` line".to_string());
    }
    Ok(lines)
}

/// Runs one program with its output in `log`; its exit code (127 when it cannot start).
fn run_logged(dir: &Path, program: &str, args: &[String], log: &Path, unset: &[&str]) -> i32 {
    let Ok(file) = fs::File::create(log) else {
        return 127;
    };
    let Ok(err) = file.try_clone() else {
        return 127;
    };
    let mut cmd = Command::new(program);
    if program == "git" {
        crate::identity::scrub_git_env(&mut cmd);
    }
    cmd.args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(err);
    for var in unset {
        cmd.env_remove(var);
    }
    match cmd.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(_) => 127,
    }
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

/// This program, to start `moai trailer-check` and `moai check affected` as the user would.
fn this_program() -> Result<String> {
    std::env::current_exe()
        .map_err(|e| format!("cannot find this program to run a check: {e}"))
        .map(|p| p.to_string_lossy().into_owned())
}

/// Every fast gate of the range, run to the end (each result is kept, none stops the others).
fn fast_gates(
    worktree: &Path,
    range: &str,
    changed: &[String],
    branch: &str,
    logs: &Path,
) -> Vec<Gate> {
    let log = |n: usize, label: &str| logs.join(format!("{n:02}-{label}.log"));
    let mut gates = Vec::new();

    // diff_check: whitespace errors the range adds.
    let path = log(1, "diff_check");
    let code = match landed::git(worktree, &["diff", "--check", range]) {
        Ok(out) => {
            let mut text = out.stdout.clone();
            text.extend_from_slice(&out.stderr);
            let _ = fs::write(&path, text);
            out.status.code().unwrap_or(1)
        }
        Err(e) => {
            let _ = fs::write(&path, e);
            127
        }
    };
    gates.push(Gate {
        label: "diff_check",
        code: Some(code),
        log: path,
    });

    // fmt: only a Cargo project has one.
    let path = log(2, "fmt");
    let code = worktree.join("Cargo.toml").is_file().then(|| {
        run_logged(
            worktree,
            "cargo",
            &strings(&["fmt", "--all", "--", "--check"]),
            &path,
            &[],
        )
    });
    gates.push(Gate {
        label: "fmt",
        code,
        log: path,
    });

    // ops_rustfmt: `cargo fmt` does not reach `src/ops` as written in this project.
    let path = log(3, "ops_rustfmt");
    let ops: Vec<String> = changed
        .iter()
        .filter(|p| p.starts_with("src/ops/") && p.ends_with(".rs") && worktree.join(p).is_file())
        .cloned()
        .collect();
    let code = (!ops.is_empty()).then(|| {
        let mut args = strings(&["--edition", "2021", "--check"]);
        args.extend(ops);
        run_logged(worktree, "rustfmt", &args, &path, &[])
    });
    gates.push(Gate {
        label: "ops_rustfmt",
        code,
        log: path,
    });

    // tables: an added top-level test file must be in the area table and the allow list.
    let path = log(4, "tables");
    let code = table_gate(worktree, range, &path);
    gates.push(Gate {
        label: "tables",
        code,
        log: path,
    });

    // trailers: every commit of the range carries the identity trailers in one final block.
    let path = log(5, "trailers");
    let code = match this_program() {
        Ok(me) => run_logged(
            worktree,
            &me,
            &strings(&[
                "trailer-check",
                range,
                "--dir",
                &worktree.to_string_lossy(),
                "--branch",
                branch,
            ]),
            &path,
            &[],
        ),
        Err(e) => {
            let _ = fs::write(&path, e);
            127
        }
    };
    gates.push(Gate {
        label: "trailers",
        code: Some(code),
        log: path,
    });
    gates
}

/// The table check of `check affected`'s `test_tables` step, for a range that adds a top-level
/// `tests/*.rs` file: `None` when it adds none; otherwise 0 or 1 with the verdict lines in `log`.
fn table_gate(worktree: &Path, range: &str, log: &Path) -> Option<i32> {
    let added = git_out(
        worktree,
        &[
            "diff",
            "--name-only",
            "--diff-filter=A",
            "--no-renames",
            range,
        ],
    )
    .ok()?;
    let adds_test = added.lines().any(|p| {
        p.strip_prefix("tests/")
            .and_then(|r| r.strip_suffix(".rs"))
            .is_some_and(|s| !s.contains('/'))
    });
    if !adds_test {
        return None;
    }
    let lines = match check_affected::read_facts(worktree, range) {
        Ok(facts) => {
            let mut lines = check_affected::table_violations(
                &facts.added,
                &facts.tests,
                facts.areas_text.as_deref(),
                facts.allow_text.as_deref(),
                &facts.moved,
            );
            lines.extend(check_affected::scan_violations(
                &facts.added,
                &facts.tests,
                facts.scan_list.as_deref(),
                facts.tracked.as_deref(),
            ));
            for (table, error) in &facts.unreadable {
                lines.push(format!(
                    "{table}: the table exists but cannot be read ({error})"
                ));
            }
            lines
        }
        Err(e) => vec![format!("the range cannot be read: {e}")],
    };
    let _ = fs::write(log, lines.join("\n"));
    Some(i32::from(!lines.is_empty()))
}

/// The summary line of a PASS receipt of this head and base, or `None`: the file is one line,
/// names this head and this base, is no `--lane` run and ends in `result=PASS`. The receipt gate
/// of `card note` judges the same file again when the note is written, so a stricter reading
/// there only makes the check run.
fn pass_summary(path: &Path, head: &str, base: &str) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let line = text.strip_suffix('\n').unwrap_or(&text);
    if line.contains('\n') {
        return None;
    }
    let words: Vec<&str> = line.split(' ').collect();
    let named = |key: &str| words.iter().find_map(|w| w.strip_prefix(key));
    let same_base = named("base=").is_some_and(|b| b.len() >= 12 && base.starts_with(b));
    (words.first() == Some(&"check-affected")
        && named("head=") == Some(short(head))
        && same_base
        && !words.contains(&"selection=lane")
        && super::ready_receipt::result_of(&words) == Ok("PASS"))
    .then(|| line.to_string())
}

/// Renews the lane's own reservation once, right before the long check starts, so a check that
/// outlasts the lease cannot end the lease it runs under
/// (SPEC-20261206-dead-session-blockers REQ-5). A renewal the ledger refuses (another holder or
/// generation) stops the hand-in before the check and writes nothing (REQ-6).
pub fn renew_before_check(
    project: &Path,
    home: &Path,
    card: &str,
    holder: &str,
    generation: i64,
) -> Result<()> {
    let refused = |e: String| {
        format!(
            "card submit refused: the lease renewal of {card} before the check was refused \
             ({e}); the check was not started and the ledger is unchanged"
        )
    };
    // A refused fenced write records its rejection in the ledger, so the reservation is read
    // first, read-only and with the rule the renewal itself uses (an ended lease still renews).
    let card_id = match input::parse_ref(card).map_err(|e| refused(e.to_string()))? {
        input::CardRef::Id(n) => n,
        input::CardRef::SourceNumber(_) => {
            return Err(refused("name the card by its C-number".into()))
        }
    };
    let id = ledger::command::project_id_of(project).map_err(refused)?;
    let ro = ledger::open_read_only(home, &id).map_err(|e| refused(e.to_string()))?;
    reservation::fence_check_with(&ro, card_id, holder, generation, false)
        .map_err(|e| refused(e.to_string()))?;
    drop(ro);
    work::renew(project, home, card, holder, generation, None)
        .map(|_| ())
        .map_err(refused)
}

/// Runs the long check once: the test seam when the caller gave one, else `moai check affected
/// --card <range>` with the session id unset (as the rules say). Its exit code.
fn run_check(
    worktree: &Path,
    base: &str,
    head: &str,
    receipt_dir: &Path,
    logs: &Path,
    req: &SubmitRequest<'_>,
) -> Result<i32> {
    let log = logs.join("06-check_affected.log");
    Ok(match &req.check_cmd {
        Some(program) => run_logged(
            worktree,
            &program.to_string_lossy(),
            &[
                worktree.to_string_lossy().into_owned(),
                base.to_string(),
                head.to_string(),
                receipt_dir.to_string_lossy().into_owned(),
            ],
            &log,
            &[],
        ),
        None => {
            let me = this_program()?;
            run_logged(
                worktree,
                &me,
                &[
                    "check".to_string(),
                    "affected".to_string(),
                    "--card".to_string(),
                    format!("{base}..{head}"),
                    "--dir".to_string(),
                    worktree.to_string_lossy().into_owned(),
                ],
                &log,
                &["CLAUDE_CODE_SESSION_ID"],
            )
        }
    })
}

/// What the READY note is made of.
struct NoteParts<'a> {
    card: &'a str,
    head: &'a str,
    base: &'a str,
    branch: &'a str,
    tier: u8,
    summary: &'a str,
    reused: bool,
    gates: &'a [Gate],
    receipt_dir: &'a Path,
    criteria: &'a [Criterion],
    outside: &'a [String],
    mutants: &'a [String],
    /// The open criteria `--keep-open` named: each is listed as `open (kept)`.
    kept: &'a [i64],
    /// The lines the range changes and the cap they are worded against (`size_cap`).
    size: &'a Result<u64>,
    size_cap: u32,
    /// The `rehearsal:` line, or its gap line, of a head that changes a release-set path; empty
    /// for any other head.
    rehearsal: &'a [String],
}

/// Whether `path` belongs to the release set (SPEC-20261217-release-rehearsal REQ-15): the
/// release workflows, the check call, the land gate files, the installers, the toolchain pin and
/// the HeadVer head.
pub(crate) fn is_release_set_path(path: &str) -> bool {
    if let Some(file) = path.strip_prefix(".github/workflows/") {
        return !file.contains('/')
            && file.ends_with(".yml")
            && (file.starts_with("release")
                || file.starts_with("land-gate")
                || file == "candidate-target.yml");
    }
    path.starts_with("install/") || path == "rust-toolchain.toml" || path == "HEADVER"
}

/// The `rehearsal:` line a head's receipt folder holds: `rehearsal run=<id> head=<40hex> ...
/// result=<PASS|FAIL>` read from `target/rehearsal-<head12>/summary.txt` becomes `rehearsal: <run
/// id> head=<40hex> <result>`. `None` when the folder holds no line of this head.
fn rehearsal_evidence(worktree: &Path, head: &str) -> Option<String> {
    let path = worktree
        .join("target")
        .join(format!("rehearsal-{}", short(head)))
        .join("summary.txt");
    let text = fs::read_to_string(path).ok()?;
    let words: Vec<&str> = text.trim().split(' ').collect();
    if words.first() != Some(&"rehearsal") {
        return None;
    }
    let field = |key: &str| {
        words
            .iter()
            .find_map(|w| w.strip_prefix(key))
            .map(str::to_string)
    };
    let run = field("run=")?;
    let named = field("head=")?;
    let result = field("result=")?;
    (named == head && run.chars().all(|c| c.is_ascii_digit()) && !run.is_empty())
        .then(|| format!("rehearsal: {run} head={named} {result}"))
}

/// The READY lines of REQ-15: none when the range changes no release-set path; the `rehearsal:`
/// line when the receipt folder holds this head's run; else one gap line that names the changed
/// paths and the command. Observe mode: the gap is recorded and nothing is refused until a
/// recorded decision switches it to `enforce`.
fn rehearsal_lines(
    worktree: &Path,
    card: &str,
    generation: i64,
    head: &str,
    changed: &[String],
) -> Vec<String> {
    let touched: Vec<&str> = changed
        .iter()
        .map(String::as_str)
        .filter(|p| is_release_set_path(p))
        .collect();
    if touched.is_empty() {
        return Vec::new();
    }
    if let Some(line) = rehearsal_evidence(worktree, head) {
        return vec![line];
    }
    let shown: Vec<&str> = touched.iter().copied().take(5).collect();
    let more = touched.len() - shown.len();
    vec![format!(
        "gap: rehearsal: none for head {head}; the range changes a release-set path ({}{}); run \
         `moai card ci-check {card} --generation {generation} --rehearsal` (observe mode: \
         recorded, not refused)",
        shown.join(", "),
        if more > 0 {
            format!(", +{more} more")
        } else {
            String::new()
        }
    )]
}

/// The READY note. The first line is the submission marker the receipt gate reads; the last is
/// the one `leftovers:` line (the tree was clean, and `target/` is expected state).
fn ready_text(p: &NoteParts<'_>) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "LANE-READY-INTEGRATION {} head={}\n",
        p.card, p.head
    ));
    out.push_str(&format!(
        "base: {}\nbranch: {}\ntier: {}\naudit-tier: {}\n",
        p.base, p.branch, p.tier, p.tier
    ));
    out.push_str(&format!(
        "receipt ({}): {}\nlog folder: {}\n",
        if p.reused {
            "quoted, not run again"
        } else {
            "run by submit"
        },
        p.summary,
        p.receipt_dir.display()
    ));
    let gates: Vec<String> = p
        .gates
        .iter()
        .map(|g| match g.code {
            Some(c) => format!("{}={c}", g.label),
            None => format!("{}=skipped", g.label),
        })
        .collect();
    out.push_str(&format!("fast gates: {}\n", gates.join(" ")));
    out.push_str(&super::size_cap::size_line(p.size, p.size_cap));
    out.push('\n');
    if let Some(w) = super::size_cap::warning(p.size, p.size_cap) {
        out.push_str(&w);
        out.push('\n');
    }
    out.push_str("criteria:\n");
    // C-802: the copied evidence and reason are text the card already holds, recorded maybe
    // before the word list existed. The note screen checks the whole body, so the copy is
    // rewritten with the word to write instead and one line says so; the stored text on the
    // card stays as it was.
    let mut stored_rewritten = 0usize;
    for c in p.criteria {
        match c.status.as_str() {
            "open" if p.kept.contains(&c.seq) => {
                let (text, changed) = note_terms::rewrite(&c.text);
                stored_rewritten += usize::from(changed);
                out.push_str(&format!("  {} open (kept): {}\n", c.seq, text));
            }
            "met" => {
                let (evidence, changed) = note_terms::rewrite(c.evidence.as_deref().unwrap_or(""));
                stored_rewritten += usize::from(changed);
                out.push_str(&format!("  {} met: {}\n", c.seq, evidence));
            }
            _ => {
                let copied = c.reason.as_deref().unwrap_or(&c.text);
                let (reason, changed) = note_terms::rewrite(copied);
                stored_rewritten += usize::from(changed);
                out.push_str(&format!("  {} {}: {}\n", c.seq, c.status, reason));
            }
        }
    }
    if stored_rewritten > 0 {
        out.push_str(&format!(
            "stored-terms: {stored_rewritten} copied text(s) rewritten with the word list's \
             replacements; the stored evidence on the card stays as it was\n"
        ));
    }
    if p.outside.is_empty() {
        out.push_str("outside-scope: none\n");
    } else {
        out.push_str(&format!("outside-scope: {}\n", p.outside.join(", ")));
    }
    for m in p.mutants {
        out.push_str(m);
        out.push('\n');
    }
    for line in p.rehearsal {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("leftovers: none\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C-818: a reused result (`reused_of=` after its result word) is a receipt of the head it
    /// names, so a submit quotes it instead of running the check again and refusing the answer.
    #[test]
    fn a_reused_summary_is_quoted_as_the_receipt_of_its_head() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("summary.txt");
        let head = "0123456789abcdef0123456789abcdef01234567";
        let base = "aaaaaaaaaaaabbbbbbbbbbbbccccccccccccdddd";
        let line = "check-affected base=aaaaaaaaaaaa head=0123456789ab targets=1 scans=none selection=card test-threads=4 test=0 result=PASS reused_of=/t/out reuse_wait=2".to_string();
        fs::write(&path, format!("{line}\n")).unwrap();
        assert_eq!(pass_summary(&path, head, base), Some(line.clone()));
        // The verdict stays the one result word: a failure after the reuse mark is no receipt.
        let failed = line.replace("result=PASS", "result=FAIL");
        fs::write(&path, format!("{failed}\n")).unwrap();
        assert_eq!(pass_summary(&path, head, base), None);
        let twice = format!("{line} result=FAIL");
        fs::write(&path, format!("{twice}\n")).unwrap();
        assert_eq!(pass_summary(&path, head, base), None);
    }

    /// The test seam for the long check is read by a debug build only: the line that reads
    /// `MOAI_TEST_SUBMIT_CHECK` stands under `cfg(debug_assertions)` and a release build takes
    /// `None`, so no program named by the environment is ever started by a release binary.
    fn parts<'a>(size: &'a Result<u64>, cap: u32) -> NoteParts<'a> {
        NoteParts {
            card: "C-1",
            head: "0123456789abcdef0123456789abcdef01234567",
            base: "fedcba9876543210fedcba9876543210fedcba98",
            branch: "b",
            tier: 0,
            summary: "s",
            reused: true,
            gates: &[],
            receipt_dir: Path::new("r"),
            criteria: &[],
            outside: &[],
            mutants: &[],
            kept: &[],
            size,
            size_cap: cap,
            rehearsal: &[],
        }
    }

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    /// SPEC-20261217-release-rehearsal REQ-15: the paths of the release set, and no others.
    #[test]
    fn card_rehearsal_ready_gap_release_set_paths() {
        for path in [
            ".github/workflows/release.yml",
            ".github/workflows/release-build.yml",
            ".github/workflows/release-rehearsal.yml",
            ".github/workflows/candidate-target.yml",
            ".github/workflows/land-gate.yml",
            ".github/workflows/land-gate-linux.yml",
            "install/install.sh",
            "install/install.ps1",
            "rust-toolchain.toml",
            "HEADVER",
        ] {
            assert!(is_release_set_path(path), "{path}");
        }
        for path in [
            ".github/workflows/candidate.yml",
            ".github/workflows/cache-warm.yml",
            ".github/workflows/nested/release.yml",
            "src/card/submit.rs",
            "docs/rust-toolchain.toml",
            "tests/HEADVER",
            "installer/x.sh",
            "README.md",
        ] {
            assert!(!is_release_set_path(path), "{path}");
        }
    }

    /// REQ-15: a head with no release-set path gets no line; one that changes such a path and
    /// holds no run of this head gets one gap line that names the path and the command, and the
    /// head is not refused (the function answers lines, never an error).
    #[test]
    fn card_rehearsal_ready_gap_names_the_missing_line_in_observe_mode() {
        let dir = tempfile::tempdir().unwrap();
        let other = vec!["src/card/submit.rs".to_string()];
        assert!(rehearsal_lines(dir.path(), "C-1", 1, HEAD, &other).is_empty());
        let changed = vec![
            "src/card/submit.rs".to_string(),
            ".github/workflows/release.yml".to_string(),
        ];
        let lines = rehearsal_lines(dir.path(), "C-1", 1, HEAD, &changed);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("gap: rehearsal: none for head "),
            "{lines:?}"
        );
        assert!(
            lines[0].contains(".github/workflows/release.yml"),
            "{lines:?}"
        );
        assert!(!lines[0].contains("src/card/submit.rs"), "{lines:?}");
        assert!(
            lines[0].contains("moai card ci-check C-1 --generation 1 --rehearsal"),
            "{lines:?}"
        );
        assert!(lines[0].contains("not refused"), "{lines:?}");
        // The note carries the line before `leftovers:`.
        let size = Ok(1);
        let mut p = parts(&size, 300);
        p.rehearsal = &lines;
        let text = ready_text(&p);
        assert!(
            text.contains(&format!("{}\nleftovers: none\n", lines[0])),
            "{text}"
        );
    }

    /// REQ-15: the run of this head, read from the receipt folder, is the `rehearsal:` line; a
    /// line of another head, a cut line and a non-number run id are no evidence.
    #[test]
    fn card_rehearsal_ready_gap_takes_the_run_of_this_head_as_the_line() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir
            .path()
            .join("target")
            .join(format!("rehearsal-{}", &HEAD[..12]));
        fs::create_dir_all(&folder).unwrap();
        let changed = vec!["HEADVER".to_string()];
        let write =
            |text: &str| fs::write(folder.join("summary.txt"), format!("{text}\n")).unwrap();
        write(&format!(
            "rehearsal run=7700 head={HEAD} conclusion=success result=PASS problems=none"
        ));
        assert_eq!(
            rehearsal_lines(dir.path(), "C-1", 1, HEAD, &changed),
            vec![format!("rehearsal: 7700 head={HEAD} PASS")]
        );
        write(&format!(
            "rehearsal run=7701 head={HEAD} conclusion=failure result=FAIL problems=x"
        ));
        assert_eq!(
            rehearsal_lines(dir.path(), "C-1", 1, HEAD, &changed),
            vec![format!("rehearsal: 7701 head={HEAD} FAIL")]
        );
        for bad in [
            format!(
                "rehearsal run=7700 head={} conclusion=success result=PASS",
                "f".repeat(40)
            ),
            format!("rehearsal run=abc head={HEAD} conclusion=success result=PASS"),
            format!("rehearsal run=7700 head={HEAD} conclusion=success"),
            "check-affected base=a head=b result=PASS".to_string(),
        ] {
            write(&bad);
            let lines = rehearsal_lines(dir.path(), "C-1", 1, HEAD, &changed);
            assert!(lines[0].starts_with("gap: rehearsal:"), "{bad}: {lines:?}");
        }
    }

    /// SPEC-20261215-card-size-cap REQ-1, REQ-2: the note carries the count, or `not_run`.
    #[test]
    fn size_line() {
        let ok = Ok(42);
        let text = ready_text(&parts(&ok, 300));
        assert!(text.contains("\nsize: 42 lines (cap 300)\n"), "{text}");
        let bad = Err("git diff --numstat exit 128".to_string());
        let text = ready_text(&parts(&bad, 300));
        assert!(text.contains("\nsize: not_run (git diff"), "{text}");
        assert!(!text.contains("size-warning:"), "{text}");
    }

    /// REQ-3, REQ-5: the warning starts one line above the cap and follows the profile's cap.
    #[test]
    fn size_warning_boundary() {
        for (lines, cap, warned) in [
            (300, 300, false),
            (301, 300, true),
            (5, 5, false),
            (6, 5, true),
        ] {
            let size = Ok(lines);
            let text = ready_text(&parts(&size, cap));
            assert_eq!(
                text.contains("\nsize-warning:"),
                warned,
                "{lines}/{cap}: {text}"
            );
        }
    }

    #[test]
    fn the_check_program_seam_is_read_by_debug_builds_only() {
        let source = include_str!("../ops/card.rs");
        let reads: Vec<usize> = source
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("env(\"MOAI_TEST_SUBMIT_CHECK\")"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(reads.len(), 1, "the seam is read at one place: {reads:?}");
        let lines: Vec<&str> = source.lines().collect();
        let before = lines[..reads[0]]
            .iter()
            .rev()
            .map(|l| l.trim())
            .find(|l| !l.is_empty() && !l.starts_with("//"));
        assert_eq!(before, Some("#[cfg(debug_assertions)]"));
        let after = lines[reads[0] + 1..]
            .iter()
            .map(|l| l.trim())
            .find(|l| !l.is_empty() && !l.starts_with("//"));
        assert_eq!(after, Some("#[cfg(not(debug_assertions))]"));
        assert!(
            lines[reads[0] + 2].contains("let submit_check: Option<PathBuf> = None;"),
            "a release build takes no check program: {}",
            lines[reads[0] + 2]
        );
    }

    #[test]
    fn a_receipt_is_quoted_only_for_this_head_and_base_and_a_pass() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("summary.txt");
        let head = "0123456789abcdef0123456789abcdef01234567";
        let base = "fedcba9876543210fedcba9876543210fedcba98";
        let line = |extra: &str, result: &str| {
            format!(
                "check-affected base={} head={} targets=3 scans=listed:0{extra} test-threads=5 diff_check=0 fmt=0 clippy=0 test=0 result={result}\n",
                &base[..12],
                &head[..12]
            )
        };
        fs::write(&path, line(" selection=card", "PASS")).unwrap();
        assert!(pass_summary(&path, head, base).is_some());
        fs::write(&path, line("", "FAIL")).unwrap();
        assert!(
            pass_summary(&path, head, base).is_none(),
            "a FAIL is no receipt"
        );
        fs::write(&path, line(" selection=lane", "PASS")).unwrap();
        assert!(
            pass_summary(&path, head, base).is_none(),
            "a lane run is no receipt"
        );
        fs::write(&path, line("", "PASS")).unwrap();
        assert!(pass_summary(&path, head, "1111111111112222222222223333333333334444").is_none());
        assert!(
            pass_summary(&path, "aaaaaaaaaaaabcdef0123456789abcdef01234567", base).is_none(),
            "another head"
        );
    }

    /// SPEC-20261206-dead-session-blockers REQ-6: a renewal the ledger refuses ends the hand-in
    /// before the long check starts. The holder and generation preconditions of `submit` catch
    /// every ledger reason first, so no command line reaches this refusal and a CLI test cannot
    /// make it happen; the test pins the two calls the guarantee stands on in the code above the
    /// test module: the renewal keeps its `?`, and it comes before the check is started.
    #[test]
    fn the_renewal_refusal_ends_the_hand_in_before_the_check_starts() {
        let source = include_str!("submit.rs");
        let (code, _) = source.split_once("#[cfg(test)]").expect("the test module");
        let renew = "renew_before_check(project, home, &name, req.holder, req.generation)?;";
        let check = "run_check(&worktree, &base, &head, &receipt_dir, &logs, req)?;";
        let at_renew = code
            .find(renew)
            .expect("the renewal is called and its refusal is returned");
        let at_check = code.find(check).expect("the check is started once");
        assert!(
            at_renew < at_check,
            "the renewal comes before the check is started"
        );
        assert_eq!(
            code.matches("renew_before_check(").count(),
            2,
            "the definition and one call, so no second call whose refusal is dropped"
        );
    }
}
