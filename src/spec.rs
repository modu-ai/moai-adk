//! GEARS requirements and legacy EARS import (Issue #2001, 05-A).
//!
//! Requirements are checked on four separate axes. Syntax and structure are decided here;
//! semantic only records whether a model review happened (`unknown` until one is recorded);
//! execution is always `not_run`, because running acceptance belongs to VERIFY. The enum types
//! carry no "passed" value for those two axes, so no code path can promote them.
//!
//! The canonical serialization behind the snapshot digest is HOLD (P06 / HOLD-00D-5). The
//! interim implementation, `SortedKeys`, sits behind the `Canonical` trait so the decided
//! form can replace it without touching callers.

use crate::digest;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Result<T> = std::result::Result<T, String>;

/// GEARS reference page revision the parser follows (sublang.ai, 2026-01-14).
pub const GEARS_GRAMMAR: &str = "gears@2026-01-14";
/// EARS as published at RE'09 (Mavin et al.), the legacy grammar imported as written.
pub const EARS_GRAMMAR: &str = "ears@2009";
const MAX_INPUT: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    /// The original text, unchanged.
    pub text: String,
    /// `GEARS` for new authoring, `EARS-import` for imported legacy text.
    pub syntax: String,
    pub grammar_version: String,
    #[serde(rename = "where", default)]
    pub where_: Vec<String>,
    #[serde(rename = "while", default)]
    pub while_: Vec<String>,
    pub when: Option<String>,
    pub subject: Option<String>,
    pub behavior: Option<String>,
    /// `where`, `while`, `when` in the order they appear.
    #[serde(default)]
    pub condition_kinds: Vec<String>,
    /// Never filled with a default; absent until an author states it.
    pub observable_result: Option<String>,
    #[serde(default)]
    pub acceptance_refs: Vec<String>,
    #[serde(default)]
    pub source_refs: Vec<String>,
    #[serde(default)]
    pub unresolved: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import: Option<EarsImport>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarsImport {
    /// One of the six EARS patterns, identified only; nothing is converted.
    pub pattern: String,
    /// The label the source gave the requirement, kept verbatim.
    pub classification: Option<String>,
    pub source_range: SourceRange,
}

/// 1-based inclusive lines and a byte range that slices `text` out of the source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRange {
    pub start_line: usize,
    pub end_line: usize,
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    pub id: String,
    pub observable_result: String,
    pub verification: Verification,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verification {
    pub kind: String,
    pub selector: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    /// `<spec_id>@<revision>`.
    pub reference: String,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecDocument {
    pub spec_id: String,
    pub revision: u32,
    /// `proposed` or `approved`.
    pub status: String,
    pub syntax: String,
    pub source: Option<String>,
    pub requirements: Vec<Requirement>,
    pub acceptance: Vec<Acceptance>,
    #[serde(default)]
    pub scope: Vec<String>,
    pub policy_revision: Option<String>,
    #[serde(default)]
    pub verification_commands: Vec<String>,
    #[serde(default)]
    pub unresolved: Vec<String>,
    pub snapshot: Option<Snapshot>,
}

/// Where a GEARS sentence could not be split, and why. `reason` never quotes the input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    pub offset: usize,
    pub reason: String,
}

/// Personal absolute paths (REQ-05A-08 as redefined in #2001 r26): `/Users/`, `/home/`,
/// `~/` and `C:\`, ignoring case. Other paths and `:` appear in requirements normally.
fn has_personal_path(lower: &str) -> bool {
    ["/users/", "/home/", "~/", "c:\\"]
        .iter()
        .any(|p| lower.contains(p))
}

/// Size, control characters, secret-shaped strings and personal absolute paths (#2001 r26),
/// taken from the profile `portable()` rule with two differences for requirement text: line
/// breaks and tabs are allowed, and only personal absolute paths are refused instead of every
/// `/`. `sk-` counts only at the start of a word. `spec_doc` applies it to AC and scope text too.
pub(crate) fn check_text(s: &str) -> std::result::Result<(), &'static str> {
    if s.len() > MAX_INPUT {
        return Err("input exceeds 64 KiB");
    }
    if s.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("invalid spec text: control characters; no values were logged");
    }
    let lower = s.to_ascii_lowercase();
    if crate::secret_shaped(s) {
        return Err("invalid spec text: secret-shaped value; no values were logged");
    }
    if has_personal_path(&lower) {
        return Err("invalid spec text: personal absolute path; no values were logged");
    }
    Ok(())
}

/// Byte offsets of `word` as a whole word, ignoring ASCII case.
fn word_positions(text: &str, word: &str) -> Vec<usize> {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let outside = |i: usize| bytes.get(i).is_none_or(|b| !b.is_ascii_alphanumeric());
    lower
        .match_indices(word)
        .map(|(i, _)| i)
        .filter(|&i| (i == 0 || outside(i - 1)) && outside(i + word.len()))
        .collect()
}

fn keyword(segment: &str) -> Option<(&'static str, &str)> {
    ["where", "while", "when"].into_iter().find_map(|k| {
        let head = segment.get(..k.len())?;
        let rest = &segment[k.len()..];
        (head.eq_ignore_ascii_case(k) && rest.starts_with(' ')).then(|| (k, rest.trim()))
    })
}

/// Splits `[Where …] [While …] [When …] <subject> shall <behavior>` into a typed record.
pub fn parse_gears(id: &str, text: &str) -> std::result::Result<Requirement, SyntaxError> {
    let fail = |offset: usize, reason: &str| SyntaxError {
        offset,
        reason: reason.into(),
    };
    check_text(text).map_err(|r| fail(0, r))?;
    let shall = word_positions(text, "shall");
    let at = match shall.as_slice() {
        [] => {
            return Err(fail(
                text.len(),
                "no `shall` separates subject and behavior",
            ))
        }
        [one] => *one,
        [_, second, ..] => {
            return Err(fail(
                *second,
                "more than one `shall`; split the requirement",
            ))
        }
    };
    let behavior = text[at + 5..].trim().trim_end_matches('.').trim();
    if behavior.is_empty() {
        return Err(fail(at + 5, "empty behavior after `shall`"));
    }
    // Prefix segments are comma-separated; a segment without a keyword continues the clause
    // before it, and the last segment is the subject.
    let prefix = &text[..at];
    let mut segments: Vec<(usize, &str)> = Vec::new();
    let mut start = 0;
    for (i, _) in prefix.match_indices(',') {
        segments.push((start, &prefix[start..i]));
        start = i + 1;
    }
    segments.push((start, &prefix[start..]));
    let (subject_at, subject) = segments.pop().expect("at least one segment");
    let subject = subject.trim();
    if subject.is_empty() || keyword(subject).is_some() {
        return Err(fail(subject_at, "empty subject before `shall`"));
    }
    let (mut where_, mut while_, mut when) = (Vec::new(), Vec::new(), None::<String>);
    let mut kinds: Vec<String> = Vec::new();
    let order = |k: &str| ["where", "while", "when"].iter().position(|x| *x == k);
    // A prefix whose every comma segment is keyword-less is read as one plain subject: no
    // clause loop runs (C-718's reported comma-list false positive), the subject field keeps
    // only the final segment, and the full prefix text survives verbatim in the requirement's
    // text. With a keyword somewhere in the prefix, the keyword-less segments keep today's
    // rules — they continue the clause before them, and one before any clause is refused as
    // before.
    let any_clause = segments
        .iter()
        .any(|(_, seg)| keyword(seg.trim()).is_some());
    if any_clause {
        for (offset, raw) in segments {
            let lead = raw.len() - raw.trim_start().len();
            let seg = raw.trim();
            match keyword(seg) {
                Some((k, body)) => {
                    if kinds.last().is_some_and(|last| order(last) > order(k))
                        || (k == "when" && when.is_some())
                    {
                        return Err(fail(
                            offset + lead,
                            "condition clause out of order (Where, While, When)",
                        ));
                    }
                    match k {
                        "where" => where_.push(body.to_string()),
                        "while" => while_.push(body.to_string()),
                        _ => when = Some(body.to_string()),
                    }
                    if kinds.last().map(String::as_str) != Some(k) {
                        kinds.push(k.to_string());
                    }
                }
                None => {
                    let last = match kinds.last().map(String::as_str) {
                        Some("where") => where_.last_mut(),
                        Some("while") => while_.last_mut(),
                        Some(_) => when.as_mut(),
                        None => {
                            return Err(fail(
                                offset + lead,
                                "text before the subject is not a Where, While or When clause",
                            ))
                        }
                    };
                    let last = last.expect("clause exists");
                    last.push_str(", ");
                    last.push_str(seg);
                }
            }
        }
    }
    Ok(Requirement {
        id: id.into(),
        text: text.into(),
        syntax: "GEARS".into(),
        grammar_version: GEARS_GRAMMAR.into(),
        where_,
        while_,
        when,
        subject: Some(subject.into()),
        behavior: Some(behavior.into()),
        condition_kinds: kinds,
        observable_result: None,
        acceptance_refs: Vec::new(),
        source_refs: Vec::new(),
        unresolved: Vec::new(),
        import: None,
    })
}

