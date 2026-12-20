//! `moai card verdict` (SPEC-20261123-landing-reads-verdict): a session that audited a head
//! records its verdict as one structured event of the card, which `card land` reads. The
//! reviewer is the host's session id, never a typed name, so a verdict cannot be written in
//! another session's name.

use super::command::open_for_write;
use super::input::{self, CardRef};
use super::land::check::git_text;
use crate::lane_registry::Liveness;
use crate::ledger::workflow::{
    self, NewVerdict, VerdictMeasure, VerdictReceipt, VerdictStep, VerdictWriterBlock,
    WorkflowError,
};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// What the caller typed.
pub struct VerdictRequest<'a> {
    /// The host's session id, when the session has one.
    pub session: Option<&'a str>,
    pub head: &'a str,
    pub base: &'a str,
    /// `pass` or `fail`.
    pub verdict: &'a str,
    pub tier: u8,
    pub evidence: &'a str,
    /// The head the receipt names, with `steps` (`NAME=EXIT` each).
    pub receipt_head: Option<&'a str>,
    pub steps: &'a [String],
    /// The criteria this PASS holds open (`--open N`, SPEC-20261126-land-open-criteria).
    pub open: &'a [i64],
    /// The blocking defects the review found (`--defects-blocking`, card C-935); given together
    /// with `defects_nonblocking` or not at all.
    pub defects_blocking: Option<u32>,
    /// The non-blocking defects the review found (`--defects-nonblocking`).
    pub defects_nonblocking: Option<u32>,
    /// Whether the findings were written down before the verdict (`--findings-first`).
    pub findings_first: Option<bool>,
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card verdict refused: {why}")
}

fn card_id(reference: &str) -> Result<i64> {
    match input::parse_ref(reference).map_err(refused)? {
        CardRef::Id(n) => Ok(n),
        CardRef::SourceNumber(_) => Err(refused(
            "name the card by its C-number (`card show #N` finds it)",
        )),
    }
}