/// `- **REQ-X-001 (label)** — text` or `**REQ-X-001** — text`; returns (id, label).
fn requirement_head(line: &str) -> Option<(String, Option<String>)> {
    let rest = line.trim_start();
    let rest = rest
        .strip_prefix("- ")
        .or_else(|| rest.strip_prefix("* "))
        .unwrap_or(rest);
    let rest = rest.strip_prefix("**REQ-")?;
    let close = rest.find("**")?;
    let head = &rest[..close];
    let tail = rest[close + 2..].trim_start();
    if !(tail.starts_with('—') || tail.starts_with(':') || tail.starts_with('-')) {
        return None;
    }
    let (id, label) = match head.find(" (") {
        Some(p) if head.ends_with(')') => {
            (&head[..p], Some(head[p + 2..head.len() - 1].to_string()))
        }
        _ => (head, None),
    };
    let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then(|| (format!("REQ-{id}"), label))
}

/// EARS unwanted-behaviour wording: `If … then`.
fn has_if_then(text: &str) -> bool {
    let plain = text.replace("**", "");
    !word_positions(&plain, "if").is_empty() && !word_positions(&plain, "then").is_empty()
}

fn ears_pattern(text: &str) -> &'static str {
    let plain = text.replace("**", "");
    let has = |w: &str| !word_positions(&plain, w).is_empty();
    let unwanted = has_if_then(text);
    let count =
        ["when", "while", "where"].iter().filter(|w| has(w)).count() + usize::from(unwanted);
    match (count, unwanted) {
        (0, _) => "ubiquitous",
        (1, true) => "unwanted-behaviour",
        (1, false) if has("when") => "event-driven",
        (1, false) if has("while") => "state-driven",
        (1, false) => "optional-feature",
        _ => "complex",
    }
}

/// Imports legacy EARS requirements from a markdown document without changing their meaning.
/// A requirement starts at a bold `REQ-` id line and runs to the next blank line or id line.
pub fn import_ears(document: &str) -> Result<Vec<Requirement>> {
    check_text(document)?;
    let mut lines: Vec<(usize, usize, &str)> = Vec::new(); // (line number, byte start, text)
    let mut at = 0;
    for (n, line) in document.split_inclusive('\n').enumerate() {
        lines.push((n + 1, at, line.trim_end_matches(['\n', '\r'])));
        at += line.len();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some((id, label)) = requirement_head(lines[i].2) else {
            i += 1;
            continue;
        };
        let first = i;
        i += 1;
        while i < lines.len()
            && !lines[i].2.trim().is_empty()
            && requirement_head(lines[i].2).is_none()
        {
            i += 1;
        }
        let (start_line, start_byte, _) = lines[first];
        let (end_line, last_start, last) = lines[i - 1];
        let end_byte = last_start + last.len();
        let text = &document[start_byte..end_byte];
        let pattern = ears_pattern(text);
        // `If … then` is never rewritten to When: whether it is an event or a state is a
        // review question (design 04 §8), recorded instead of answered.
        let unresolved = if has_if_then(text) {
            vec!["EARS If…then: decide whether the condition is an event or a state before writing it in GEARS".to_string()]
        } else {
            Vec::new()
        };
        out.push(Requirement {
            id,
            text: text.to_string(),
            syntax: "EARS-import".into(),
            grammar_version: EARS_GRAMMAR.into(),
            where_: Vec::new(),
            while_: Vec::new(),
            when: None,
            subject: None,
            behavior: None,
            condition_kinds: Vec::new(),
            observable_result: None,
            acceptance_refs: Vec::new(),
            source_refs: Vec::new(),
            unresolved,
            import: Some(EarsImport {
                pattern: pattern.into(),
                classification: label,
                source_range: SourceRange {
                    start_line,
                    end_line,
                    start_byte,
                    end_byte,
                },
            }),
        });
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed,
}

/// Recorded, never judged here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Semantic {
    Unknown,
    Reviewed,
}