/// 40 lowercase hex.
fn is_hash(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn hash_option(name: &str, value: &str) -> Result<()> {
    if is_hash(value) {
        Ok(())
    } else {
        Err(refused(format!(
            "{name} must be a full commit id (40 lowercase hex), not `{value}`"
        )))
    }
}

/// `NAME=EXIT` into a step.
fn step_of(text: &str) -> Result<VerdictStep> {
    let bad = || {
        refused(format!(
            "--receipt-step wants NAME=EXIT (a name and an exit code), not `{text}`"
        ))
    };
    let (name, exit) = text.split_once('=').ok_or_else(bad)?;
    let name = name.trim();
    if name.is_empty() || name.chars().any(char::is_whitespace) {
        return Err(bad());
    }
    let exit: i64 = exit.trim().parse().map_err(|_| bad())?;
    Ok(VerdictStep {
        name: name.to_string(),
        exit,
    })
}

/// The receipt a PASS at `tier` (1 or 2) must carry: it names the verdict's own `head`, holds at
/// least one step and every step exited 0. The same rule as `receipt_ok` of the landing check
/// (`land/check.rs`); the refusal shows the form to type.
fn receipt_gate(tier: u8, head: &str, receipt: Option<&VerdictReceipt>) -> Result<()> {
    let form = "--receipt-head <the head of the verdict> and one --receipt-step NAME=EXIT per \
                step of the check result, every exit 0 (for example `--receipt-head <40hex> \
                --receipt-step fmt=0 --receipt-step test=0`)";
    let why = match receipt {
        None => "it has no receipt".to_string(),
        Some(r) if r.head != head => format!(
            "its receipt names {}, not the head of the verdict ({head})",
            r.head
        ),
        Some(r) if r.steps.is_empty() => "its receipt holds no step".to_string(),
        Some(r) => match r.steps.iter().find(|s| s.exit != 0) {
            Some(s) => format!("its receipt step {}={} did not exit 0", s.name, s.exit),
            None => return Ok(()),
        },
    };
    Err(refused(format!(
        "a PASS at tier {tier} must cite a passing receipt of its head and {why}; give {form}"
    )))
}

/// SPEC-20261206-dead-session-blockers REQ-3 and REQ-4: when the refusal `why` is the one for an
/// assigned auditor that is another session, adds whether that session's launcher has exited
/// (`launcher exited`, `still running`, or `unknown: <reason>` when the registry cannot say) and
/// the `card assign` line that names this session. Any other refusal comes back as it is. Reads
/// only: the refusal wrote nothing, and nothing is written here. The refusal is raised inside the
/// ledger write transaction, which has no project path, so the liveness is read here.
fn with_auditor_state(
    project: &Path,
    conn: &rusqlite::Connection,
    card: i64,
    reviewer: &str,
    why: String,
) -> String {
    let Ok(Some(block)) = workflow::verdict_writer_block(conn, card, reviewer) else {
        return why;
    };
    let VerdictWriterBlock::OtherAuditor(auditor) = &block else {
        return why;
    };
    if why != block.refusal(card) {
        return why;
    }
    // An assigned identity may carry a `:<12hex>` worktree key; the registry names the session id.
    let session = auditor.split(':').next().unwrap_or(auditor.as_str());
    let (liveness, detail) = crate::lane_registry::liveness_of_session(project, session);
    let state = match liveness {
        Liveness::Alive => "still running".to_string(),
        Liveness::LauncherExited => "launcher exited".to_string(),
        Liveness::Unknown => format!(
            "unknown: {}",
            detail["reason"]
                .as_str()
                .unwrap_or("the registry gave no reason")
        ),
    };
    format!(
        "{why}; the assigned session: {state}; the leader can assign this session instead with: \
         moai card assign {} --auditor {reviewer} --by leader",
        input::card_name(card)
    )
}

/// `card verdict C-n --head H --base B --verdict pass|fail --tier N --evidence TEXT
/// [--receipt-head H --receipt-step NAME=EXIT …] [--open N …]
/// [--defects-blocking N --defects-nonblocking N] [--findings-first true|false]`.
pub fn verdict(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &VerdictRequest<'_>,
) -> Result<Value> {
    let card = card_id(reference)?;
    let Some(reviewer) = req.session else {
        return Err(refused(
            "this session has no id, and the reviewer is always the session's own id; a host \
             sets CLAUDE_CODE_SESSION_ID or CODEX_THREAD_ID",
        ));
    };
    hash_option("--head", req.head)?;
    hash_option("--base", req.base)?;
    // The word is read without regard to case or surrounding blanks (`PASS`, `Fail`): it is the
    // right word, and a lane that wrote it in capitals lost a call to the spelling alone
    // (card C-608). The refusal below still quotes what was given.
    let pass = match req.verdict.trim().to_ascii_lowercase().as_str() {
        "pass" => true,
        "fail" => false,
        _ => {
            return Err(refused(format!(
                "--verdict is `pass` or `fail`, not `{}`",
                req.verdict
            )))
        }
    };
    if req.tier > 2 {
        return Err(refused("--tier is 0, 1 or 2"));
    }
    if req.evidence.trim().is_empty() {
        return Err(refused(
            "--evidence names what was read and run, and is empty",
        ));
    }
    // The one card text screen: a verdict is kept for good and `card export` writes it out.
    let at = input::secret_positions(req.evidence);
    if !at.is_empty() {
        return Err(refused(format!(
            "the evidence has {}",
            input::secret_refusal(&at)
        )));
    }
    let receipt = match (req.receipt_head, req.steps.is_empty()) {
        (None, true) => None,
        (None, false) => {
            return Err(refused(
                "--receipt-step needs --receipt-head, the head the receipt names",
            ))
        }
        (Some(head), _) => {
            hash_option("--receipt-head", head)?;
            let steps = req
                .steps
                .iter()
                .map(|s| step_of(s))
                .collect::<Result<Vec<_>>>()?;
            Some(VerdictReceipt {
                head: head.to_string(),
                steps,
            })
        }
    };
    // Both ends are commits of this repository and the base is an ancestor of the head.
    for (name, value) in [("--head", req.head), ("--base", req.base)] {
        let spec = format!("{value}^{{commit}}");
        git_text(project, &["rev-parse", "--verify", "--quiet", &spec])
            .map_err(|_| refused(format!("{name} {value} is not a commit of this repository")))?;
    }
    git_text(
        project,
        &["merge-base", "--is-ancestor", req.base, req.head],
    )
    .map_err(|_| {
        refused(format!(
            "--base {} is not an ancestor of --head {}",
            req.base, req.head
        ))
    })?;

    // The landing refuses a tier 1 or 2 PASS without a passing receipt of its head
    // (`receipt_missing`); the same rule is held here, so the refusal comes when the verdict is
    // written and not tens of minutes later, when a whole landing batch is dropped for it.
    if pass && req.tier >= 1 {
        receipt_gate(req.tier, req.head, receipt.as_ref())?;
    }

    let mut open = req.open.to_vec();
    open.sort_unstable();
    open.dedup();

    // The two counts of the defects come together: a count without the other is half a record.
    let defects = match (req.defects_blocking, req.defects_nonblocking) {
        (Some(blocking), Some(non_blocking)) => Some((blocking, non_blocking)),
        (None, None) => None,
        _ => {
            return Err(refused(
                "--defects-blocking and --defects-nonblocking come together: give both counts \
                 (0 is a count), or neither; nothing was written",
            ))
        }
    };
    let measure = VerdictMeasure {
        defects,
        findings_first: req.findings_first,
    };

    let (id, mut ledger) = open_for_write(project, home)?;
    let recorded = workflow::record_verdict_with(
        &mut ledger,
        card,
        &NewVerdict {
            head: req.head,
            base: req.base,
            pass,
            tier: req.tier,
            evidence: req.evidence,
            receipt: receipt.as_ref(),
            reviewer,
            open: &open,
        },
        &measure,
    )
    .map_err(|e| match e {
        WorkflowError::InvalidInput(why) => refused(with_auditor_state(
            project,
            ledger.conn(),
            card,
            reviewer,
            why,
        )),
        other => other.to_string(),
    })?;
    let mut answer = json!({
        "action": "verdict", "project_id": id,
        "name": input::card_name(card), "card_id": card,
        "event": recorded.event_id, "written": recorded.written,
        "head": req.head, "base": req.base,
        "verdict": if pass { "pass" } else { "fail" }, "tier": req.tier,
        "reviewer": reviewer,
        "events": u8::from(recorded.written), "writes": recorded.written,
    });
    if !open.is_empty() {
        answer["open"] = json!(open);
    }
    if let Some((blocking, non_blocking)) = measure.defects {
        answer["defects"] = json!({"blocking": blocking, "non_blocking": non_blocking});
    }
    if let Some(first) = measure.findings_first {
        answer["findings_first"] = json!(first);
    }
    Ok(answer)
}