/// Acceptance runs in VERIFY; this module only ever reports that it has not run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Execution {
    NotRun,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DanglingRef {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StructureReport {
    pub duplicate_ids: Vec<String>,
    pub dangling_refs: Vec<DanglingRef>,
    pub orphan_acceptance: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SyntaxFinding {
    pub requirement: String,
    pub offset: usize,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Validation {
    pub syntax: Outcome,
    pub structure: Outcome,
    pub semantic: Semantic,
    pub semantic_source: &'static str,
    pub execution: Execution,
    pub syntax_findings: Vec<SyntaxFinding>,
    pub structure_report: StructureReport,
    pub semantic_findings: Vec<String>,
}

/// Syntax re-parses every GEARS requirement (imported EARS text is kept as written and is
/// not parsed). Structure checks unique ids, that `acceptance_refs` name acceptance criteria,
/// that `source_refs` name a requirement or criterion of this document, and that every
/// criterion is referenced by some requirement.
pub fn validate(doc: &SpecDocument) -> Validation {
    let syntax_findings: Vec<SyntaxFinding> = doc
        .requirements
        .iter()
        .filter(|r| r.syntax == "GEARS")
        .filter_map(|r| {
            parse_gears(&r.id, &r.text).err().map(|e| SyntaxFinding {
                requirement: r.id.clone(),
                offset: e.offset,
                reason: e.reason,
            })
        })
        .collect();
    let req_ids: Vec<&str> = doc.requirements.iter().map(|r| r.id.as_str()).collect();
    let ac_ids: Vec<&str> = doc.acceptance.iter().map(|a| a.id.as_str()).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut duplicate_ids: Vec<String> = req_ids
        .iter()
        .chain(&ac_ids)
        .filter(|id| !seen.insert(**id))
        .map(|id| id.to_string())
        .collect();
    duplicate_ids.dedup();
    let mut dangling_refs = Vec::new();
    for r in &doc.requirements {
        for to in &r.acceptance_refs {
            if !ac_ids.contains(&to.as_str()) {
                dangling_refs.push(DanglingRef {
                    from: r.id.clone(),
                    to: to.clone(),
                });
            }
        }
        for to in &r.source_refs {
            if !req_ids.contains(&to.as_str()) && !ac_ids.contains(&to.as_str()) {
                dangling_refs.push(DanglingRef {
                    from: r.id.clone(),
                    to: to.clone(),
                });
            }
        }
    }
    let orphan_acceptance: Vec<String> = ac_ids
        .iter()
        .filter(|ac| {
            !doc.requirements
                .iter()
                .any(|r| r.acceptance_refs.iter().any(|x| x == *ac))
        })
        .map(|ac| ac.to_string())
        .collect();
    let outcome = |ok: bool| if ok { Outcome::Passed } else { Outcome::Failed };
    Validation {
        syntax: outcome(syntax_findings.is_empty()),
        structure: outcome(
            duplicate_ids.is_empty() && dangling_refs.is_empty() && orphan_acceptance.is_empty(),
        ),
        semantic: Semantic::Unknown,
        semantic_source: "model-finding",
        execution: Execution::NotRun,
        syntax_findings,
        structure_report: StructureReport {
            duplicate_ids,
            dangling_refs,
            orphan_acceptance,
        },
        semantic_findings: Vec::new(),
    }
}

/// Records that a model reviewed the requirements. It changes the semantic axis only.
pub fn record_semantic_review(v: &mut Validation, findings: Vec<String>) {
    v.semantic = Semantic::Reviewed;
    v.semantic_findings.extend(findings);
}

/// Deterministic bytes for the snapshot digest (HOLD: P06 / HOLD-00D-5).
pub trait Canonical {
    fn bytes(&self, value: &Value) -> Vec<u8>;
}

// @MX:DEBT: [AUTO] interim canonical form: compact serde_json with sorted object keys
// @MX:CEILING: strings, booleans, null and integers; no float normalization (RFC 8785 differs there)
// @MX:UPGRADE: replace when P06 / HOLD-00D-5 decides the canonical serialization
pub struct SortedKeys;
impl Canonical for SortedKeys {
    fn bytes(&self, value: &Value) -> Vec<u8> {
        serde_json::to_vec(&sorted(value)).expect("JSON value serializes")
    }
}

/// A copy with every object's keys in byte order. serde_json is built with `preserve_order`
/// (Issue #1992), so the sort is done here instead of relying on the map type.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&map[k])))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// The approved content: requirements, acceptance, scope, policy revision and verification
/// commands. Identity, status and the snapshot itself are outside it.
pub fn content_digest(doc: &SpecDocument, canonical: &dyn Canonical) -> String {
    let content = serde_json::json!({
        "requirements": doc.requirements,
        "acceptance": doc.acceptance,
        "scope": doc.scope,
        "policy_revision": doc.policy_revision,
        "verification_commands": doc.verification_commands,
    });
    digest(&canonical.bytes(&content))
}

/// Returns the approved copy with its snapshot; the input is not modified.
pub fn approve(doc: &SpecDocument, canonical: &dyn Canonical) -> SpecDocument {
    let mut out = doc.clone();
    out.status = "approved".into();
    out.snapshot = Some(Snapshot {
        reference: format!("{}@{}", doc.spec_id, doc.revision),
        digest: content_digest(doc, canonical),
    });
    out
}

/// A body change after approval opens the next proposed revision; the approved revision and
/// its snapshot stay as they were.
pub fn amend(
    approved: &SpecDocument,
    requirements: Vec<Requirement>,
    acceptance: Vec<Acceptance>,
) -> SpecDocument {
    let mut out = approved.clone();
    out.revision = approved.revision + 1;
    out.status = "proposed".into();
    out.requirements = requirements;
    out.acceptance = acceptance;
    out.snapshot = None;
    out
}

// ---- `spec approve` (SPEC-20261210-spec-approve) ---------------------------------------------
//
// This file is otherwise the pure GEARS parser. The command lives here, and not in a sibling
// `spec_approve.rs`, because the SPEC's approved scope names `src/spec.rs` and no new module
// line in `src/lib.rs` (a shared file of the profile, written only through a line lease).
// Everything below is the CLI-facing seam: the parsing and digest code above is reused,
// never changed.

pub mod approve {
    //! `spec approve` (SPEC-20261210-spec-approve): one invocation records the user's approval —
    //! the approver gate (REQ-3), the digest recomputed from the SPEC as of `--head` (REQ-1), and
    //! then the decisions-log row and the `USER-DECISION` note (REQ-2) with the approval block in
    //! its answer; `--apply` inserts that block into the working-tree SPEC from the recorded
    //! note, refusing when the tree's digest no longer matches.
    //!
    //! The approver (SPEC-20261214-leaderless-spec-approval) is the registered leader; in a project
    //! that has never had a leader it is the session that holds the card, and the three records
    //! say so. A project has had one when the clone's registry holds a leader entry or a lock
    //! file of a leader's name, when a leader registration left its mark under HOME, or when the
    //! card ledger holds an event or a note signed with a leader's name. No leader running now is
    //! not enough, and what cannot be read refuses. This is a cooperative guard, not a security
    //! boundary.

    use crate::apply::{publish_exclusive, publish_replace};
    use crate::card::input::{parse_ref, CardRef};
    use crate::card::spec_link;
    use crate::contract;
    use crate::decision_log::{self, AppendRequest};
    use crate::hygiene::utc_date;
    use crate::identity;
    use crate::lane_registry;
    use crate::ledger::{self, command, reservation, workflow};
    use crate::program::resolve;
    use crate::project_id;
    use crate::spec_doc::{self as sd};
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};
    use std::fs;
    use std::io::{ErrorKind, Write};
    use std::path::{Component, Path, PathBuf};
    use std::process::Command as Process;
    use std::time::{SystemTime, UNIX_EPOCH};

    type Result<T> = std::result::Result<T, String>;

    /// The tail of the USER-DECISION note's first line: the words after it are the recorded
    /// digest. `--apply` finds the note by this mark and the SPEC id inside the line.
    const APPROVAL_NOTE_MARK: &str = " approved — approval_digest ";

    /// What the note, the log row and the answer of a card holder's record state.
    const HOLDER_MARK: &str = "no registered leader; recorded by the card holder";

    /// Who records one approval.
    enum Approver {
        /// The registered leader entry's name.
        Leader(String),
        /// The session that holds the card, in a project that has never had a leader.
        Holder(String),
    }

    /// One `spec approve` invocation. `head`, `digest`, `basis` and `card` are required without
    /// `apply` (clap refuses their absence before anything runs); `session` is this host
    /// session's id, `None` when the environment names none.
    pub struct Request<'a> {
        pub project: &'a Path,
        pub id: &'a str,
        pub card: Option<&'a str>,
        pub head: Option<&'a str>,
        pub digest: Option<&'a str>,
        pub basis: Option<&'a str>,
        /// The user-decisions log, relative to the project root.
        pub log: &'a Path,
        pub home: Option<&'a Path>,
        pub apply: bool,
        pub session: Option<&'a str>,
    }

    /// Runs one `spec approve` invocation; the error string is the envelope's refusal message.
    pub fn run(req: &Request<'_>) -> Result<Value> {
        if sd::id_form(req.id).is_none() {
            return Err(
                "spec approve refused: the id is not SPEC-<yyyymmdd>-<slug> (or a Go-generation \
                 SPEC-…-NNN id)"
                    .into(),
            );
        }
        if req.apply {
            apply_block(req)
        } else {
            record_approval(req)
        }
    }

    // ---- the record form ---------------------------------------------------------------------

    /// REQ-1/REQ-2/REQ-3 of SPEC-20261210-spec-approve: gate, digest recompute and compare, then
    /// the log row and the note; a failure of one write aborts the rest with their states named.
    fn record_approval(req: &Request<'_>) -> Result<Value> {
        let refused = |m: String| format!("spec approve refused: {m}");
        // REQ-3: the gate runs before anything is recomputed, so a refused session learns
        // nothing about the digest state — the answer is the same for a right and a wrong one.
        let approver = approver_gate(req).map_err(refused)?;
        let (author, mark) = match &approver {
            Approver::Leader(name) => (name.as_str(), None),
            Approver::Holder(session) => (session.as_str(), Some(HOLDER_MARK)),
        };
        let basis = basis_text(req).map_err(refused)?;
        let head = req.head.unwrap_or_default();
        let digest = req.digest.unwrap_or_default();
        if head.len() != 40 || !head.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(refused(
                "--head must be the 40-hex commit the digest was read at".to_string(),
            ));
        }
        if digest_form(digest).is_none() {
            return Err(refused(
                "--digest must be the `spec show` approval_digest, `sha256:` plus 64 hex digits"
                    .into(),
            ));
        }
        let card = card_number(req.card).map_err(refused)?;
        let (root, _) = sd::specs_dir(req.project)?;
        let text = git_show(
            &root,
            &format!("{head}:{}/{}/{}", sd::SPECS_DIR, req.id, sd::SPEC_FILE),
        )
        .map_err(refused)?;
        let doc = sd::parse(
            &text,
            &sd::Options {
                folder: Some(req.id.to_string()),
                closure: false,
            },
        );
        let Some(recomputed) = doc.approval_digest.clone() else {
            return Err(refused(
                "the SPEC at the head has no computable approval_digest; every requirement must \
                 be a GEARS sentence"
                    .to_string(),
            ));
        };
        // REQ-1: proceed only on equality; a mismatch prints both values and writes nothing.
        if recomputed != digest {
            return Err(refused(format!(
                "the digest does not match: the file as of {head} computes {recomputed}, the \
                 given was {digest}; nothing was written"
            )));
        }
        let rev = doc.revision.unwrap_or(0);
        // One clock read for the log row's stamp and the block's date; the block's `at` is the
        // note's own stamp, so `--apply` rebuilds the block byte for byte.
        let now = now_secs()?;
        // REQ-2, the writes in order. The log row first: its refusal (a dirty tree, a moved
        // HEAD, an unreadable file) leaves nothing written; the note is second, the block is
        // only in the answer.
        let row = vec![
            kst_stamp(now),
            format!("SPEC 승인 {} rev {rev}", req.id),
            basis.clone(),
            format!("C-{card}"),
            mark.map_or_else(
                || format!("digest {digest}"),
                |mark| format!("digest {digest}; {mark}"),
            ),
        ];
        let permission = format!("spec-approve:{}:{digest}", req.id);
        let log = append_log_row(req.project, req.log, head, &row, &permission).map_err(|e| {
            format!(
                "spec approve failed: the decisions log refused, so the note was not attempted \
                 and nothing was written: {e}"
            )
        })?;
        let note =
            write_approval_note(req, card, author, mark, rev, digest, &basis).map_err(|e| {
                format!(
                "spec approve failed: the card note could not be written; the decisions log row \
                 was written ({} row(s)); record the note by hand or give the row back: {e}",
                log["rows_added"].as_i64().unwrap_or(0)
            )
            })?;
        let block = approval_block(&utc_date(note.created_at as u64), &basis, digest);
        let mut answer = json!({
            "action": "approve",
            "id": req.id,
            "card": format!("C-{card}"),
            "head": head,
            "revision": rev,
            "approval_digest": digest,
            "approval_block": block,
            "apply_command": format!("moai spec approve --apply {} --card C-{card}", req.id),
            "note": {"note_id": note.note_id, "ref": note.reference},
            "log": log,
            "writes": true,
        });
        if let Some(mark) = mark {
            answer["recorded_by"] = json!(mark);
        }
        Ok(answer)
    }

    /// REQ-3: the calling session must be the one the registered leader entry names, and the
    /// entry must hold a live lease; in a project that has never had a leader ([`leader_trace`],
    /// [`leader_record`]), the one that holds the card ([`holder_gate`]). The message names the
    /// entry and never a digest value.
    fn approver_gate(req: &Request<'_>) -> Result<Approver> {
        let unread = |e: String| format!("the session registry cannot be read: {e}");
        let entries = lane_registry::session_entries(req.project).map_err(unread)?;
        let now = now_secs()?;
        let mut live: Vec<String> = Vec::new();
        for entry in &entries {
            if entry.mode.as_deref() != Some("leader") || entry.lease_until <= now {
                continue;
            }
            // The entry's current session only, the scope `card land-batch` keeps: an earlier
            // session of the same lane name is a peer like any other.
            let names_caller = req.session.is_some() && entry.session.as_deref() == req.session;
            if names_caller {
                return Ok(Approver::Leader(entry.name.clone()));
            }
            live.push(entry.name.clone());
        }
        if !live.is_empty() {
            return Err(format!(
                "the approval is recorded only in the registered leader session ({}); a peer \
                 session's message is never the user's approval",
                live.join(", ")
            ));
        }
        if leader_trace(req.project).map_err(unread)?
            || leader_record(req).map_err(|e| format!("the leader record cannot be read: {e}"))?
        {
            return Err(
                "no registered leader entry holds a live lease; the user's approval is recorded \
                 only through the leader"
                    .into(),
            );
        }
        holder_gate(req).map(Approver::Holder).map_err(|why| {
            format!(
                "no leader is registered for this project, so the approval is recorded only by \
                 the session that holds the card: take it with `card take` and link the SPEC \
                 with `card spec` ({why})"
            )
        })
    }

    /// The names a leader registers, locks and signs records under.
    fn leader_name(name: &str) -> bool {
        name == "leader" || name.starts_with("leader-") || name.ends_with("-leader")
    }

    /// Whether the registry holds any sign of a leader: an entry of mode `leader` or of a
    /// leader's name, its lease running or ended, or a launcher lock file of such a name, held
    /// or not (it stays after a release). An item that cannot be read is an error, never "no
    /// leader".
    fn leader_trace(project: &Path) -> Result<bool> {
        let Some(scan) = lane_registry::scan_registry(project)? else {
            return Ok(false);
        };
        if let Some(name) = scan.unreadable.first() {
            return Err(format!("the item of `{name}` is unreadable"));
        }
        if scan
            .entries
            .iter()
            .any(|e| e.mode.as_deref() == Some("leader") || leader_name(&e.name))
        {
            return Ok(true);
        }
        let dir = lane_registry::registry_dir_unlinked(project)?;
        let unlisted = |e: std::io::Error| format!("{} cannot be listed: {e}", dir.display());
        for item in fs::read_dir(&dir).map_err(unlisted)? {
            let path = item.map_err(unlisted)?.path();
            if path.extension().is_some_and(|x| x == "live")
                && path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(leader_name)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether HOME says the project has had a leader: the mark a leader registration leaves
    /// beside the ledger, which every clone of one profile id shares, or a ledger event or note
    /// signed with a leader's name (history from before the mark). A project with no profile id
    /// has neither, and one with no ledger has no record.
    fn leader_record(req: &Request<'_>) -> Result<bool> {
        let real = fs::canonicalize(req.project).map_err(|_| "the project is unreadable")?;
        let Some(id) = project_id::read(&real)? else {
            return Ok(false);
        };
        let home = command::resolve_home(req.home.map(PathBuf::from))?;
        let mark = ledger::location::project_dir(&home, &id)
            .map_err(|e| e.to_string())?
            .join(lane_registry::LEADER_MARK_FILE);
        match fs::symlink_metadata(&mark) {
            Ok(_) => return Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{} cannot be read: {e}", mark.display())),
        }
        let read = match ledger::open_read_only(&home, &id) {
            Ok(read) => read,
            Err(ledger::LedgerError::Absent) => return Ok(false),
            Err(e) => return Err(e.to_string()),
        };
        let unread = |e: rusqlite::Error| e.to_string();
        for signed in [
            "SELECT DISTINCT actor FROM event",
            "SELECT DISTINCT author FROM card_note",
        ] {
            let mut query = read.conn().prepare(signed).map_err(unread)?;
            let names = query
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(unread)?;
            for name in names {
                if leader_name(&name.map_err(unread)?) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The calling session holds the live reservation of `--card`, the card names this SPEC, and
    /// `--project` is the clone of the reservation's worktree: another clone shares the ledger
    /// but not the registry, so a leader would not be seen from it. Reads only.
    fn holder_gate(req: &Request<'_>) -> Result<String> {
        let Some(session) = req.session else {
            return Err("this session has no id".into());
        };
        let card = card_number(req.card)?;
        let home = command::resolve_home(req.home.map(PathBuf::from))
            .map_err(|e| format!("the ledger home cannot be resolved: {e}"))?;
        let project_id = command::project_id_of(req.project)
            .map_err(|e| format!("the project's ledger cannot be found: {e}"))?;
        let read = ledger::open_read_only(&home, &project_id)
            .map_err(|e| format!("the ledger cannot be opened: {e}"))?;
        let held = reservation::current(read.conn(), card)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("C-{card} has no current reservation"))?;
        reservation::fence_check(&read, card, session, held.generation)
            .map_err(|e| e.to_string())?;
        let linked = spec_link::cards_of(read.conn(), req.id)
            .map_err(|e| format!("the linked cards cannot be read: {e}"))?;
        if !linked.iter().any(|c| c["card_id"].as_i64() == Some(card)) {
            return Err(format!("C-{card} is not linked to {}", req.id));
        }
        // A relative path would be read from the running folder, so it names no clone.
        let Some(worktree) = held
            .worktree
            .as_deref()
            .map(Path::new)
            .filter(|w| w.is_absolute())
        else {
            return Err("the reservation records no absolute worktree".into());
        };
        if lane_registry::registry_dir(worktree)? != lane_registry::registry_dir(req.project)? {
            return Err("--project is not the clone of the reservation's worktree".into());
        }
        Ok(session.to_string())
    }

    /// The decision basis: present, one line, and safe in every place it lands — the note body,
    /// the log row's cell (no bare `|`) and the block's quoted value (no `"`).
    fn basis_text(req: &Request<'_>) -> Result<String> {
        let Some(basis) = req.basis.map(str::trim).filter(|b| !b.is_empty()) else {
            return Err("--decision is required: quote the user's decision from the chat".into());
        };
        if basis.chars().any(char::is_control) || basis.contains('"') || basis.contains('|') {
            return Err(
                "--decision must be one line without quotes, pipes or control characters".into(),
            );
        }
        Ok(basis.to_string())
    }

    /// The C-number of `--card`, as `card` commands parse it.
    fn card_number(card: Option<&str>) -> Result<i64> {
        let Some(text) = card else {
            return Err("--card names the card the approval is recorded on (C-number)".into());
        };
        match parse_ref(text.trim()) {
            Ok(CardRef::Id(n)) => Ok(n),
            Ok(_) => Err("name the card by its C-number (`card show #N` finds it)".into()),
            Err(e) => Err(format!("--card is not a card reference: {e}")),
        }
    }

    /// The `USER-DECISION` note: the first line the flow's readers match, the basis under it, and
    /// under that the holder's `mark` when a card holder records.
    fn write_approval_note(
        req: &Request<'_>,
        card: i64,
        author: &str,
        mark: Option<&str>,
        rev: u32,
        digest: &str,
        basis: &str,
    ) -> std::result::Result<workflow::Note, String> {
        let home = command::resolve_home(req.home.map(PathBuf::from))
            .map_err(|e| format!("the ledger home cannot be resolved: {e}"))?;
        let project_id = command::project_id_of(req.project)
            .map_err(|e| format!("the project's ledger cannot be found: {e}"))?;
        let mut w = ledger::open_write(&home, &project_id).map_err(|e| e.to_string())?;
        let mut body = format!(
            "USER-DECISION C-{card} {} rev {rev}{APPROVAL_NOTE_MARK}{digest}\n- 근거: {basis}",
            req.id
        );
        if let Some(mark) = mark {
            body.push_str(&format!("\n- {mark}"));
        }
        workflow::add_note(&mut w, card, "decision", author, req.session, &body, None)
            .map_err(|e| e.to_string())
    }

    // ---- the decisions log row ----------------------------------------------------------------

    /// Writes the approval's row to the decisions log. A log tracked at HEAD takes the checked
    /// `decision append` path (HEAD equals the base [`append_base`] names, clean file, atomic
    /// replace). A log no commit carries — this repository keeps `docs/` out of git — takes a
    /// plain append to the working-copy file instead, or is created when there is none; that
    /// path writes no git state, and its answer says so with `mode: applied-untracked` or
    /// `created-untracked`.
    fn append_log_row(
        project: &Path,
        log: &Path,
        head: &str,
        row: &[String],
        permission: &str,
    ) -> Result<Value> {
        if log_tracked_at_head(project, log)? {
            return decision_log::append(
                project,
                log,
                &AppendRequest {
                    protocol_version: contract::PROTOCOL_VERSION,
                    base: append_base(project, log, head)?,
                    rows: vec![row.to_vec()],
                },
                true,
                Some(permission),
            );
        }
        append_untracked_row(project, log, head, row)
    }

    /// The `base` of the checked append: the current `HEAD` when everything after `head` is a
    /// plain commit that changes the log alone, else `head`, so the append keeps refusing a
    /// moved `HEAD`. Each commit is judged, not the two ends of the range, and a log inside the
    /// project state folder never moves the base.
    fn append_base(project: &Path, log: &Path, head: &str) -> Result<String> {
        let as_given = Ok(head.to_string());
        if log.starts_with(crate::state_root::dir(project)) {
            return as_given;
        }
        let (ok, tip) = git_read(project, &["rev-parse", "--verify", "HEAD^{commit}"])?;
        let tip = String::from_utf8_lossy(&tip).trim().to_string();
        let (ancestor, _) = git_read(project, &["merge-base", "--is-ancestor", head, &tip])?;
        if !ok || !ancestor {
            return as_given;
        }
        let range = format!("{head}..{tip}");
        let (listed, commits) = git_read(project, &["rev-list", "--parents", &range])?;
        if !listed {
            return as_given;
        }
        for line in String::from_utf8_lossy(&commits).lines() {
            // `<commit> <parent>`: a merge lists more, and its own changes are not listed below.
            let ids: Vec<&str> = line.split(' ').collect();
            if ids.len() != 2 {
                return as_given;
            }
            let (read, changed) = git_read(
                project,
                &[
                    "diff-tree",
                    "-r",
                    "-z",
                    "--no-renames",
                    "--no-commit-id",
                    "--name-only",
                    ids[0],
                ],
            )?;
            let only_log = changed
                .split(|b| *b == 0)
                .filter(|path| !path.is_empty())
                .all(|path| log.to_str().is_some_and(|l| l.as_bytes() == path));
            if !read || !only_log {
                return as_given;
            }
        }
        Ok(tip)
    }

    /// One read-only git call in the project: whether it succeeded, and its standard output.
    fn git_read(project: &Path, args: &[&str]) -> Result<(bool, Vec<u8>)> {
        let mut cmd = Process::new(resolve("git"));
        identity::scrub_git_env(&mut cmd);
        let out = cmd
            .arg("--no-optional-locks")
            .arg("-C")
            .arg(project)
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .map_err(|_| "git could not run".to_string())?;
        Ok((out.status.success(), out.stdout))
    }

    /// Whether `HEAD` carries the log path as a blob.
    fn log_tracked_at_head(project: &Path, log: &Path) -> Result<bool> {
        let log_str = log
            .to_str()
            .ok_or_else(|| "--log must be UTF-8".to_string())?;
        let mut cmd = Process::new(resolve("git"));
        identity::scrub_git_env(&mut cmd);
        let out = cmd
            .arg("--no-optional-locks")
            .arg("-C")
            .arg(project)
            .arg("cat-file")
            .arg("-e")
            .arg(format!("HEAD:{log_str}"))
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .map_err(|_| "git could not run".to_string())?;
        Ok(out.status.success())
    }

    /// Byte offset just after the last row of the log's one table, the place a new row goes.
    /// Existing rows are never parsed into cells; only the shape is read.
    fn table_end(text: &str) -> Result<usize> {
        let is_row = |l: &str| l.trim_start().starts_with('|');
        let is_separator = |l: &str| {
            let t = l.trim();
            t.starts_with('|')
                && t.ends_with('|')
                && t.len() > 2
                && t[1..t.len() - 1].split('|').all(|c| {
                    let c = c.trim().trim_start_matches(':').trim_end_matches(':');
                    c.len() >= 3 && c.chars().all(|ch| ch == '-')
                })
        };
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let seps: Vec<usize> = (1..lines.len())
            .filter(|&i| is_separator(lines[i]) && is_row(lines[i - 1]))
            .collect();
        if seps.len() != 1 {
            return Err(format!(
                "the log must hold exactly one table (found {})",
                seps.len()
            ));
        }
        let mut last = seps[0];
        for (i, line) in lines.iter().enumerate().skip(seps[0] + 1) {
            if !is_row(line) {
                break;
            }
            last = i;
        }
        if !lines[last].ends_with('\n') {
            return Err("the table's last line has no line terminator".into());
        }
        Ok(lines[..=last].iter().map(|l| l.len()).sum())
    }

    /// The head of a log this command creates; the row follows it.
    const NEW_LOG_TABLE: &str =
        "| Time (KST) | Subject | Decision | Card | Note |\n| --- | --- | --- | --- | --- |\n";

    /// The plain working-copy append: one row after the table's last row, written through a
    /// temporary file beside the log and renamed over it, then read back byte for byte. A log
    /// that does not exist is created with [`NEW_LOG_TABLE`] and the row.
    fn append_untracked_row(
        project: &Path,
        log: &Path,
        head: &str,
        row: &[String],
    ) -> Result<Value> {
        if log.as_os_str().is_empty()
            || !log.components().all(|c| matches!(c, Component::Normal(_)))
        {
            return Err("--log must be a relative path inside the repository".into());
        }
        // Git's and the host's folders never take a new or untracked log, in any letter case.
        if log.components().any(|c| {
            let c = c.as_os_str();
            c.eq_ignore_ascii_case(".git") || c.eq_ignore_ascii_case(".claude")
        }) {
            return Err("--log must not lie under .git or .claude".into());
        }
        let root =
            fs::canonicalize(project).map_err(|_| "the project is unreadable".to_string())?;
        let mut walk = root.clone();
        for c in log.components() {
            walk.push(c);
            if fs::symlink_metadata(&walk).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err("--log passes through a symlink".into());
            }
        }
        if row
            .iter()
            .any(|c| c.chars().any(char::is_control) || c.contains('|'))
        {
            return Err("a row cell holds a pipe or a control character".into());
        }
        let target = root.join(log);
        // Only a file that is not there is created; any other read error refuses.
        let old = match fs::read(&target) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(_) => {
                return Err(format!(
                    "the log {} is neither tracked at HEAD nor readable in the working copy",
                    log.display()
                ))
            }
        };
        let line = format!(
            "| {} |\n",
            row.iter().map(|c| c.trim()).collect::<Vec<_>>().join(" | ")
        );
        let new = match &old {
            Some(old) => {
                let text = std::str::from_utf8(old).map_err(|_| "the log is not UTF-8")?;
                let at = table_end(text)?;
                [&old[..at], line.as_bytes(), &old[at..]].concat()
            }
            None => format!("{NEW_LOG_TABLE}{line}").into_bytes(),
        };
        let dir = target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| root.clone());
        if old.is_none() {
            // Exclusive: a file that appeared since the read is never overwritten.
            fs::create_dir_all(&dir)
                .ok()
                .and_then(|()| publish_exclusive(&target, &new).ok())
                .ok_or_else(|| format!("the log {} could not be created", log.display()))?;
        } else {
            let tmp = dir.join(format!(".spec-approve-{}.tmp", std::process::id()));
            let write = (|| -> std::io::Result<()> {
                let mut f = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&tmp)?;
                f.write_all(&new)?;
                f.sync_all()?;
                if let Ok(m) = fs::metadata(&target) {
                    fs::set_permissions(&tmp, m.permissions())?;
                }
                fs::rename(&tmp, &target)
            })();
            if write.is_err() {
                let _ = fs::remove_file(&tmp);
                return Err("the log replace failed; the log is unchanged".into());
            }
        }
        if fs::read(&target).ok().as_deref() != Some(new.as_slice()) {
            return Err("the log replace failed: the read-back differs".into());
        }
        let log_str = log.to_string_lossy();
        Ok(json!({
            "log": log_str,
            "mode": if old.is_some() { "applied-untracked" } else { "created-untracked" },
            "head": head,
            "rows_added": 1,
            "lines_removed": 0,
            "sha256_before": old.map(|old| format!("{:x}", Sha256::digest(&old))),
            "sha256_after": format!("{:x}", Sha256::digest(&new)),
            "writes": [log_str],
            "note": "the log is not tracked at HEAD; the row went to the working-copy file and no git state was written",
        }))
    }

    // ---- the apply form ----------------------------------------------------------------------

    /// REQ-2's `--apply`: find every USER-DECISION approval record through the card, keep the
    /// ones the decisions log backs, compare the working tree's digest with their recorded
    /// digests, then insert the matching record's block into the frontmatter. A second apply
    /// of the same record changes nothing.
    fn apply_block(req: &Request<'_>) -> Result<Value> {
        let refused = |m: String| format!("spec approve --apply refused: {m}");
        let (root, _) = sd::specs_dir(req.project)?;
        let home = command::resolve_home(req.home.map(PathBuf::from))
            .map_err(|e| refused(format!("the ledger home cannot be resolved: {e}")))?;
        let project_id = command::project_id_of(req.project)
            .map_err(|e| refused(format!("the project's ledger cannot be found: {e}")))?;
        let read = ledger::open_read_only(&home, &project_id)
            .map_err(|e| refused(format!("the ledger cannot be opened: {e}")))?;
        // The cards to search: the one given, else every card that names this SPEC.
        let card_ids: Vec<i64> = match req.card {
            Some(_) => vec![card_number(req.card).map_err(refused)?],
            None => {
                let cards = crate::card::spec_link::cards_of(read.conn(), req.id)
                    .map_err(|e| refused(format!("the linked cards cannot be read: {e}")))?;
                let ids: Vec<i64> = cards.iter().filter_map(|c| c["card_id"].as_i64()).collect();
                if ids.is_empty() {
                    return Err(refused(format!(
                        "no card names {} in the ledger; pass --card with the card the approval \
                         was recorded on",
                        req.id
                    )));
                }
                ids
            }
        };
        // Every USER-DECISION note of the record shape, not only the newest one: which of them
        // is the approval is decided below, by the decisions log and the working tree.
        let candidates = approval_note(&read, &card_ids, req.id);
        if candidates.is_empty() {
            return Err(refused(if req.card.is_some() {
                format!(
                    "the card holds no USER-DECISION approval note naming {}; record the \
                     approval with `spec approve` first",
                    req.id
                )
            } else {
                format!(
                    "no USER-DECISION approval note naming {} on the cards that name the SPEC; \
                     pass --card with the card the approval was recorded on",
                    req.id
                )
            }));
        }
        // A record is an approval only where the decisions log's row backs it; the log is read
        // once, from the same working copy the record form wrote its row to.
        let log_text = log_approval_text(&root, req.log).map_err(refused)?;
        let backed: Vec<(i64, i64, i64, String, String)> = candidates
            .iter()
            .filter(|r| log_backs_approval(&log_text, req.id, r.0, &r.3))
            .cloned()
            .collect();
        // `--digest` with `--apply` pins the record to match; a mimic is never pinned into one.
        let pinned: Vec<(i64, i64, i64, String, String)> = match req.digest {
            Some(pin) => backed
                .iter()
                .filter(|r| r.3.as_str() == pin)
                .cloned()
                .collect(),
            None => backed.clone(),
        };
        // REQ-2: refuse when the working tree's digest no longer matches a recorded one.
        let doc = sd::find(req.project, req.id).map_err(refused)?;
        let Some(tree_digest) = doc.approval_digest.clone() else {
            return Err(refused(
                "the working tree's SPEC has no computable approval_digest; every requirement \
                 must be a GEARS sentence"
                    .to_string(),
            ));
        };
        // One record per card and digest: a note that repeats a record's first line shares the
        // one decisions-log row that backs it, so the record is that group's first note — the
        // one the record form wrote the row with — and a later paste-back never shadows it.
        let mut records: Vec<(i64, i64, i64, String, String)> = Vec::new();
        for r in &pinned {
            if let Some(p) = records.iter_mut().find(|p| p.0 == r.0 && p.3 == r.3) {
                if r.1 < p.1 {
                    *p = r.clone();
                }
            } else {
                records.push(r.clone());
            }
        }
        // The record whose digest the working tree still computes; on ties the highest note.
        let Some((card, note_id, created_at, digest, basis)) = records
            .iter()
            .filter(|r| r.3 == tree_digest)
            .max_by_key(|r| r.1)
            .cloned()
        else {
            // One refusal for both causes, every record's digest in it: the operator compares
            // the tree's value with each record and sees which ones the log backs.
            let listed = candidates
                .iter()
                .map(|(_, note_id, _, digest, _)| {
                    let is_backed = backed.iter().any(|b| b.1 == *note_id);
                    if is_backed {
                        format!("note {note_id} digest {digest}")
                    } else {
                        format!("note {note_id} digest {digest} (no decisions-log row)")
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            let cause = if backed.is_empty() {
                format!(
                    "no approval record is backed by the decisions log ({}); read {} approval \
                     record(s): {listed}; the working tree computes {tree_digest}; nothing was \
                     written",
                    req.log.display(),
                    candidates.len()
                )
            } else {
                let mut mismatch = format!(
                    "the SPEC changed since the approval: the working tree computes \
                     {tree_digest}; read {} approval record(s): {listed}; none matches",
                    candidates.len()
                );
                if let Some(pin) = req.digest {
                    mismatch.push_str(&format!(" --digest {pin}"));
                }
                mismatch.push_str("; nothing was written");
                mismatch
            };
            return Err(refused(cause));
        };
        // The block is rebuilt from the note, never carried by hand: the date is the note's own
        // stamp, the digest and the basis are its lines, so the answer of the approving run and
        // this block are the same bytes.
        let block = approval_block(&utc_date(created_at as u64), &basis, &digest);
        let path = root.join(sd::SPECS_DIR).join(req.id).join(sd::SPEC_FILE);
        let before =
            fs::read(&path).map_err(|_| refused("the SPEC file cannot be read".to_string()))?;
        match doc.approval.as_ref() {
            Some(a) if a.digest.as_deref() == Some(digest.as_str()) => {
                return Ok(json!({
                    "action": "apply",
                    "id": req.id,
                    "card": format!("C-{card}"),
                    "applied": false,
                    "path": format!("{}/{}/{}", sd::SPECS_DIR, req.id, sd::SPEC_FILE),
                    "approval_digest": digest,
                    "approval_block": block,
                    "writes": false,
                }));
            }
            Some(a) => {
                return Err(refused(format!(
                    "the SPEC already carries another approval record ({}); raise `revision` and \
                     approve again",
                    a.digest.as_deref().unwrap_or_default()
                )));
            }
            None => {}
        }
        let after = insert_before_closing_fence(&before, &block)
            .map_err(|e| refused(format!("the approval block cannot be inserted: {e}")))?;
        publish_replace(&path, Some(&before), &after)
            .map_err(|e| refused(format!("the SPEC file replace failed: {e}")))?;
        Ok(json!({
            "action": "apply",
            "id": req.id,
            "card": format!("C-{card}"),
            "applied": true,
            "note": note_id,
            "path": format!("{}/{}/{}", sd::SPECS_DIR, req.id, sd::SPEC_FILE),
            "approval_digest": digest,
            "approval_block": block,
            "writes": true,
        }))
    }

    /// Every USER-DECISION note naming `spec_id` on any of `card_ids`, each with its card, id,
    /// stamp and the recorded digest and basis, newest note first per card. A note that fails
    /// the shape, the digest form or the basis check is skipped; which of the rest is the
    /// approval, `--apply` decides through the decisions log and the working tree.
    fn approval_note(
        read: &ledger::ReadLedger,
        card_ids: &[i64],
        spec_id: &str,
    ) -> Vec<(i64, i64, i64, String, String)> {
        use rusqlite::params;
        let mut all: Vec<(i64, i64, i64, String, String)> = Vec::new();
        for card_id in card_ids {
            let Ok(mut stmt) = read.conn().prepare(
                "SELECT note_id, body, created_at FROM card_note \
                 WHERE card_id = ?1 AND kind = 'decision' ORDER BY note_id DESC",
            ) else {
                continue;
            };
            let Ok(rows) = stmt.query_map(params![card_id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            }) else {
                continue;
            };
            for (note_id, body, created_at) in rows.flatten() {
                let Some(first) = body.lines().next() else {
                    continue;
                };
                if !first.starts_with("USER-DECISION ")
                    || !first.contains(APPROVAL_NOTE_MARK)
                    || !first.contains(&format!(" {spec_id} "))
                {
                    continue;
                }
                let Some(digest) = first.split(APPROVAL_NOTE_MARK).last().map(str::trim) else {
                    continue;
                };
                if digest_form(digest).is_none() {
                    continue;
                }
                let Some(basis) = body
                    .lines()
                    .find_map(|l| l.strip_prefix("- 근거: ").map(str::trim))
                else {
                    continue;
                };
                all.push((
                    *card_id,
                    note_id,
                    created_at,
                    digest.to_string(),
                    basis.to_string(),
                ));
            }
        }
        all
    }

    /// The decisions log's working-copy text under `root`, read only: the row an approval
    /// record leans on sits there, whether a commit carries the log or not. The path must have
    /// the same relative-normal-components shape `decision_log` appends under, and every error
    /// names the log path.
    ///
    /// @cc:careful: the name holds no "home" on purpose and the read stays a `fs::read` of
    /// `root` joined with `log` — tests/home_write_scan.rs classifies this file's functions by
    /// name, and an unclassified HOME read fails the scan.
    fn log_approval_text(root: &Path, log: &Path) -> Result<String> {
        if log.as_os_str().is_empty()
            || !log.components().all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(format!(
                "the decisions log {} is not a relative path inside the repository",
                log.display()
            ));
        }
        let bytes = fs::read(root.join(log))
            .map_err(|e| format!("the decisions log {} cannot be read: {e}", log.display()))?;
        String::from_utf8(bytes)
            .map_err(|_| format!("the decisions log {} is not UTF-8", log.display()))
    }

    /// Whether one row of the decisions log backs the record: a single row of the table must
    /// carry the card cell, the SPEC approval subject and the digest together. The holder-path
    /// row reads `digest <digest>; no registered leader; …`, so the plain `digest <digest>`
    /// substring matches it too.
    fn log_backs_approval(log_text: &str, spec_id: &str, card: i64, digest: &str) -> bool {
        let card_cell = format!("C-{card}");
        let subject = format!("SPEC 승인 {spec_id} rev ");
        let note = format!("digest {digest}");
        log_text.lines().filter(|row| row.contains('|')).any(|row| {
            row.split('|').any(|cell| cell.trim() == card_cell)
                && row.contains(&subject)
                && row.contains(&note)
        })
    }

    /// The block line `spec show` reads back: one frontmatter line, the digest inside.
    fn approval_block(at: &str, basis: &str, digest: &str) -> String {
        format!("approval: {{by: user, at: {at}, basis: \"{basis}\", digest: \"{digest}\"}}")
    }

    /// `before` with `block` inserted as the frontmatter's last line, everything else
    /// byte-identical. The opening and closing `---` fences are found first.
    fn insert_before_closing_fence(before: &[u8], block: &str) -> Result<Vec<u8>> {
        let text = String::from_utf8(before.to_vec())
            .map_err(|_| "the SPEC file is not UTF-8".to_string())?;
        let mut fences = 0usize;
        let mut offset = 0usize;
        for line in text.split_inclusive('\n') {
            if line.trim_end() == "---" {
                fences += 1;
                if fences == 2 {
                    let mut out = Vec::with_capacity(before.len() + block.len() + 1);
                    out.extend_from_slice(&before[..offset]);
                    out.extend_from_slice(block.as_bytes());
                    out.push(b'\n');
                    out.extend_from_slice(&before[offset..]);
                    return Ok(out);
                }
            }
            offset += line.len();
        }
        Err("the frontmatter has no closing `---` line".into())
    }

    // ---- shared checks and readers -----------------------------------------------------------

    /// `sha256:` plus 64 lowercase hex digits, the form `spec show` prints.
    fn digest_form(digest: &str) -> Option<&str> {
        let hex = digest.strip_prefix("sha256:")?;
        (hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .then_some(digest)
    }

    /// The blob `rev_path` (`<commit>:<path>`) names, read-only, through the scrubbed git: the
    /// caller's git variables must not redirect the read.
    fn git_show(root: &Path, rev_path: &str) -> Result<String> {
        let mut cmd = Process::new(resolve("git"));
        identity::scrub_git_env(&mut cmd);
        let out = cmd
            .arg("--no-optional-locks")
            .arg("-C")
            .arg(root)
            .arg("show")
            .arg(rev_path)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C")
            .output()
            .map_err(|_| "git could not run".to_string())?;
        if !out.status.success() {
            return Err(format!(
                "the SPEC file is not at that commit: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        String::from_utf8(out.stdout).map_err(|_| "the SPEC blob is not UTF-8".to_string())
    }

    /// This machine's clock, once, in seconds since the epoch.
    fn now_secs() -> Result<i64> {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "the system clock is before the Unix epoch".to_string())
            .map(|d| d.as_secs() as i64)
    }

    /// The decisions log's time stamp, `HH:MM(MM-DD)` in KST (UTC+9, no daylight saving), the
    /// shape the log's first column carries. The date part comes from the same shifted instant.
    fn kst_stamp(secs: i64) -> String {
        let kst = secs + 9 * 3600;
        let time_of_day = kst.rem_euclid(86_400) as u64;
        let date = utc_date(kst as u64);
        format!(
            "{:02}:{:02}({})",
            time_of_day / 3600,
            (time_of_day % 3600) / 60,
            &date[5..]
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn kst_stamp_shifts_nine_hours_and_keeps_the_date_part() {
            // 2026-12-09 23:30Z is 12-10 08:30 in KST: the date part moves with the shift.
            let secs = utc_secs(2026, 12, 9, 23, 30);
            assert_eq!(kst_stamp(secs), "08:30(12-10)");
        }

        #[test]
        fn kst_stamp_stays_in_the_same_day_for_a_daytime_utc_instant() {
            let secs = utc_secs(2026, 12, 10, 6, 5);
            assert_eq!(kst_stamp(secs), "15:05(12-10)");
        }

        /// The epoch seconds of a UTC wall-clock time, read by the same civil-date arithmetic
        /// the product uses, so the test has no second date implementation.
        fn utc_secs(year: i64, month: u32, day: u32, hour: u64, minute: u64) -> i64 {
            let text = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:00Z");
            crate::forge::policy::parse_utc(&text).expect("fixture time parses")
        }

        #[test]
        fn approval_block_is_the_one_frontmatter_line_spec_show_reads() {
            let block = approval_block("2026-12-10", "결정 202-3", "sha256:abc");
            assert_eq!(
                block,
                "approval: {by: user, at: 2026-12-10, basis: \"결정 202-3\", digest: \"sha256:abc\"}"
            );
        }

        #[test]
        fn insertion_lands_inside_the_frontmatter_and_keeps_every_other_byte() {
            let before = b"---\nid: x\nrevision: 1\n---\n\n# x\n".to_vec();
            let after = insert_before_closing_fence(&before, "approval: {by: user}").unwrap();
            assert_eq!(
                String::from_utf8(after).unwrap(),
                "---\nid: x\nrevision: 1\napproval: {by: user}\n---\n\n# x\n"
            );
        }

        #[test]
        fn insertion_refuses_text_without_a_closed_frontmatter() {
            assert!(insert_before_closing_fence(b"# no frontmatter\n", "x").is_err());
            assert!(insert_before_closing_fence(b"---\nonly one fence\n", "x").is_err());
        }

        #[test]
        fn digest_form_takes_only_the_canonical_shape() {
            assert_eq!(digest_form("sha256:00ff"), None);
            let full = format!("sha256:{}", "a".repeat(64));
            assert_eq!(digest_form(&full), Some(full.as_str()));
            assert_eq!(digest_form("sha256:ABCD"), None);
            assert_eq!(digest_form("0000"), None);
        }
    }
}
