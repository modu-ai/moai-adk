//! The release audit summary (SPEC-20261125-release-audit-summary): one comment on a release pull
//! request that lists, for every first-parent commit of `base..head`, the verdict the ledger
//! holds. This file is the grammar the command that builds the comment and the `audit-gate` job
//! that reads it share: [`render`] writes it, [`parse`] reads it, and both live here so the two
//! sides cannot drift apart.
//!
//! ```text
//! RELEASE-AUDIT-SUMMARY head=<40hex> base=<40hex> [fork=<40hex>] landings=<N> [pre=<K>]
//! S s1 <session id>                      (one line per session, numbered from 1)
//! L <sha40> p=<first parent 12hex> PASS v=<card>:<head12>:<tier>:<sN>:<sN.sN|->:<event> [v=...]
//! L <sha40> p=<12hex> ABS <target sha12>
//! L <sha40> p=<12hex> NONE c=<card,card|-> | <title, at most 40 bytes>
//! L <sha40> p=<12hex> PRE t=<unix seconds> c=<card,card|-> | <title>
//! L <sha40> p=<12hex> FAIL why=<code> c=<card,card|-> | <title>
//! L <sha40> p=<12hex> REC m=<second parent 12hex>
//! ```
//!
//! A `REC` line (SPEC-20261218-release-summary-record-merge) is the record merge `card
//! release-finish` makes: two parents, the first parent's tree, and a second parent that is
//! already on the base's side. It changes no file, so it has no verdict. The builder writes it only
//! with the ledger's `card.synced` row of source `origin/main` for the commit; the gate counts it
//! only when it read the two parents, the equal trees and the ancestry from GitHub itself.
//! In a `PASS` verdict, event `0` (a landing whose own row recorded a receipt verdict) is read only
//! at tier 0 or 1.
//!
//! ```text
//! <!-- moai-release-audit-summary <head 40hex> -->
//! ```
//!
//! A range whose single comment is over the cap is split into 2 to 99 part comments
//! (SPEC-20261126-release-summary-parts): the same lines in the same order, a header that adds
//! `part=<i>/<n> set=<64hex> from=<40hex> to=<40hex>` after `landings=` (and `pre=`), and a marker
//! that names the head, the set and the part. `head` and `base` stay those of the whole range;
//! `from` (excluded) and `to` bound the part's own chain.
//!
//! `fork=` (SPEC-20261215-release-audit-fork-base) is written only when the first-parent line of
//! the head does not pass through `base`, because `base` (main) was merged back into the head as a
//! second parent. The chain then starts at `fork`, the first parent of its oldest commit, which is
//! an ancestor of `base`; the gate has to see that for itself.
//!
//! A `PRE` line is a `NONE` line of a commit committed before [`PRE_CUTOFF_UNIX`] (the first v4's
//! D-1 rule); `pre=<K>`, written only when K is at least 1, says how many there are.
//!
//! The first line never starts with `AUDIT #`, so the older reader of verdict comments never takes
//! the summary for one of its own lines. The body holds only hex, ids and numbers except the
//! cleaned title of a line without a passing verdict.

use crate::card::land::check;
use crate::forge::connector::{
    summary_comment_body, HostConnector, HostKind, ProjectRef, SummaryOutcome, SummaryTarget,
};
use crate::forge::public_text::clean_public_text;
use crate::forge::transport::redact;
use crate::ledger::{self, workflow, LedgerError};
use crate::trailers;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

/// The first word of the first line.
pub const HEADER: &str = "RELEASE-AUDIT-SUMMARY";

/// The most bytes the posted comment may have. Beyond it the command refuses, it never cuts
/// (GitHub's own limit is 65536 characters; the official wording was not read).
pub const MAX_COMMENT_BYTES: usize = 60_000;

/// The most bytes of a line's title.
pub const TITLE_MAX_BYTES: usize = 40;

/// The most part comments one range is split into (SPEC-20261126-release-summary-parts D-10).
pub const MAX_PARTS: usize = 99;

/// The cutoff of the first v4's D-1 rule (SPEC-20261126-release-summary-parts D-13):
/// 2026-11-25T00:00:00Z, 2026-11-25 09:00 KST. A commit committed before it that has no passing
/// verdict and no `FAIL` is a `PRE` line instead of a `NONE` line; the command that builds the
/// comment and the gate that reads it use this one value. The first `card.verdict` row of the
/// ledger is 2026-11-24T16:18:10Z, and from this day on most landings name a verdict.
pub const PRE_CUTOFF_UNIX: u64 = 1_795_564_800;

const MARKER_PREFIX: &str = "<!-- moai-release-audit-summary ";

/// What the comment says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// The pull request head, 40 lowercase hex.
    pub head: String,
    /// The merge base of the pull request, 40 lowercase hex.
    pub base: String,
    /// Where the chain of [`Summary::lines`] starts when that is not [`Summary::base`]: an
    /// ancestor of `base`, 40 lowercase hex. `None` when the chain starts at `base`.
    pub fork: Option<String>,
    /// The session table; session `sN` is `sessions[N - 1]`.
    pub sessions: Vec<String>,
    /// One line per first-parent commit of `base..head`, oldest first.
    pub lines: Vec<Line>,
}

impl Summary {
    /// The commit before the first line: [`Summary::fork`], else [`Summary::base`].
    pub fn start(&self) -> &str {
        self.fork.as_deref().unwrap_or(&self.base)
    }
}

/// One first-parent commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub sha: String,
    /// The first 12 hex digits of the first parent.
    pub parent: String,
    pub kind: Kind,
}

/// What the ledger says of the commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Every card the commit closed has a passing verdict.
    Pass(Vec<Verdict>),
    /// The commit belongs to a later landing (a lane that was fast-forwarded in): the first 12
    /// hex digits of that landing's commit.
    Abs { target: String },
    /// No passing verdict: a commit with no landing row, a card with no usable verdict, or a
    /// reviewer who is no independent one.
    None { cards: Vec<i64>, title: String },
    /// Like `None`, for a commit committed before [`PRE_CUTOFF_UNIX`] (`t` is its committer time,
    /// unix seconds). The gate counts it only when `t` is before the cutoff.
    Pre {
        t: u64,
        cards: Vec<i64>,
        title: String,
    },
    /// A FAIL verdict stands against the commit.
    Fail {
        why: String,
        cards: Vec<i64>,
        title: String,
    },
    /// The record merge of `card release-finish`: the first 12 hex digits of its second parent.
    /// The gate counts it only after it read the facts itself (REQ-4).
    Rec { m: String },
}

/// One card's passing verdict on a `PASS` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub card: i64,
    /// The first 12 hex digits of the audited head.
    pub head: String,
    pub tier: u8,
    /// Index into [`Summary::sessions`].
    pub reviewer: usize,
    /// Indexes into [`Summary::sessions`]: the sessions that wrote or held the card.
    pub excluded: Vec<usize>,
    /// The verdict event of the ledger.
    pub event: i64,
}

impl Verdict {
    /// Whether the audit gate counts this verdict (REQ-14): the list of sessions that wrote or
    /// held the card is not empty and the reviewer is none of them, compared with
    /// [`trailers::same_identity`].
    pub fn counts(&self, summary: &Summary) -> bool {
        let Some(reviewer) = summary.sessions.get(self.reviewer) else {
            return false;
        };
        !self.excluded.is_empty()
            && !self.excluded.iter().any(|&i| {
                summary
                    .sessions
                    .get(i)
                    .is_none_or(|other| trailers::same_identity(other, reviewer))
            })
    }
}

/// The one-line marker the posted comment ends with.
pub fn marker(head: &str) -> String {
    format!("{MARKER_PREFIX}{head} -->")
}

/// A title for a line: the first line of `raw` made safe to post ([`clean_public_text`]), cut to
/// [`TITLE_MAX_BYTES`] bytes on a character boundary; `-` when nothing is left.
pub fn clean_title(raw: &str) -> String {
    let first = raw.lines().next().unwrap_or("").trim();
    let (cleaned, _) = clean_public_text(first);
    let one_line = cleaned.replace('\n', " ");
    let mut end = one_line.len().min(TITLE_MAX_BYTES);
    while !one_line.is_char_boundary(end) {
        end -= 1;
    }
    let cut = one_line[..end].trim();
    if cut.is_empty() {
        "-".to_string()
    } else {
        cut.to_string()
    }
}

fn session_ref(index: usize) -> String {
    format!("s{}", index + 1)
}

fn cards_text(cards: &[i64]) -> String {
    if cards.is_empty() {
        "-".to_string()
    } else {
        cards
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// The header fields only a part comment has (SPEC-20261126-release-summary-parts REQ-5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartInfo {
    /// 1 to `of`.
    pub index: usize,
    /// 2 to [`MAX_PARTS`]: a set of one part does not exist.
    pub of: usize,
    /// The set id, 64 lowercase hex ([`set_id`]).
    pub set: String,
    /// The commit before the part's first line, 40 hex: the range's base for part 1, else the
    /// last commit of the part before.
    pub from: String,
    /// The part's last commit, 40 hex: the head for the last part.
    pub to: String,
}

/// One comment as read: its lines, and the part fields when it is a part comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// `head` and `base` are those of the whole range, also for a part.
    pub summary: Summary,
    pub part: Option<PartInfo>,
}

/// How many lines of `lines` are `PRE` lines.
pub fn pre_count(lines: &[Line]) -> usize {
    lines
        .iter()
        .filter(|l| matches!(l.kind, Kind::Pre { .. }))
        .count()
}

/// The marker a part comment ends with: it names the head, the set and the part, and is no
/// substring of a single comment's marker nor the other way round (D-1).
pub fn part_marker(head: &str, set: &str, index: usize, of: usize) -> String {
    format!("{MARKER_PREFIX}{head} set={set} part={index}/{of} -->")
}

/// The summary as text, without the marker.
pub fn render(summary: &Summary) -> String {
    render_text(summary, None)
}

/// A part comment as text, without the marker.
pub fn render_part(summary: &Summary, part: &PartInfo) -> String {
    render_text(summary, Some((part, true)))
}

/// The text of a summary or a part; for a part, `with_set` says whether the `set=` field is
/// written (the set id is computed over the text without it).
fn render_text(summary: &Summary, part: Option<(&PartInfo, bool)>) -> String {
    let mut out = format!("{HEADER} head={} base={}", summary.head, summary.base);
    if let Some(fork) = &summary.fork {
        out.push_str(&format!(" fork={fork}"));
    }
    out.push_str(&format!(" landings={}", summary.lines.len()));
    let pre = pre_count(&summary.lines);
    if pre > 0 {
        out.push_str(&format!(" pre={pre}"));
    }
    if let Some((info, with_set)) = part {
        out.push_str(&format!(" part={}/{}", info.index, info.of));
        if with_set {
            out.push_str(&format!(" set={}", info.set));
        }
        out.push_str(&format!(" from={} to={}", info.from, info.to));
    }
    for (i, id) in summary.sessions.iter().enumerate() {
        out.push_str(&format!("\nS {} {id}", session_ref(i)));
    }
    for line in &summary.lines {
        out.push_str(&format!("\nL {} p={} ", line.sha, line.parent));
        match &line.kind {
            Kind::Pass(verdicts) => {
                out.push_str("PASS");
                for v in verdicts {
                    let excluded = if v.excluded.is_empty() {
                        "-".to_string()
                    } else {
                        v.excluded
                            .iter()
                            .map(|&i| session_ref(i))
                            .collect::<Vec<_>>()
                            .join(".")
                    };
                    out.push_str(&format!(
                        " v={}:{}:{}:{}:{excluded}:{}",
                        v.card,
                        v.head,
                        v.tier,
                        session_ref(v.reviewer),
                        v.event
                    ));
                }
            }
            Kind::Abs { target } => out.push_str(&format!("ABS {target}")),
            Kind::Rec { m } => out.push_str(&format!("REC m={m}")),
            Kind::None { cards, title } => {
                out.push_str(&format!("NONE c={} | {title}", cards_text(cards)))
            }
            Kind::Pre { t, cards, title } => {
                out.push_str(&format!("PRE t={t} c={} | {title}", cards_text(cards)))
            }
            Kind::Fail { why, cards, title } => {
                out.push_str(&format!("FAIL why={why} c={} | {title}", cards_text(cards)))
            }
        }
    }
    out
}

/// The id of a set of part comments (D-3): the SHA-256, 64 lowercase hex, of the JSON array of
/// every part's redacted text without its `set=` field, in part order. The gate computes it again
/// from the parts it reads, so a line edited by hand changes the id.
pub fn set_id(parts: &[(Summary, PartInfo)]) -> String {
    let texts: Vec<String> = parts
        .iter()
        .map(|(summary, info)| redact(&render_text(summary, Some((info, false)))))
        .collect();
    let json = serde_json::to_string(&texts).unwrap_or_default();
    crate::digest(json.as_bytes())
        .trim_start_matches("sha256:")
        .to_string()
}

/// The size of a comment with CRLF line ends counted (D-12): GitHub may hand a comment back with
/// `\r\n`, and a part near the cap must still read.
pub fn crlf_len(text: &str) -> usize {
    text.len() + text.matches('\n').count()
}

/// The exact comment the connector posts for one part: the cleaned body, a blank line and the
/// part's marker. A part over the cap with CRLF counted is refused.
pub fn part_comment(summary: &Summary, part: &PartInfo) -> Result<String, String> {
    let marker = part_marker(&summary.head, &part.set, part.index, part.of);
    let text = summary_comment_body(&render_part(summary, part), &marker);
    let bytes = crlf_len(&text);
    if bytes > MAX_COMMENT_BYTES {
        return Err(format!(
            "part {}/{} would be {bytes} bytes with CRLF counted, over the {MAX_COMMENT_BYTES} \
             byte cap; refused, not cut",
            part.index, part.of
        ));
    }
    Ok(text)
}

/// Refuses a comment of `bytes` bytes when it is longer than [`MAX_COMMENT_BYTES`].
pub fn check_size(bytes: usize) -> Result<(), String> {
    if bytes > MAX_COMMENT_BYTES {
        Err(format!(
            "the comment would be {bytes} bytes, over the {MAX_COMMENT_BYTES} byte cap; refused, \
             not cut"
        ))
    } else {
        Ok(())
    }
}

/// The exact comment the connector posts: the cleaned body, a blank line and the marker
/// ([`summary_comment_body`]). A comment over the cap is refused.
pub fn comment(summary: &Summary) -> Result<String, String> {
    let text = summary_comment_body(&render(summary), &marker(&summary.head));
    check_size(text.len())?;
    Ok(text)
}

/// The digest of the comment's bytes: what a person approved is what is posted.
pub fn plan_digest(comment: &str) -> String {
    crate::digest(comment.as_bytes())
}

/// Reads a single summary comment: with or without the trailing marker, with LF or CRLF line
/// ends. A comment that does not form one unbroken chain from `base` to `head` is refused
/// (REQ-11), so the caller has to compare only [`Summary::head`] and [`Summary::base`] with what
/// it knows. A part comment is no single summary: it is refused here and read by [`parse_any`].
pub fn parse(text: &str) -> Result<Summary, String> {
    let parsed = parse_any(text)?;
    if parsed.part.is_some() {
        return Err("a part comment is read with parse_any, not as a single summary".to_string());
    }
    Ok(parsed.summary)
}

/// Reads a single summary or a part comment. One part is checked on its own (SPEC
/// REQ-10): the header, part 1 starting at `base` and part `n` ending at `head`, the unbroken
/// chain from `from` to `to`, the line counts (`landings=`, `pre=`), the marker, the cap and the
/// session table.
pub fn parse_any(text: &str) -> Result<Parsed, String> {
    if text.len() > MAX_COMMENT_BYTES {
        return Err(format!(
            "a summary comment is at most {MAX_COMMENT_BYTES} bytes; this one has {}",
            text.len()
        ));
    }
    let text = text.replace("\r\n", "\n");
    let mut lines: Vec<&str> = text.split('\n').collect();
    while lines.last() == Some(&"") {
        lines.pop();
    }
    let marker_line = match lines.last() {
        Some(last) if last.starts_with(MARKER_PREFIX) => {
            let last = *last;
            lines.pop();
            if lines.pop() != Some("") {
                return Err("the marker line must follow one blank line".to_string());
            }
            Some(last)
        }
        _ => None,
    };
    let mut rest = lines.into_iter().enumerate();
    let (_, first) = rest.next().ok_or("the comment is empty")?;
    let Header {
        head,
        base,
        fork,
        landings,
        pre,
        part,
    } = parse_header(first)?;
    if let Some(found) = marker_line {
        let expected = match &part {
            None => marker(&head),
            Some(info) => part_marker(&head, &info.set, info.index, info.of),
        };
        if found != expected {
            return Err(
                "the marker names another head, set or part than the first line".to_string(),
            );
        }
    }
    let mut sessions: Vec<String> = Vec::new();
    let mut parsed: Vec<Line> = Vec::new();
    for (at, line) in rest {
        let at = at + 1;
        if let Some(entry) = line.strip_prefix("S ") {
            if !parsed.is_empty() {
                return Err(format!("line {at}: a session line after a landing line"));
            }
            let (tag, id) = entry
                .split_once(' ')
                .ok_or_else(|| format!("line {at}: a session line is `S sN <id>`"))?;
            if tag != session_ref(sessions.len()) {
                return Err(format!(
                    "line {at}: the sessions are numbered s1, s2, ... in order"
                ));
            }
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(format!(
                    "line {at}: a session id has no blank or control character"
                ));
            }
            if sessions.iter().any(|s| s.eq_ignore_ascii_case(id)) {
                return Err(format!("line {at}: a session is listed twice"));
            }
            sessions.push(id.to_string());
        } else if let Some(entry) = line.strip_prefix("L ") {
            parsed
                .push(parse_landing(entry, sessions.len()).map_err(|e| format!("line {at}: {e}"))?);
        } else {
            return Err(format!(
                "line {at}: not a session line, a landing line or blank"
            ));
        }
    }
    if parsed.is_empty() || parsed.len() != landings {
        return Err(format!(
            "the first line says landings={landings} but the comment has {} landing lines",
            parsed.len()
        ));
    }
    let pres = pre_count(&parsed);
    if pres != pre {
        return Err(format!(
            "the first line says {} PRE lines but the comment has {pres}",
            if pre == 0 {
                "no `pre=` count, so no".to_string()
            } else {
                pre.to_string()
            }
        ));
    }
    let start = fork.as_deref().unwrap_or(&base);
    match &part {
        None => check_chain(&parsed, start, &head)?,
        Some(info) => {
            check_chain(&parsed, &info.from, &info.to)?;
            if info.index == 1 && info.from != start {
                return Err("part 1 starts at the base of the range, or at its fork".to_string());
            }
            if info.index == info.of && info.to != head {
                return Err("the last part ends at the head of the range".to_string());
            }
        }
    }
    Ok(Parsed {
        summary: Summary {
            head,
            base,
            fork,
            sessions,
            lines: parsed,
        },
        part,
    })
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A decimal number without sign or leading zero, at least `min`.
fn number(text: &str, min: u64) -> Result<u64, String> {
    let canonical = !text.is_empty()
        && text.bytes().all(|b| b.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    text.parse::<u64>()
        .ok()
        .filter(|n| canonical && *n >= min)
        .ok_or_else(|| format!("`{text}` is not a number of at least {min}"))
}

/// What the first line says.
struct Header {
    head: String,
    base: String,
    fork: Option<String>,
    landings: usize,
    /// The `pre=` count, 0 when the field is absent.
    pre: usize,
    part: Option<PartInfo>,
}

fn parse_header(line: &str) -> Result<Header, String> {
    let shape = "the first line is `RELEASE-AUDIT-SUMMARY head=<40hex> base=<40hex> \
                 [fork=<40hex>] landings=<N> [pre=<K>] [part=<i>/<n> set=<64hex> from=<40hex> \
                 to=<40hex>]`";
    let tokens: Vec<&str> = line.split(' ').collect();
    let [name, head, base, rest @ ..] = tokens.as_slice() else {
        return Err(shape.into());
    };
    let (fork, rest) = match rest.split_first() {
        Some((token, tail)) if token.starts_with("fork=") => (Some(&token["fork=".len()..]), tail),
        _ => (None, rest),
    };
    let [landings, rest @ ..] = rest else {
        return Err(shape.into());
    };
    if *name != HEADER {
        return Err(format!("the first word is not {HEADER}"));
    }
    let field = |token: &str, key: &str| -> Result<String, String> {
        let value = token
            .strip_prefix(key)
            .ok_or_else(|| format!("the first line lacks `{key}`"))?;
        Ok(value.to_string())
    };
    let head = field(head, "head=")?;
    let base = field(base, "base=")?;
    if !is_hex(&head, 40) || !is_hex(&base, 40) {
        return Err("head and base are 40 lowercase hex digits".into());
    }
    let fork = match fork {
        None => None,
        Some(fork) if is_hex(fork, 40) && fork != base => Some(fork.to_string()),
        Some(_) => {
            return Err(
                "fork is 40 lowercase hex digits and is written only when it differs \
                        from base"
                    .into(),
            )
        }
    };
    let landings = number(&field(landings, "landings=")?, 1)? as usize;
    let (pre, rest) = match rest.split_first() {
        Some((token, tail)) if token.starts_with("pre=") => {
            (number(&field(token, "pre=")?, 1)? as usize, tail)
        }
        _ => (0, rest),
    };
    let part = match rest {
        [] => None,
        [part, set, from, to] => {
            let place = field(part, "part=")?;
            let (index, of) = place
                .split_once('/')
                .ok_or("the part field is `part=<i>/<n>`")?;
            let (index, of) = (number(index, 1)? as usize, number(of, 2)? as usize);
            if of > MAX_PARTS || index > of {
                return Err(format!(
                    "`part={place}`: n is 2 to {MAX_PARTS} and i is 1 to n"
                ));
            }
            let set = field(set, "set=")?;
            let from = field(from, "from=")?;
            let to = field(to, "to=")?;
            if !is_hex(&set, 64) || !is_hex(&from, 40) || !is_hex(&to, 40) {
                return Err("set is 64 and from and to are 40 lowercase hex digits".into());
            }
            Some(PartInfo {
                index,
                of,
                set,
                from,
                to,
            })
        }
        _ => return Err(shape.into()),
    };
    Ok(Header {
        head,
        base,
        fork,
        landings,
        pre,
        part,
    })
}

fn parse_session(token: &str, sessions: usize) -> Result<usize, String> {
    let n = token
        .strip_prefix('s')
        .ok_or_else(|| format!("`{token}` is not a session reference"))
        .and_then(|digits| number(digits, 1))?;
    if n as usize > sessions {
        return Err(format!("`{token}` names a session the table does not list"));
    }
    Ok(n as usize - 1)
}

fn parse_cards(text: &str) -> Result<Vec<i64>, String> {
    if text == "-" {
        return Ok(Vec::new());
    }
    text.split(',')
        .map(|c| number(c, 1).map(|n| n as i64))
        .collect()
}

fn parse_title(title: &str) -> Result<String, String> {
    if title.is_empty() || title.len() > TITLE_MAX_BYTES || title.chars().any(char::is_control) {
        return Err(format!(
            "a title is one line of 1 to {TITLE_MAX_BYTES} bytes without control characters"
        ));
    }
    Ok(title.to_string())
}

fn parse_verdict(token: &str, sessions: usize) -> Result<Verdict, String> {
    let body = token
        .strip_prefix("v=")
        .ok_or_else(|| format!("`{token}` is not a verdict (`v=card:head:tier:sN:sN.sN:event`)"))?;
    let parts: Vec<&str> = body.split(':').collect();
    let [card, head, tier, reviewer, excluded, event] = parts.as_slice() else {
        return Err(format!("`{token}` does not have six fields"));
    };
    if !is_hex(head, 12) {
        return Err(format!(
            "`{token}`: the audited head is 12 lowercase hex digits"
        ));
    }
    let tier = number(tier, 0)?;
    if tier > 2 {
        return Err(format!("`{token}`: the tier is 0, 1 or 2"));
    }
    let excluded = if *excluded == "-" {
        Vec::new()
    } else {
        excluded
            .split('.')
            .map(|s| parse_session(s, sessions))
            .collect::<Result<Vec<_>, _>>()?
    };
    // The event is 0 for a landing that carried no verdict event: its evidence is the receipt
    // verdict the landed row itself recorded (SPEC-20261216-release-procedure-cleanup REQ-5), which
    // never stands in for a tier 2 landing (SPEC-20261218-release-summary-record-merge REQ-6).
    let event = number(event, 0)? as i64;
    if event == 0 && tier == 2 {
        return Err(format!(
            "`{token}`: a tier 2 verdict has a verdict event, event 0 is for tier 0 or 1"
        ));
    }
    Ok(Verdict {
        card: number(card, 1)? as i64,
        head: head.to_string(),
        tier: tier as u8,
        reviewer: parse_session(reviewer, sessions)?,
        excluded,
        event,
    })
}

fn parse_landing(entry: &str, sessions: usize) -> Result<Line, String> {
    let (sha, rest) = entry
        .split_once(' ')
        .ok_or("a landing line is `L <sha40> p=<12hex> <kind> ...`")?;
    if !is_hex(sha, 40) {
        return Err("the commit is 40 lowercase hex digits".into());
    }
    let (parent, rest) = rest
        .strip_prefix("p=")
        .and_then(|r| r.split_once(' '))
        .ok_or("the commit is followed by `p=<12hex>`")?;
    if !is_hex(parent, 12) {
        return Err("the parent is 12 lowercase hex digits".into());
    }
    let (word, tail) = match rest.split_once(' ') {
        Some((word, tail)) => (word, Some(tail)),
        None => (rest, None),
    };
    let kind = match (word, tail) {
        ("PASS", Some(tail)) => Kind::Pass(
            tail.split(' ')
                .map(|t| parse_verdict(t, sessions))
                .collect::<Result<Vec<_>, _>>()?,
        ),
        ("PASS", None) => return Err("a PASS line has at least one verdict".into()),
        ("ABS", Some(target)) if is_hex(target, 12) => Kind::Abs {
            target: target.to_string(),
        },
        ("REC", Some(tail)) => {
            let m = tail
                .strip_prefix("m=")
                .filter(|m| is_hex(m, 12))
                .ok_or("a REC line is `REC m=<12hex>`")?;
            Kind::Rec { m: m.to_string() }
        }
        ("REC", None) => return Err("a REC line is `REC m=<12hex>`".into()),
        ("NONE", Some(tail)) => {
            let (cards, title) = tail
                .split_once(" | ")
                .ok_or("a NONE line is `NONE c=<cards> | <title>`")?;
            Kind::None {
                cards: parse_cards(cards.strip_prefix("c=").ok_or("a NONE line has `c=`")?)?,
                title: parse_title(title)?,
            }
        }
        ("PRE", Some(tail)) => {
            let (left, title) = tail
                .split_once(" | ")
                .ok_or("a PRE line is `PRE t=<unix seconds> c=<cards> | <title>`")?;
            let tokens: Vec<&str> = left.split(' ').collect();
            let [time, cards] = tokens.as_slice() else {
                return Err("a PRE line has `t=` and `c=`".into());
            };
            Kind::Pre {
                t: number(time.strip_prefix("t=").ok_or("a PRE line has `t=`")?, 0)?,
                cards: parse_cards(cards.strip_prefix("c=").ok_or("a PRE line has `c=`")?)?,
                title: parse_title(title)?,
            }
        }
        ("FAIL", Some(tail)) => {
            let (left, title) = tail
                .split_once(" | ")
                .ok_or("a FAIL line is `FAIL why=<code> c=<cards> | <title>`")?;
            let tokens: Vec<&str> = left.split(' ').collect();
            let [why, cards] = tokens.as_slice() else {
                return Err("a FAIL line has `why=` and `c=`".into());
            };
            let why = why.strip_prefix("why=").ok_or("a FAIL line has `why=`")?;
            if why.is_empty() || !why.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
                return Err("a reason is lower-case letters and `_`".into());
            }
            Kind::Fail {
                why: why.to_string(),
                cards: parse_cards(cards.strip_prefix("c=").ok_or("a FAIL line has `c=`")?)?,
                title: parse_title(title)?,
            }
        }
        _ => return Err(format!("`{word}` is not a landing kind this reader knows")),
    };
    Ok(Line {
        sha: sha.to_string(),
        parent: parent.to_string(),
        kind,
    })
}

/// The lines form one unbroken first-parent chain from `base` to `head`, no commit twice, and
/// every `ABS` points at a later landing line that is no `ABS` itself.
fn check_chain(lines: &[Line], base: &str, head: &str) -> Result<(), String> {
    let mut previous = &base[..12];
    let mut seen = std::collections::HashSet::new();
    for (i, line) in lines.iter().enumerate() {
        if line.parent != previous {
            return Err(format!(
                "landing {} does not follow the one before it: its first parent is {}, not {previous}",
                i + 1,
                line.parent
            ));
        }
        if !seen.insert(line.sha.as_str()) {
            return Err(format!("landing {} repeats a commit", i + 1));
        }
        previous = &line.sha[..12];
    }
    if lines.last().map(|l| l.sha.as_str()) != Some(head) {
        return Err("the last landing is not the head".to_string());
    }
    for (i, line) in lines.iter().enumerate() {
        if let Kind::Abs { target } = &line.kind {
            let later = lines[i + 1..]
                .iter()
                .any(|l| l.sha[..12] == *target && !matches!(l.kind, Kind::Abs { .. }));
            if !later {
                return Err(format!(
                    "landing {} is absorbed by {target}, which is no later landing line",
                    i + 1
                ));
            }
        }
    }
    Ok(())
}

// ---- the builder -------------------------------------------------------------------------------

type Result<T, E = String> = std::result::Result<T, E>;

/// What the command reads: the project (git history and profile), the HOME that holds its
/// ledger, and the range.
pub struct Request<'a> {
    pub project: &'a Path,
    pub home: &'a Path,
    /// The merge base of the pull request, 40 lowercase hex.
    pub base: &'a str,
    /// The pull request head, 40 lowercase hex.
    pub head: &'a str,
}

/// The summary of a range and what the command shows of it.
pub struct Built {
    pub project_id: String,
    /// The whole range, whatever the number of comments.
    pub summary: Summary,
    /// The comments that would be posted, in order: one for a range that fits, 2 to 99 parts
    /// otherwise (SPEC-20261126-release-summary-parts REQ-1, REQ-2).
    pub comments: Vec<Planned>,
    /// The set id of the parts; `None` for a single comment.
    pub set: Option<String>,
    pub digest: String,
    /// One entry per `NONE` or `FAIL` line.
    pub missing: Vec<Value>,
    /// `PASS`, `ABS`, `NONE` and `FAIL` lines.
    pub counts: [usize; 4],
    /// `PRE` lines (not part of `counts`: they do not make the summary incomplete).
    pub pre: usize,
    /// `REC` lines (record merges; like `PRE` lines they are not part of `counts`).
    pub rec: usize,
}

/// One comment the command would post.
#[derive(Clone, Debug)]
pub struct Planned {
    /// The part fields; `None` for the single comment of a range.
    pub part: Option<PartInfo>,
    pub marker: String,
    /// The text the connector is given (the marker is appended by [`summary_comment_body`]).
    pub body: String,
    /// The exact comment that would be posted, marker included.
    pub text: String,
}

impl Built {
    /// Whether every line has a passing verdict or is absorbed by one that has.
    pub fn complete(&self) -> bool {
        self.counts[2] + self.counts[3] == 0
    }

    fn json(&self, extra: Value) -> Value {
        let mut out = json!({
            "action": "release-audit-summary",
            "project_id": self.project_id,
            "base": self.summary.base,
            "head": self.summary.head,
            "landings": self.summary.lines.len(),
            "counts": {
                "pass": self.counts[0], "abs": self.counts[1],
                "none": self.counts[2], "fail": self.counts[3],
            },
            "complete": self.complete(),
            "missing": self.missing,
            "plan_digest": self.digest,
        });
        // `counts.pre` is there only when a `PRE` line is: the four older counts stay as they were.
        if self.pre > 0 {
            out["counts"]["pre"] = json!(self.pre);
        }
        if self.rec > 0 {
            out["counts"]["rec"] = json!(self.rec);
        }
        // A single comment prints its text, marker and size; a split plan prints the parts and
        // no top-level text, so that no part is read as the whole (SPEC Design).
        match (self.comments.as_slice(), &self.set) {
            ([one], None) => {
                out["marker"] = json!(one.marker);
                out["text"] = json!(one.text);
                out["bytes"] = json!(one.text.len());
            }
            (many, set) => {
                out["set"] = json!(set);
                out["parts"] = Value::Array(
                    many.iter()
                        .map(|c| {
                            json!({
                                "part": c.part.as_ref().map(|p| p.index),
                                "marker": c.marker,
                                "bytes": c.text.len(),
                                "text": c.text,
                            })
                        })
                        .collect(),
                );
            }
        }
        for (key, value) in extra.as_object().into_iter().flatten() {
            out[key] = value.clone();
        }
        out
    }
}

/// One first-parent commit of the range.
struct Entry {
    sha: String,
    parents: Vec<String>,
    /// The committer time in unix seconds; `None` when git's answer is not a number (REQ-26).
    time: Option<u64>,
    subject: String,
}

/// The line of a commit that has no passing verdict (SPEC-20261126-release-summary-parts
/// REQ-18, REQ-20, REQ-21, REQ-26): a `FAIL` line when a `FAIL` verdict stands against it (never
/// a `PRE` line, whatever its time), else a `PRE` line when its committer time is known and
/// before [`PRE_CUTOFF_UNIX`], else a `NONE` line.
fn without_verdict(
    time: Option<u64>,
    failed: Option<String>,
    cards: Vec<i64>,
    title: String,
) -> Kind {
    match (failed, time) {
        (Some(why), _) => Kind::Fail { why, cards, title },
        (None, Some(t)) if t < PRE_CUTOFF_UNIX => Kind::Pre { t, cards, title },
        (None, _) => Kind::None { cards, title },
    }
}

/// One `card.landed` row of the ledger for a commit of the range.
struct Landed {
    /// The verdict event the landing relied on, when the row names one.
    relied: Option<i64>,
    /// The receipt verdict the landing itself recorded (`check-receipt`, tier), when the row's
    /// payload verdict is a [`crate::card::land::check`] `Relied` — the evidence a tier 0·1
    /// landing kept without a verdict event (SPEC-20261216-release-procedure-cleanup REQ-5).
    receipt_verdict: Option<(String, i64)>,
    /// The session that ran the landing.
    lander: String,
}

/// One card's passing verdict before the session table exists.
struct Draft {
    card: i64,
    head: String,
    tier: u8,
    reviewer: String,
    excluded: Vec<String>,
    event: i64,
}

/// What the land rules say of one card on one commit.
enum Judged {
    Pass(Draft),
    Fail { code: String, detail: String },
    None { code: String, detail: String },
}

fn none(code: &str, detail: impl Into<String>) -> Judged {
    Judged::None {
        code: code.to_string(),
        detail: detail.into(),
    }
}

fn check_commit(project: &Path, flag: &str, sha: &str) -> Result<()> {
    if !crate::gate::is_full_sha(sha) {
        return Err(format!("{flag} must be 40 lowercase hex"));
    }
    let spec = format!("{sha}^{{commit}}");
    let found = check::git_text(project, &["rev-parse", "--verify", "--quiet", &spec])
        .map_err(|_| format!("{flag} {sha} is not a commit of this repository"))?;
    if found.trim() != sha {
        return Err(format!("{flag} {sha} is not a commit of this repository"));
    }
    Ok(())
}

/// Where the chain of `entries` (commit and first parent, oldest first) starts: the first parent
/// of the oldest one. That is `base` for a head built on `base`'s line. When `base` was merged back
/// into the head as a second parent it is an earlier commit, which must be an ancestor of `base`
/// (`is_ancestor`), and `base` one of the head's, so no landing between the two is left out. The
/// entries must be one unbroken chain from there (SPEC-20261215-release-audit-fork-base REQ-1,
/// REQ-2).
fn chain_start<'a>(
    base: &str,
    entries: &[(&str, Option<&'a str>)],
    is_ancestor: impl Fn(&str, &str) -> bool,
) -> Result<&'a str> {
    const OFF_LINE: &str = "the first-parent line of --head does not pass through --base";
    let (head, start) = match (entries.last(), entries.first()) {
        (Some(&(head, _)), Some(&(_, Some(start)))) => (head, start),
        _ => return Err(OFF_LINE.to_string()),
    };
    if start != base && !(is_ancestor(start, base) && is_ancestor(base, head)) {
        return Err(format!(
            "{OFF_LINE}: the line starts at {}, and it has to be an ancestor of --base, which has \
             to be an ancestor of --head",
            start.get(..12).unwrap_or(start)
        ));
    }
    let mut previous = start;
    for &(sha, parent) in entries {
        if parent != Some(previous) {
            return Err(format!(
                "{OFF_LINE}: the first parent of {} is not {}",
                sha.get(..12).unwrap_or(sha),
                previous.get(..12).unwrap_or(previous)
            ));
        }
        previous = sha;
    }
    Ok(start)
}

/// The first-parent commits of `base..head`, oldest first, and where their chain starts
/// ([`chain_start`]).
fn read_entries(project: &Path, base: &str, head: &str) -> Result<(String, Vec<Entry>)> {
    let range = format!("{base}..{head}");
    let log = check::git_text(
        project,
        &[
            "log",
            "--first-parent",
            "--reverse",
            "--format=%H%x1f%P%x1f%ct%x1f%s%x1e",
            &range,
        ],
    )?;
    let mut entries = Vec::new();
    for record in log.split('\u{1e}') {
        let record = record.trim_start_matches('\n');
        if record.trim().is_empty() {
            continue;
        }
        let mut fields = record.splitn(4, '\u{1f}');
        let (Some(sha), Some(parents), Some(time), Some(subject)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err("git log answered a record this command cannot read".to_string());
        };
        entries.push(Entry {
            sha: sha.to_string(),
            parents: parents.split_whitespace().map(str::to_string).collect(),
            time: time.trim().parse::<u64>().ok(),
            subject: subject.to_string(),
        });
    }
    if entries.is_empty() {
        return Err(format!(
            "no first-parent commit between {} and {}: --base has to be an ancestor of --head",
            &base[..12],
            &head[..12]
        ));
    }
    let chain: Vec<(&str, Option<&str>)> = entries
        .iter()
        .map(|e| (e.sha.as_str(), e.parents.first().map(String::as_str)))
        .collect();
    let is_ancestor = |ancestor: &str, of: &str| {
        check::git_text(project, &["merge-base", "--is-ancestor", ancestor, of]).is_ok()
    };
    let start = chain_start(base, &chain, is_ancestor)?.to_string();
    Ok((start, entries))
}

fn sql(e: rusqlite::Error) -> String {
    format!("the ledger could not be read: {e}")
}

/// The `card.landed` rows whose head is a commit of the range, by head and card (the newest row
/// of a card and head wins).
fn read_landed(
    conn: &Connection,
    in_range: &HashSet<&str>,
) -> Result<HashMap<String, BTreeMap<i64, Landed>>> {
    let mut st = conn
        .prepare(
            "SELECT actor, card_id, json_extract(payload, '$.head'), \
                    json_extract(payload, '$.verdict.event'), \
                    json_extract(payload, '$.verdict.reviewer'), \
                    json_extract(payload, '$.verdict.tier'), \
                    json_extract(payload, '$.verdict.via') \
             FROM event WHERE kind = 'card.landed' AND card_id IS NOT NULL \
               AND json_type(payload, '$.head') = 'text' ORDER BY event_id",
        )
        .map_err(sql)?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3).unwrap_or(None),
                r.get::<_, Option<String>>(4).unwrap_or(None),
                r.get::<_, Option<i64>>(5).unwrap_or(None),
                r.get::<_, Option<String>>(6).unwrap_or(None),
            ))
        })
        .map_err(sql)?;
    let mut by_head: HashMap<String, BTreeMap<i64, Landed>> = HashMap::new();
    for row in rows {
        let (lander, card, head, relied, reviewer, tier, via) = row.map_err(sql)?;
        if in_range.contains(head.as_str()) {
            let receipt_verdict = reviewer
                .filter(|_| via.as_deref() == Some("receipt"))
                .zip(tier);
            by_head.entry(head).or_default().insert(
                card,
                Landed {
                    relied,
                    receipt_verdict,
                    lander,
                },
            );
        }
    }
    Ok(by_head)
}

/// The tip each landing started from, by card and head (the newest `card.land_started` row wins).
fn read_started(conn: &Connection) -> Result<HashMap<(i64, String), String>> {
    let mut st = conn
        .prepare(
            "SELECT card_id, json_extract(payload, '$.head'), json_extract(payload, '$.tip') \
             FROM event WHERE kind = 'card.land_started' AND card_id IS NOT NULL \
               AND json_type(payload, '$.head') = 'text' AND json_type(payload, '$.tip') = 'text' \
             ORDER BY event_id",
        )
        .map_err(sql)?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(sql)?;
    let mut started = HashMap::new();
    for row in rows {
        let (card, head, tip) = row.map_err(sql)?;
        started.insert((card, head), tip);
    }
    Ok(started)
}

/// The source `card release-finish` writes into its `card.synced` rows
/// (`src/card/land/release_finish.rs`, `SOURCE`).
const RECORD_SOURCE: &str = "origin/main";

/// The merge commits the ledger's `card.synced` rows of source `origin/main` name (REQ-2).
fn read_recorded_merges(conn: &Connection) -> Result<HashSet<String>> {
    let mut st = conn
        .prepare(
            "SELECT json_extract(payload, '$.merge') FROM event \
             WHERE kind = ?1 AND card_id IS NULL \
               AND json_extract(payload, '$.from') = ?2 \
               AND json_type(payload, '$.merge') = 'text'",
        )
        .map_err(sql)?;
    let rows = st
        .query_map(
            rusqlite::params![crate::card::drift::SYNCED, RECORD_SOURCE],
            |r| r.get::<_, String>(0),
        )
        .map_err(sql)?;
    rows.map(|r| r.map_err(sql)).collect()
}

/// Whether `entry` is the record merge of `card release-finish` that the ledger recorded (REQ-2):
/// two parents, the first parent's tree, a second parent that is an ancestor of `base`, and a
/// `card.synced` row of `origin/main` for the commit. Any fact that cannot be read is no proof.
fn is_record_merge(project: &Path, recorded: &HashSet<String>, entry: &Entry, base: &str) -> bool {
    let [first, second] = entry.parents.as_slice() else {
        return false;
    };
    let tree = |rev: &str| {
        check::git_text(
            project,
            &["rev-parse", "--verify", &format!("{rev}^{{tree}}")],
        )
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
    };
    recorded.contains(&entry.sha)
        && tree(&entry.sha).is_some()
        && tree(&entry.sha) == tree(first)
        && check::git_text(project, &["merge-base", "--is-ancestor", second, base]).is_ok()
}

fn renderable(session: &str) -> bool {
    !session.is_empty() && session.bytes().all(|b| b.is_ascii_graphic())
}

/// Whether `head` is a head a landing of `entry` can have relied a verdict on: the landed commit
/// itself (a fast-forward), or the second parent of a two-parent commit that is a clean join.
fn relied_head_fits(project: &Path, entry: &Entry, head: &str) -> bool {
    head == entry.sha
        || (entry.parents.len() == 2
            && head == entry.parents[1]
            && check::is_clean_join(project, &entry.sha, &entry.parents[0], &entry.parents[1]))
}

/// The head the verdict of one card on one first-parent commit is read on. The head of the event
/// the landing row relied on counts only when [`relied_head_fits`]; otherwise, and when the row
/// names none, the verdict is read on the commit, else on the second parent of a clean join, and
/// last on the commit itself, so that [`check::judge`] answers `verdict_other_head` (fail closed).
fn verdict_head_of(
    project: &Path,
    entry: &Entry,
    events: &[workflow::VerdictEvent],
    row: &Landed,
) -> String {
    let second = entry.parents.get(1).filter(|_| entry.parents.len() == 2);
    row.relied
        .and_then(|id| events.iter().find(|e| e.event_id == id))
        .map(|e| e.head.clone())
        .filter(|head| relied_head_fits(project, entry, head))
        .or_else(|| {
            events
                .iter()
                .any(|e| e.head == entry.sha)
                .then(|| entry.sha.clone())
        })
        .or_else(|| {
            let second = second?;
            let on_second = events.iter().any(|e| &e.head == second);
            (on_second && check::is_clean_join(project, &entry.sha, &entry.parents[0], second))
                .then(|| second.clone())
        })
        .unwrap_or_else(|| entry.sha.clone())
}

/// Judges one card on one first-parent commit by the rules `card land` applies
/// ([`check::judge`], SPEC D-2). The verdict is read on the head [`verdict_head_of`] names;
/// `tip` is the commit the card's work was added to.
fn judge_card(
    project: &Path,
    conn: &Connection,
    entry: &Entry,
    card: i64,
    row: &Landed,
    tip: &str,
) -> Judged {
    // REQ-5 (SPEC-20261216-release-procedure-cleanup): a tier 0·1 landing whose own row
    // recorded the receipt verdict (`check-receipt`) carries its evidence in the ledger —
    // `check::judge`'s receipt route would demand a worktree at the landed head, which the
    // worktree cleanup removes after a landing. REQ-9: the recorded receipt verdict never
    // stands in for a tier 2 landing, and REQ-8 keeps every other landing on the old path.
    if let Some((reviewer, tier)) = &row.receipt_verdict {
        if (0..=1).contains(tier) {
            let authors = match check::authors_of(project, tip, &entry.sha) {
                Ok(authors) => authors,
                Err(why) => return none("check_unreadable", why),
            };
            let holders = match workflow::reservation_holders(conn, card) {
                Ok(holders) => holders,
                Err(e) => return none("check_unreadable", e.to_string()),
            };
            let mut excluded: Vec<String> = Vec::new();
            for session in authors.sessions.into_iter().chain(holders) {
                if !excluded.iter().any(|s| s.eq_ignore_ascii_case(&session)) {
                    excluded.push(session);
                }
            }
            if renderable(reviewer) && !excluded.is_empty() {
                return Judged::Pass(Draft {
                    card,
                    head: entry.sha.clone(),
                    tier: *tier as u8,
                    reviewer: reviewer.clone(),
                    excluded,
                    event: 0,
                });
            }
        }
    }
    let events = match workflow::verdict_events(conn, card) {
        Ok(events) => events,
        Err(e) => return none("check_unreadable", e.to_string()),
    };
    let verdict_head = verdict_head_of(project, entry, &events, row);
    let input = check::Input {
        project,
        conn,
        card_id: card,
        head: &entry.sha,
        verdict_head: &verdict_head,
        tip,
        on_tip: true,
        lander: Some(&row.lander),
    };
    match check::judge(&input) {
        Ok(check::Outcome::Relied(relied)) => {
            let authors = match check::authors_of(project, tip, &verdict_head) {
                Ok(authors) => authors,
                Err(why) => return none("check_unreadable", why),
            };
            let holders = match workflow::reservation_holders(conn, card) {
                Ok(holders) => holders,
                Err(e) => return none("check_unreadable", e.to_string()),
            };
            let mut excluded: Vec<String> = Vec::new();
            for session in authors.sessions.into_iter().chain(holders) {
                if !excluded.iter().any(|s| s.eq_ignore_ascii_case(&session)) {
                    excluded.push(session);
                }
            }
            if !renderable(&relied.reviewer) || excluded.iter().any(|s| !renderable(s)) {
                return none(
                    "session_id_unrenderable",
                    "a session id has a blank or a control character",
                );
            }
            Judged::Pass(Draft {
                card,
                head: verdict_head,
                tier: relied.tier,
                reviewer: relied.reviewer,
                excluded,
                event: relied.event,
            })
        }
        Ok(check::Outcome::Refused(refusal)) if refusal.code == "verdict_fail" => Judged::Fail {
            code: refusal.code.to_string(),
            detail: refusal.why,
        },
        Ok(check::Outcome::Refused(refusal)) => none(refusal.code, refusal.why),
        Err(why) => none("check_unreadable", why),
    }
}

fn intern(table: &mut Vec<String>, session: &str) -> usize {
    match table.iter().position(|s| s.eq_ignore_ascii_case(session)) {
        Some(i) => i,
        None => {
            table.push(session.to_string());
            table.len() - 1
        }
    }
}

fn card_names(cards: &[i64]) -> Vec<String> {
    cards.iter().map(|c| format!("C-{c}")).collect()
}

/// Builds the summary of `base..head` from the git history and the ledger (read only).
pub fn build(req: &Request) -> Result<Built> {
    let project = req.project;
    check_commit(project, "--base", req.base)?;
    check_commit(project, "--head", req.head)?;
    let (start, entries) = read_entries(project, req.base, req.head)?;
    let project_id = ledger::command::project_id_of(project)?;
    let read = ledger::open_read_only(req.home, &project_id).map_err(|e| match e {
        LedgerError::Absent => "ledger not found: register it first".to_string(),
        other => other.to_string(),
    })?;
    let conn = read.conn();
    let in_range: HashSet<&str> = entries.iter().map(|e| e.sha.as_str()).collect();
    let by_head = read_landed(conn, &in_range)?;
    let started = read_started(conn)?;
    let index: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (e.sha.as_str(), i))
        .collect();
    // The commit the landing at line `at` started from, when that is the chain's start or an earlier
    // line of the range: the one place a tip counts (SPEC D-7).
    let start_of = |card: i64, at: usize| -> Option<isize> {
        let tip = started.get(&(card, entries[at].sha.clone()))?;
        if *tip == start {
            return Some(-1);
        }
        index
            .get(tip.as_str())
            .filter(|&&i| i < at)
            .map(|&i| i as isize)
    };
    // A commit between the tip a landing started from and its head, with no landing of its own,
    // belongs to that landing (a fast-forwarded lane); the nearest later landing takes it. Only a
    // fast-forward absorbs: the audited head of a merge onto a moved tip is not the landed
    // commit, so the commits under it were not audited with it.
    let mut absorbed: Vec<Option<usize>> = vec![None; entries.len()];
    for (at, entry) in entries.iter().enumerate() {
        let Some(rows) = by_head.get(&entry.sha) else {
            continue;
        };
        for (&card, row) in rows {
            let Some(from) = start_of(card, at) else {
                continue;
            };
            let Ok(events) = workflow::verdict_events(conn, card) else {
                continue;
            };
            if verdict_head_of(project, entry, &events, row) != entry.sha {
                continue;
            }
            for k in (from + 1) as usize..at {
                if absorbed[k].is_none() && !by_head.contains_key(&entries[k].sha) {
                    absorbed[k] = Some(at);
                }
            }
        }
    }
    let mut sessions: Vec<String> = Vec::new();
    let mut lines = Vec::with_capacity(entries.len());
    let mut missing = Vec::new();
    let mut counts = [0usize; 4];
    let mut rec = 0usize;
    let recorded = read_recorded_merges(conn)?;
    for (at, entry) in entries.iter().enumerate() {
        let parent = entry.parents[0][..12].to_string();
        let title = clean_title(&entry.subject);
        let kind = if let Some(target) = absorbed[at] {
            counts[1] += 1;
            Kind::Abs {
                target: entries[target].sha[..12].to_string(),
            }
        } else if let Some(rows) = by_head.get(&entry.sha) {
            let mut judged: Vec<(i64, Judged)> = Vec::new();
            for (&card, row) in rows {
                let tip = match start_of(card, at) {
                    Some(-1) => start.clone(),
                    Some(i) => entries[i as usize].sha.clone(),
                    None => entry.parents[0].clone(),
                };
                judged.push((card, judge_card(project, conn, entry, card, row, &tip)));
            }
            let cards: Vec<i64> = judged.iter().map(|(c, _)| *c).collect();
            let reasons: Vec<Value> = judged
                .iter()
                .filter_map(|(card, j)| match j {
                    Judged::Pass(_) => None,
                    Judged::Fail { code, detail } | Judged::None { code, detail } => {
                        Some(json!({"card": format!("C-{card}"), "why": code, "detail": detail}))
                    }
                })
                .collect();
            let failed = judged.iter().find_map(|(_, j)| match j {
                Judged::Fail { code, .. } => Some(code.clone()),
                _ => None,
            });
            if let Some(why) = failed {
                counts[3] += 1;
                missing.push(json!({
                    "commit": entry.sha, "state": "FAIL", "cards": card_names(&cards),
                    "why": why, "reasons": reasons,
                }));
                without_verdict(entry.time, Some(why), cards, title)
            } else if !reasons.is_empty() {
                let kind = without_verdict(entry.time, None, cards.clone(), title);
                // A `PRE` line is a landing the first v4 does not ask a verdict for: it makes
                // the summary neither incomplete nor a `missing` entry (REQ-18).
                if !matches!(kind, Kind::Pre { .. }) {
                    counts[2] += 1;
                    missing.push(json!({
                        "commit": entry.sha, "state": "NONE", "cards": card_names(&cards),
                        "why": reasons[0]["why"], "reasons": reasons,
                    }));
                }
                kind
            } else {
                counts[0] += 1;
                let verdicts = judged
                    .into_iter()
                    .filter_map(|(_, j)| match j {
                        Judged::Pass(d) => Some(d),
                        _ => None,
                    })
                    .map(|d| Verdict {
                        card: d.card,
                        head: d.head[..12].to_string(),
                        tier: d.tier,
                        reviewer: intern(&mut sessions, &d.reviewer),
                        excluded: d
                            .excluded
                            .iter()
                            .map(|s| intern(&mut sessions, s))
                            .collect(),
                        event: d.event,
                    })
                    .collect();
                Kind::Pass(verdicts)
            }
        } else if is_record_merge(project, &recorded, entry, req.base) {
            // A record merge changes no file and the ledger recorded it: no verdict is asked.
            rec += 1;
            Kind::Rec {
                m: entry.parents[1][..12].to_string(),
            }
        } else {
            let kind = without_verdict(entry.time, None, Vec::new(), title);
            if !matches!(kind, Kind::Pre { .. }) {
                counts[2] += 1;
                missing.push(json!({
                    "commit": entry.sha, "state": "NONE", "cards": [],
                    "why": "no_landing_row", "reasons": [],
                }));
            }
            kind
        };
        lines.push(Line {
            sha: entry.sha.clone(),
            parent,
            kind,
        });
    }
    let summary = Summary {
        head: req.head.to_string(),
        base: req.base.to_string(),
        fork: (start != req.base).then(|| start.clone()),
        sessions,
        lines,
    };
    let (comments, set, digest) = plan_comments(&summary).map_err(|why| {
        format!(
            "the summary for {} landings cannot be posted: {why}",
            summary.lines.len()
        )
    })?;
    let pre = pre_count(&summary.lines);
    Ok(Built {
        project_id,
        digest,
        comments,
        set,
        summary,
        missing,
        counts,
        pre,
        rec,
    })
}

/// The comments of a range: the one comment it has always had while that fits the cap (REQ-1,
/// the same bytes, marker and digest), else parts (REQ-2). The digest of a single comment is the
/// digest of its bytes; the digest of a split plan is that of the JSON array of the comments'
/// bytes, markers included, so what a person approved is what is posted.
fn plan_comments(summary: &Summary) -> Result<(Vec<Planned>, Option<String>, String), String> {
    if let Ok(text) = comment(summary) {
        let digest = plan_digest(&text);
        let one = Planned {
            part: None,
            marker: marker(&summary.head),
            body: render(summary),
            text,
        };
        return Ok((vec![one], None, digest));
    }
    let mut parts: Vec<(Summary, PartInfo)> = split(summary)?;
    let set = set_id(&parts);
    for (_, info) in &mut parts {
        info.set = set.clone();
    }
    let mut comments = Vec::with_capacity(parts.len());
    for (part, info) in &parts {
        comments.push(Planned {
            part: Some(info.clone()),
            marker: part_marker(&part.head, &info.set, info.index, info.of),
            body: render_part(part, info),
            text: part_comment(part, info)?,
        });
    }
    let texts: Vec<&str> = comments.iter().map(|c| c.text.as_str()).collect();
    let digest = plan_digest(&serde_json::to_string(&texts).unwrap_or_default());
    Ok((comments, Some(set), digest))
}

/// The lines of `lines` with the session table of one part: sessions are numbered again from
/// `s1` in the order the part first uses them (the reviewer, then the excluded sessions), the
/// order [`build`] numbers a single summary in.
fn part_lines(whole: &Summary, lines: &[Line]) -> (Vec<String>, Vec<Line>) {
    let mut table: Vec<String> = Vec::new();
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let kind = match &line.kind {
            Kind::Pass(verdicts) => {
                let mut renumbered = Vec::with_capacity(verdicts.len());
                for v in verdicts {
                    let reviewer = intern(&mut table, &whole.sessions[v.reviewer]);
                    let mut excluded = Vec::with_capacity(v.excluded.len());
                    for &i in &v.excluded {
                        excluded.push(intern(&mut table, &whole.sessions[i]));
                    }
                    renumbered.push(Verdict {
                        reviewer,
                        excluded,
                        ..v.clone()
                    });
                }
                Kind::Pass(renumbered)
            }
            other => other.clone(),
        };
        out.push(Line {
            sha: line.sha.clone(),
            parent: line.parent.clone(),
            kind,
        });
    }
    (table, out)
}

/// Splits a range that does not fit one comment into parts (SPEC Design "Splitting"): each part
/// takes the oldest lines that fit, a cut after line `i` is allowed only when no `ABS` line up to
/// `i` points past `i`, and a part fits when its text, written as `part=99/99` with CRLF counted,
/// is at most [`MAX_COMMENT_BYTES`]. The result is the same for the same input. A range with a
/// block that cannot be cut and does not fit, or that needs more than [`MAX_PARTS`] parts, is
/// refused (REQ-4). The set id of the returned infos is not filled in yet.
fn split(whole: &Summary) -> Result<Vec<(Summary, PartInfo)>, String> {
    let n = whole.lines.len();
    // `reach[i]`: the furthest line an `ABS` line up to `i` points at (`i` itself when none does).
    let mut reach: Vec<usize> = Vec::with_capacity(n);
    let mut furthest = 0usize;
    for (i, line) in whole.lines.iter().enumerate() {
        furthest = furthest.max(i);
        if let Kind::Abs { target } = &line.kind {
            if let Some(at) = whole.lines[i + 1..]
                .iter()
                .position(|l| l.sha[..12] == *target)
            {
                furthest = furthest.max(i + 1 + at);
            }
        }
        reach.push(furthest);
    }
    let allowed = |end: usize| end == n || reach[end - 1] < end;
    let draft = |start: usize, end: usize| -> (Summary, PartInfo) {
        let (sessions, lines) = part_lines(whole, &whole.lines[start..end]);
        let from = if start == 0 {
            whole.start().to_string()
        } else {
            whole.lines[start - 1].sha.clone()
        };
        (
            Summary {
                head: whole.head.clone(),
                base: whole.base.clone(),
                fork: whole.fork.clone(),
                sessions,
                lines,
            },
            PartInfo {
                index: MAX_PARTS,
                of: MAX_PARTS,
                set: "0".repeat(64),
                from,
                to: whole.lines[end - 1].sha.clone(),
            },
        )
    };
    let fits = |start: usize, end: usize| {
        let (part, info) = draft(start, end);
        part_comment(&part, &info).is_ok()
    };
    let mut cuts: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    while start < n {
        if !fits(start, start + 1) {
            return Err(format!(
                "no split keeps every part within the {MAX_COMMENT_BYTES} byte cap: landing {} \
                 alone does not fit",
                start + 1
            ));
        }
        // The largest end that fits (the fit only gets worse as the part grows): double the
        // stride until a part does not fit, then halve between the two.
        let (mut low, mut high) = (start + 1, n);
        let mut stride = 1;
        while low < n {
            let probe = (low + stride).min(n);
            if fits(start, probe) {
                low = probe;
                stride *= 2;
            } else {
                high = probe - 1;
                break;
            }
        }
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            if fits(start, mid) {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        let Some(end) = (start + 1..=low).rev().find(|&end| allowed(end)) else {
            return Err(format!(
                "no split keeps every part within the {MAX_COMMENT_BYTES} byte cap: the lines \
                 from landing {} hold a block of absorbed commits that cannot be cut",
                start + 1
            ));
        };
        cuts.push((start, end));
        if cuts.len() > MAX_PARTS {
            return Err(format!(
                "no split keeps the set within {MAX_PARTS} parts of at most {MAX_COMMENT_BYTES} \
                 bytes"
            ));
        }
        start = end;
    }
    if cuts.len() < 2 {
        return Err(
            "a range that does not fit one comment has no split into 2 or more parts".into(),
        );
    }
    let of = cuts.len();
    Ok(cuts
        .iter()
        .enumerate()
        .map(|(i, &(start, end))| {
            let (part, mut info) = draft(start, end);
            info.index = i + 1;
            info.of = of;
            (part, info)
        })
        .collect())
}

/// The preview: the comment, its digest and the missing landings. Reads, sends nothing.
pub fn plan(req: &Request) -> Result<Value> {
    Ok(build(req)?.json(json!({
        "writes": false,
        "network": "none",
        "post": "release-audit-summary with --post --pr N --repo OWNER/REPO, this plan_digest and a \
                 --permission-reference, only after the user approves; a summary already on the \
                 pull request is not posted again",
    })))
}

/// The error text of an incomplete summary: how many landings and the first of them by name.
pub fn incomplete_error(plan: &Value) -> String {
    let missing = plan["missing"].as_array().cloned().unwrap_or_default();
    let names: Vec<String> = missing
        .iter()
        .take(10)
        .filter_map(|m| m["commit"].as_str())
        .map(|c| c.chars().take(12).collect())
        .collect();
    let more = if missing.len() > names.len() {
        format!(" and {} more", missing.len() - names.len())
    } else {
        String::new()
    };
    format!(
        "the summary is incomplete: {} landing(s) have no passing verdict ({}{more})",
        missing.len(),
        names.join(", ")
    )
}

/// What `--post` was given.
pub struct PostArgs<'a> {
    pub pr: Option<u64>,
    pub repo: Option<&'a str>,
    pub plan_digest: Option<&'a str>,
    pub permission_reference: Option<&'a str>,
    pub allow_incomplete: bool,
    pub require_complete: bool,
}

/// A summary that passed every check of `--post`: nothing has been sent yet.
pub struct Approved {
    target: SummaryTarget,
    /// The comments in order: one for a single summary, the parts of a set otherwise.
    posts: Vec<Post>,
    set: Option<String>,
    digest: String,
    project_id: String,
    landings: usize,
}

/// One comment of an approved plan.
struct Post {
    /// The part number; `None` for the single comment of a range.
    part: Option<usize>,
    body: String,
    marker: String,
}

/// Every refusal of `--post`, before anything is sent (REQ-9): a value that is missing, the plan
/// or the ledger that changed since the preview (the summary is built again and its digest is
/// compared), a summary over the cap, and an incomplete summary without `--allow-incomplete`.
pub fn approve(req: &Request, post: &PostArgs) -> Result<Approved> {
    let pr = post.pr.ok_or("--post needs --pr <number>")?;
    let repo = post.repo.ok_or("--post needs --repo OWNER/REPO")?;
    let digest = post
        .plan_digest
        .ok_or("--post needs --plan-digest <digest> from the preview")?;
    let reference = post
        .permission_reference
        .ok_or("permission reference required: --post needs --permission-reference <ref>")?;
    if !crate::contract::permission_reference_ok(reference) {
        return Err("permission reference required".to_string());
    }
    if pr == 0 {
        return Err("--pr is a pull request number, 1 or more".to_string());
    }
    let project = ProjectRef::parse(HostKind::Github, repo).map_err(|e| e.to_string())?;
    let built = build(req)?;
    if built.digest != digest {
        return Err(
            "stale or altered plan: the ledger, the range or the comment changed since the \
             preview; nothing was posted"
                .to_string(),
        );
    }
    if !built.complete() {
        let why = incomplete_error(&built.json(json!({})));
        if post.require_complete {
            return Err(why);
        }
        if !post.allow_incomplete {
            return Err(format!(
                "{why}; nothing was posted (--allow-incomplete posts it anyway)"
            ));
        }
    }
    Ok(Approved {
        target: SummaryTarget {
            project,
            number: pr,
        },
        posts: built
            .comments
            .iter()
            .map(|c| Post {
                part: c.part.as_ref().map(|p| p.index),
                body: c.body.clone(),
                marker: c.marker.clone(),
            })
            .collect(),
        set: built.set.clone(),
        digest: built.digest,
        project_id: built.project_id,
        landings: built.summary.lines.len(),
    })
}

/// Posts an approved summary through the connector, one comment at a time in part order: a
/// member's comment with the marker (or one by the token's own account) already on the pull
/// request means that comment is not posted again, so a second run sends only the parts that are
/// missing (REQ-6). The first part that cannot be posted ends the run with an error that names the
/// parts posted, the parts already present and the parts not sent (REQ-8).
pub fn apply(approved: &Approved, connector: &dyn HostConnector) -> Result<Value> {
    if connector.host() != approved.target.project.host() {
        return Err("the connector is for another host than the target".to_string());
    }
    let mut done: Vec<(Option<usize>, &str, u64)> = Vec::new();
    for (at, post) in approved.posts.iter().enumerate() {
        let outcome = connector
            .post_summary(&approved.target, &post.body, &post.marker)
            .map_err(|e| e.to_string());
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(why) if post.part.is_none() => return Err(why),
            Err(why) => {
                let named = |state: &str| -> String {
                    let list: Vec<String> = done
                        .iter()
                        .filter(|(_, s, _)| *s == state)
                        .filter_map(|(part, _, _)| part.map(|p| p.to_string()))
                        .collect();
                    if list.is_empty() {
                        "none".to_string()
                    } else {
                        list.join(", ")
                    }
                };
                let unsent: Vec<String> = approved.posts[at..]
                    .iter()
                    .filter_map(|p| p.part.map(|n| n.to_string()))
                    .collect();
                return Err(format!(
                    "part {} of {} could not be posted: {why}; posted: {}; already present: {}; \
                     not sent: {}",
                    post.part.unwrap_or(0),
                    approved.posts.len(),
                    named("posted"),
                    named("already_posted"),
                    unsent.join(", ")
                ));
            }
        };
        let (state, comment_id) = match outcome {
            SummaryOutcome::Posted { comment_id } => ("posted", comment_id),
            SummaryOutcome::AlreadyPosted { comment_id } => ("already_posted", comment_id),
        };
        done.push((post.part, state, comment_id));
    }
    let any_posted = done.iter().any(|(_, state, _)| *state == "posted");
    let state = if any_posted {
        "posted"
    } else {
        "already_posted"
    };
    let mut out = json!({
        "action": "release-audit-summary",
        "project_id": approved.project_id,
        "state": state,
        "plan_digest": approved.digest,
        "landings": approved.landings,
        "writes": any_posted,
    });
    match (approved.posts.as_slice(), done.as_slice()) {
        ([post], [(_, _, comment_id)]) if approved.set.is_none() => {
            out["comment_id"] = json!(comment_id);
            out["marker"] = json!(post.marker);
        }
        _ => {
            out["set"] = json!(approved.set);
            out["parts"] = Value::Array(
                done.iter()
                    .map(|(part, state, comment_id)| {
                        json!({"part": part, "state": state, "comment_id": comment_id})
                    })
                    .collect(),
            );
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(n: u64) -> String {
        // The number leads, so the twelve digits that name a commit differ from commit to commit.
        format!("{n:012x}{}", "f".repeat(28))
    }

    fn twelve(n: u64) -> String {
        sha(n)[..12].to_string()
    }

    const S_REVIEW: &str = "cccccccc-0000-4000-8000-00000000000c:0123456789ab";
    const S_AUTHOR: &str = "aaaaaaaa-0000-4000-8000-00000000000a:0123456789ab";
    const S_LEGACY: &str = "bbbbbbbb-0000-4000-8000-00000000000b";

    /// base = sha(0); lines sha(1)..sha(5); head = sha(5).
    fn sample() -> Summary {
        let line = |n: u64, kind: Kind| Line {
            sha: sha(n),
            parent: twelve(n - 1),
            kind,
        };
        Summary {
            head: sha(5),
            base: sha(0),
            fork: None,
            sessions: vec![S_REVIEW.into(), S_AUTHOR.into(), S_LEGACY.into()],
            lines: vec![
                line(1, Kind::Abs { target: twelve(3) }),
                line(2, Kind::Abs { target: twelve(3) }),
                line(
                    3,
                    Kind::Pass(vec![
                        Verdict {
                            card: 12,
                            head: twelve(30),
                            tier: 2,
                            reviewer: 0,
                            excluded: vec![1, 2],
                            event: 77,
                        },
                        Verdict {
                            card: 13,
                            head: twelve(31),
                            tier: 0,
                            reviewer: 0,
                            excluded: vec![1],
                            event: 78,
                        },
                    ]),
                ),
                line(
                    4,
                    Kind::None {
                        cards: vec![],
                        title: "a direct commit".into(),
                    },
                ),
                line(
                    5,
                    Kind::Fail {
                        why: "verdict_fail".into(),
                        cards: vec![7, 9],
                        title: "fix | the pipe".into(),
                    },
                ),
            ],
        }
    }

    #[test]
    fn render_and_parse_round_trip() {
        let summary = sample();
        let body = render(&summary);
        assert_eq!(parse(&body), Ok(summary.clone()), "{body}");
        // The posted bytes carry the marker and a blank line; GitHub may hand back CRLF.
        let posted = comment(&summary).expect("a small summary is under the cap");
        assert_eq!(parse(&posted), Ok(summary.clone()), "{posted}");
        assert_eq!(parse(&posted.replace('\n', "\r\n")), Ok(summary));
        // The text is the one the connector would post for this body.
        assert_eq!(posted, summary_comment_body(&body, &marker(&sha(5))));
        assert!(posted.ends_with(&marker(&sha(5))), "{posted}");
    }

    #[test]
    fn the_first_line_never_starts_like_an_audit_verdict() {
        let body = render(&sample());
        let first = body.lines().next().unwrap();
        assert!(first.starts_with("RELEASE-AUDIT-SUMMARY head="), "{first}");
        assert!(!first.starts_with("AUDIT #"), "{first}");
        assert_eq!(crate::comment_authority::control_kind(first), None);
        assert!(!crate::comment_authority::looks_like_control_line(first));
    }

    /// The good body with one line replaced, or one line removed (`None`).
    fn with_line(prefix: &str, replace: Option<&str>) -> String {
        let body = render(&sample());
        let mut out = Vec::new();
        for l in body.lines() {
            if l.starts_with(prefix) {
                if let Some(r) = replace {
                    out.push(r.to_string());
                }
            } else {
                out.push(l.to_string());
            }
        }
        out.join("\n")
    }

    #[test]
    fn a_broken_comment_is_refused() {
        let good = render(&sample());
        assert!(parse(&good).is_ok());
        let l3 = format!("L {} p={}", sha(3), twelve(2));
        let cases: Vec<(&str, String)> = vec![
            ("empty", String::new()),
            (
                "another header",
                good.replacen(HEADER, "RELEASE-SUMMARY", 1),
            ),
            (
                "a count too high",
                good.replacen("landings=5", "landings=6", 1),
            ),
            (
                "a count too low",
                good.replacen("landings=5", "landings=4", 1),
            ),
            ("a zero count", good.replacen("landings=5", "landings=0", 1)),
            (
                "a signed count",
                good.replacen("landings=5", "landings=+5", 1),
            ),
            ("a short head", good.replacen(&sha(5), &twelve(5), 1)),
            (
                "an upper-case base",
                good.replacen(&sha(0), &sha(0).replace('0', "A"), 1),
            ),
            (
                "a head that is not the last line",
                good.replacen(&format!("head={}", sha(5)), &format!("head={}", sha(4)), 1),
            ),
            ("an unknown line", format!("{good}\nX something")),
            (
                "a blank line inside",
                good.replacen("\nS s2", "\n\nS s2", 1),
            ),
            ("a space too many", good.replacen("S s1 ", "S s1  ", 1)),
            (
                "a session table that skips s1",
                good.replacen("S s1 ", "S s2 ", 1),
            ),
            ("a session twice", good.replacen(S_AUTHOR, S_REVIEW, 1)),
            (
                "a session id with a space",
                good.replacen(S_LEGACY, "bbbb bbbb", 1),
            ),
            (
                "a gap in the chain",
                with_line(
                    &l3,
                    Some(&format!("L {} p={} ABS {}", sha(3), twelve(9), twelve(3))),
                ),
            ),
            (
                "a repeated commit",
                good.replacen(&format!("L {}", sha(2)), &format!("L {}", sha(1)), 1),
            ),
            (
                "the first line does not start at the base",
                good.replacen(&format!("p={}", twelve(0)), &format!("p={}", twelve(9)), 1),
            ),
            ("a missing last line", {
                let l5 = format!("L {} ", sha(5));
                with_line(&l5, None)
            }),
            ("a missing first line", {
                let l1 = format!("L {} ", sha(1));
                with_line(&l1, None)
            }),
            (
                "an ABS that points at an earlier line",
                good.replacen(
                    &format!("ABS {}", twelve(3)),
                    &format!("ABS {}", twelve(1)),
                    1,
                ),
            ),
            (
                "an ABS that points nowhere",
                good.replacen(
                    &format!("ABS {}", twelve(3)),
                    &format!("ABS {}", twelve(99)),
                    1,
                ),
            ),
            (
                "an ABS that points at an ABS",
                good.replacen(
                    &format!("ABS {}", twelve(3)),
                    &format!("ABS {}", twelve(2)),
                    1,
                ),
            ),
            (
                "a PASS with no verdict",
                with_line(
                    &format!("L {} ", sha(3)),
                    Some(&format!("L {} p={} PASS", sha(3), twelve(2))),
                ),
            ),
            (
                "a verdict with an undefined session",
                good.replacen(":s1:", ":s9:", 1),
            ),
            (
                "a verdict with session s0",
                good.replacen(":s1:", ":s0:", 1),
            ),
            (
                "a verdict with tier 3",
                good.replacen(":2:s1:", ":3:s1:", 1),
            ),
            (
                "a verdict with a short head",
                good.replacen(&twelve(30), &twelve(30)[..11], 1),
            ),
            (
                "a verdict with a card of zero",
                good.replacen("v=12:", "v=0:", 1),
            ),
            (
                "a verdict with a missing field",
                good.replacen(":77", "", 1),
            ),
            (
                "a NONE with no title",
                good.replacen(" | a direct commit", "", 1),
            ),
            (
                "a NONE with a bad card list",
                good.replacen("c=- |", "c=1,,2 |", 1),
            ),
            (
                "a FAIL with no reason",
                good.replacen("why=verdict_fail ", "", 1),
            ),
            (
                "a FAIL reason with a capital",
                good.replacen("why=verdict_fail", "why=Verdict", 1),
            ),
            (
                "a title over 40 bytes",
                good.replacen("a direct commit", &"x".repeat(41), 1),
            ),
            (
                "a marker for another head",
                format!("{good}\n\n{}", marker(&sha(4))),
            ),
            (
                "text after the marker",
                format!("{good}\n\n{}\nmore", marker(&sha(5))),
            ),
            (
                "a marker with no blank line before it",
                format!("{good}\n{}", marker(&sha(5))),
            ),
            (
                "a second marker",
                format!("{good}\n\n{}\n\n{}", marker(&sha(5)), marker(&sha(5))),
            ),
        ];
        for (what, text) in cases {
            let answer = parse(&text);
            assert!(answer.is_err(), "{what} was read: {text}");
        }
    }

    #[test]
    fn a_comment_over_the_cap_is_not_read() {
        let good = render(&sample());
        let padded = format!("{good}\n{}", "x".repeat(MAX_COMMENT_BYTES));
        assert!(parse(&padded).is_err());
    }

    #[test]
    fn an_empty_exclusion_list_is_read_and_not_counted() {
        let good = render(&sample());
        let none = good.replacen(":s2.s3:", ":-:", 1);
        let summary = parse(&none).expect("`-` is the spelling of an empty list");
        let Kind::Pass(v) = &summary.lines[2].kind else {
            panic!("line 3 is a PASS");
        };
        assert!(v[0].excluded.is_empty());
        assert!(!v[0].counts(&summary), "an empty list never counts");
        assert!(v[1].counts(&summary), "the other verdict is unchanged");
    }

    #[test]
    fn a_reviewer_among_the_excluded_is_not_counted_even_as_a_bare_id() {
        let mut summary = sample();
        let Kind::Pass(v) = &mut summary.lines[2].kind else {
            panic!("line 3 is a PASS");
        };
        // The author is the reviewer: the same full id.
        v[0].excluded = vec![0, 1];
        let v0 = v[0].clone();
        assert!(!v0.counts(&summary));
        // The excluded session is the bare id of the reviewer's session: a legacy author id
        // matches every value of that session, so the reviewer is not independent.
        summary.sessions[2] = "cccccccc-0000-4000-8000-00000000000c".into();
        let Kind::Pass(v) = &mut summary.lines[2].kind else {
            panic!("line 3 is a PASS");
        };
        v[0].excluded = vec![2];
        let v0 = v[0].clone();
        assert!(!v0.counts(&summary), "a bare id stands for the full one");
        // A different session counts.
        let Kind::Pass(v) = &mut summary.lines[2].kind else {
            panic!("line 3 is a PASS");
        };
        v[0].excluded = vec![1];
        let v0 = v[0].clone();
        assert!(v0.counts(&summary));
    }

    #[test]
    fn the_cap_holds_at_its_edge() {
        assert_eq!(check_size(0), Ok(()));
        assert_eq!(check_size(MAX_COMMENT_BYTES), Ok(()));
        let over = check_size(MAX_COMMENT_BYTES + 1).expect_err("one byte over is refused");
        assert!(over.contains("60000"), "{over}");
        assert!(over.contains("not cut") || over.contains("refus"), "{over}");
    }

    /// `n` lines of direct commits, a chain from sha(0).
    fn many(n: u64) -> Summary {
        let lines = (1..=n)
            .map(|i| Line {
                sha: sha(i),
                parent: twelve(i - 1),
                kind: Kind::None {
                    cards: vec![],
                    title: "a title of exactly forty bytes, no more".into(),
                },
            })
            .collect();
        Summary {
            head: sha(n),
            base: sha(0),
            fork: None,
            sessions: vec![],
            lines,
        }
    }

    #[test]
    fn a_summary_over_the_cap_is_refused_at_the_edge_and_never_cut() {
        // Find the largest summary whose posted comment fits.
        let mut fits = 1;
        while comment(&many(fits + 1)).is_ok() {
            fits += 1;
        }
        let ok = comment(&many(fits)).expect("N lines fit");
        assert!(ok.len() <= MAX_COMMENT_BYTES, "{}", ok.len());
        assert!(
            ok.len() + 100 > MAX_COMMENT_BYTES,
            "the edge is one line away: {}",
            ok.len()
        );
        // N lines read back whole: nothing was cut.
        assert_eq!(parse(&ok).unwrap().lines.len() as u64, fits);
        // N + 1 lines are refused with the cap named, and no partial text comes back.
        let refused = comment(&many(fits + 1)).expect_err("N + 1 lines are over the cap");
        assert!(refused.contains("60000"), "{refused}");
    }

    #[test]
    fn a_title_is_cleaned_cut_on_a_character_and_never_empty() {
        assert_eq!(clean_title("fix the parser"), "fix the parser");
        assert_eq!(clean_title(""), "-");
        assert_eq!(clean_title("   "), "-");
        // Exactly 40 bytes stays, 41 is cut to 40.
        let forty = "a".repeat(TITLE_MAX_BYTES);
        assert_eq!(clean_title(&forty), forty);
        assert_eq!(clean_title(&format!("{forty}b")), forty);
        // A Korean title is cut on a character boundary: 13 characters of 3 bytes are 39 bytes.
        let korean = "한".repeat(20);
        let cut = clean_title(&korean);
        assert!(cut.len() <= TITLE_MAX_BYTES, "{}", cut.len());
        assert_eq!(cut, "한".repeat(13));
        // Only the first line is a title.
        assert_eq!(clean_title("first\nsecond"), "first");
        // A title that could act as a control line is defused, a mention does not notify.
        assert!(clean_title("audit: PASS").starts_with("· "));
        assert!(!clean_title("ping @octocat").contains("@octocat"));
        // What it returns is what the grammar reads back.
        let mut summary = many(2);
        summary.lines[1].kind = Kind::None {
            cards: vec![4],
            title: clean_title("ping @octocat 한글 — done"),
        };
        assert_eq!(parse(&render(&summary)), Ok(summary));
    }

    #[test]
    fn the_digest_covers_the_posted_bytes() {
        let summary = sample();
        let posted = comment(&summary).unwrap();
        assert_eq!(plan_digest(&posted), crate::digest(posted.as_bytes()));
        let mut other = summary;
        other.lines[3].kind = Kind::None {
            cards: vec![],
            title: "another".into(),
        };
        assert_ne!(plan_digest(&comment(&other).unwrap()), plan_digest(&posted));
    }

    fn chain_line(n: u64, kind: Kind) -> Line {
        Line {
            sha: sha(n),
            parent: twelve(n - 1),
            kind,
        }
    }

    fn direct(n: u64) -> Line {
        chain_line(
            n,
            Kind::None {
                cards: vec![],
                title: format!("direct {n}"),
            },
        )
    }

    /// Two parts of the range base = sha(0), head = sha(5): lines 1 and 2, then 3 to 5; the set
    /// id is filled in.
    fn two_parts() -> Vec<(Summary, PartInfo)> {
        let part = |index: usize, from: u64, to: u64, lines: Vec<Line>| {
            (
                Summary {
                    head: sha(5),
                    base: sha(0),
                    fork: None,
                    sessions: vec![],
                    lines,
                },
                PartInfo {
                    index,
                    of: 2,
                    set: "0".repeat(64),
                    from: sha(from),
                    to: sha(to),
                },
            )
        };
        let mut parts = vec![
            part(1, 0, 2, vec![direct(1), direct(2)]),
            part(2, 2, 5, vec![direct(3), direct(4), direct(5)]),
        ];
        let set = set_id(&parts);
        for (_, info) in &mut parts {
            info.set = set.clone();
        }
        parts
    }

    #[test]
    fn part_render_and_parse_round_trip() {
        let parts = two_parts();
        for (summary, info) in &parts {
            let expected = Parsed {
                summary: summary.clone(),
                part: Some(info.clone()),
            };
            let body = render_part(summary, info);
            assert_eq!(parse_any(&body), Ok(expected.clone()), "{body}");
            let posted = part_comment(summary, info).expect("a small part is under the cap");
            assert_eq!(parse_any(&posted), Ok(expected.clone()), "{posted}");
            assert_eq!(parse_any(&posted.replace('\n', "\r\n")), Ok(expected));
            let marker = part_marker(&summary.head, &info.set, info.index, info.of);
            assert!(posted.ends_with(&marker), "{posted}");
            assert_eq!(posted, summary_comment_body(&body, &marker));
            // The reader of single summaries never takes a part for one.
            assert!(parse(&posted).is_err());
        }
        // A single comment reads through the same function with no part fields.
        let single = parse_any(&render(&sample())).expect("a single summary reads");
        assert_eq!(single.part, None);
        assert_eq!(single.summary, sample());
    }

    #[test]
    fn the_first_line_of_a_part_never_starts_like_an_audit_verdict() {
        let parts = two_parts();
        let body = render_part(&parts[0].0, &parts[0].1);
        let first = body.lines().next().unwrap();
        assert!(first.starts_with("RELEASE-AUDIT-SUMMARY head="), "{first}");
        assert!(first.contains(" part=1/2 set="), "{first}");
        assert!(!first.starts_with("AUDIT #"), "{first}");
        assert_eq!(crate::comment_authority::control_kind(first), None);
        assert!(!crate::comment_authority::looks_like_control_line(first));
    }

    #[test]
    fn a_part_marker_fits_the_connector_limit() {
        let set = "f".repeat(64);
        let longest = part_marker(&sha(5), &set, 99, 99);
        assert_eq!(longest.len(), 156);
        assert!(longest.len() <= crate::forge::connector::MARKER_MAX_BYTES);
        assert!(crate::forge::connector::check_marker(&longest).is_ok());
        // No marker of this family holds another: the connector finds one by substring.
        let single = marker(&sha(5));
        assert!(!longest.contains(&single) && !single.contains(&longest));
        for i in 1..=MAX_PARTS {
            for j in 1..=MAX_PARTS {
                if i != j {
                    let (a, b) = (
                        part_marker(&sha(5), &set, i, MAX_PARTS),
                        part_marker(&sha(5), &set, j, MAX_PARTS),
                    );
                    assert!(!a.contains(&b), "{a} holds {b}");
                }
            }
        }
    }

    #[test]
    fn the_set_id_changes_with_any_line_part_or_order() {
        let parts = two_parts();
        let id = set_id(&parts);
        assert_eq!(id.len(), 64);
        assert!(is_hex(&id, 64));
        assert_eq!(id, parts[0].1.set);
        let mut edited = parts.clone();
        edited[1].0.lines[0].kind = Kind::None {
            cards: vec![],
            title: "edited".into(),
        };
        assert_ne!(set_id(&edited), id);
        let swapped = vec![parts[1].clone(), parts[0].clone()];
        assert_ne!(set_id(&swapped), id);
        // The set field itself is not part of what is digested.
        let mut other = parts.clone();
        other[0].1.set = "9".repeat(64);
        assert_eq!(set_id(&other), id);
    }

    #[test]
    fn a_broken_part_is_refused() {
        let parts = two_parts();
        let first = render_part(&parts[0].0, &parts[0].1);
        let last = render_part(&parts[1].0, &parts[1].1);
        let set = parts[0].1.set.clone();
        assert!(parse_any(&first).is_ok() && parse_any(&last).is_ok());
        let from = |n: u64| format!("from={}", sha(n));
        let to = |n: u64| format!("to={}", sha(n));
        let cases: Vec<(&str, String)> = vec![
            (
                "part 1 not starting at the base",
                first.replacen(&from(0), &from(1), 1),
            ),
            (
                "the last part not ending at the head",
                last.replacen(&to(5), &to(4), 1),
            ),
            ("a gap before part 2", last.replacen(&from(2), &from(1), 1)),
            ("part 3 of 2", first.replacen("part=1/2", "part=3/2", 1)),
            (
                "a set of one part",
                first.replacen("part=1/2", "part=1/1", 1),
            ),
            (
                "a set of 100 parts",
                first.replacen("part=1/2", "part=1/100", 1),
            ),
            ("part 0", first.replacen("part=1/2", "part=0/2", 1)),
            ("a set that is no hex", first.replacen(&set, "xyz", 1)),
            ("no set", first.replacen(&format!(" set={set}"), "", 1)),
            ("no to", first.replacen(&format!(" {}", to(2)), "", 1)),
            (
                "a pre count of 0",
                first.replacen(" part=", " pre=0 part=", 1),
            ),
            (
                "a pre count without a PRE line",
                first.replacen(" part=", " pre=1 part=", 1),
            ),
            (
                "a count too high",
                first.replacen("landings=2", "landings=3", 1),
            ),
            (
                "a marker of another set",
                format!("{first}\n\n{}", part_marker(&sha(5), &"e".repeat(64), 1, 2)),
            ),
            (
                "a marker of another part",
                format!("{first}\n\n{}", part_marker(&sha(5), &set, 2, 2)),
            ),
            (
                "the marker of a single summary",
                format!("{first}\n\n{}", marker(&sha(5))),
            ),
            (
                "over the cap",
                format!("{first}\n{}", "x".repeat(MAX_COMMENT_BYTES)),
            ),
        ];
        for (what, text) in cases {
            assert!(parse_any(&text).is_err(), "{what} was read: {text}");
        }
        // A single summary with part fields stripped from a part is refused as a single one too.
        assert!(parse(&first).is_err());
    }

    #[test]
    fn a_part_is_measured_with_crlf_counted() {
        assert_eq!(crlf_len(""), 0);
        assert_eq!(crlf_len("a\nb\n"), 6);
        let part_of = |n: u64| {
            (
                many(n),
                PartInfo {
                    index: 1,
                    of: 2,
                    set: "a".repeat(64),
                    from: sha(0),
                    to: sha(n),
                },
            )
        };
        let mut fits = 1;
        loop {
            let (s, info) = part_of(fits + 1);
            if part_comment(&s, &info).is_err() {
                break;
            }
            fits += 1;
        }
        let (s, info) = part_of(fits + 1);
        let text = summary_comment_body(
            &render_part(&s, &info),
            &part_marker(&s.head, &info.set, 1, 2),
        );
        assert!(
            text.len() <= MAX_COMMENT_BYTES,
            "one more line still fits with LF ends: {}",
            text.len()
        );
        assert!(crlf_len(&text) > MAX_COMMENT_BYTES);
        let refused = part_comment(&s, &info).expect_err("over the cap with CRLF counted");
        assert!(
            refused.contains("60000") && refused.contains("CRLF"),
            "{refused}"
        );
    }

    /// The largest `n` for which `many(n)` still fits one comment.
    fn largest_single() -> u64 {
        let mut fits = 1;
        while comment(&many(fits + 1)).is_ok() {
            fits += 1;
        }
        fits
    }

    #[test]
    fn a_range_within_the_cap_keeps_the_single_comment_bytes() {
        let summary = sample();
        let (comments, set, digest) = plan_comments(&summary).expect("a small range plans");
        let text = comment(&summary).unwrap();
        assert_eq!(comments.len(), 1);
        assert_eq!(set, None);
        assert_eq!(comments[0].part, None);
        assert_eq!(comments[0].text, text);
        assert_eq!(comments[0].marker, marker(&summary.head));
        assert_eq!(comments[0].body, render(&summary));
        assert_eq!(digest, plan_digest(&text));
        // At the very edge of the cap the range is still one comment, with the same bytes.
        let edge = many(largest_single());
        let (comments, set, digest) = plan_comments(&edge).expect("the edge fits");
        assert_eq!((comments.len(), set), (1, None));
        let text = comment(&edge).unwrap();
        assert_eq!(comments[0].text, text);
        assert_eq!(digest, plan_digest(&text));
    }

    #[test]
    fn a_range_over_the_cap_splits_into_parts_that_hold_every_line_once() {
        let whole = many(largest_single() + 1);
        let (comments, set, digest) = plan_comments(&whole).expect("a range over the cap splits");
        let set = set.expect("a split has a set id");
        assert!(comments.len() >= 2, "{} comments", comments.len());
        let mut seen: Vec<String> = Vec::new();
        let mut parts: Vec<(Summary, PartInfo)> = Vec::new();
        let mut previous_to = whole.base.clone();
        for (i, c) in comments.iter().enumerate() {
            assert!(
                crlf_len(&c.text) <= MAX_COMMENT_BYTES,
                "part {} is {} bytes with CRLF counted",
                i + 1,
                crlf_len(&c.text)
            );
            let read = parse_any(&c.text).expect("a posted part reads");
            let info = read.part.clone().expect("a part comment");
            assert_eq!((info.index, info.of), (i + 1, comments.len()));
            assert_eq!(info.set, set);
            assert_eq!(info.from, previous_to, "the parts form one chain");
            previous_to = info.to.clone();
            assert_eq!(read.summary.head, whole.head);
            assert_eq!(read.summary.base, whole.base);
            seen.extend(read.summary.lines.iter().map(|l| l.sha.clone()));
            parts.push((read.summary, info));
        }
        assert_eq!(previous_to, whole.head);
        let expected: Vec<String> = whole.lines.iter().map(|l| l.sha.clone()).collect();
        assert_eq!(seen, expected, "every line once, in first-parent order");
        assert_eq!(set_id(&parts), set, "the gate computes the id it reads");
        let texts: Vec<&str> = comments.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(
            digest,
            plan_digest(&serde_json::to_string(&texts).unwrap()),
            "the digest covers every comment's bytes"
        );
        // The same input gives the same split.
        assert_eq!(plan_comments(&whole).unwrap().2, digest);
        // A part is full: the part before it plus the next line would not have fit.
        let (first, info) = &parts[0];
        let mut longer = first.clone();
        longer.lines.push(parts[1].0.lines[0].clone());
        // Measured the way the split measures: as `part=99/99`.
        let mut longer_info = info.clone();
        longer_info.index = MAX_PARTS;
        longer_info.of = MAX_PARTS;
        longer_info.to = parts[1].0.lines[0].sha.clone();
        assert!(
            part_comment(&longer, &longer_info).is_err(),
            "the first part leaves room for the next line"
        );
    }

    /// `n` PASS lines over three sessions, a chain from sha(0).
    fn many_pass(n: u64) -> Summary {
        let verdict = |i: u64| Verdict {
            card: i as i64,
            head: twelve(i + 1000),
            tier: 2,
            reviewer: (i % 3) as usize,
            excluded: vec![((i + 1) % 3) as usize],
            event: i as i64 + 1,
        };
        let lines = (1..=n)
            .map(|i| chain_line(i, Kind::Pass(vec![verdict(i)])))
            .collect();
        Summary {
            head: sha(n),
            base: sha(0),
            fork: None,
            sessions: vec![S_REVIEW.into(), S_AUTHOR.into(), S_LEGACY.into()],
            lines,
        }
    }

    #[test]
    fn a_split_numbers_the_sessions_of_each_part_from_s1() {
        let whole = many_pass(800);
        assert!(comment(&whole).is_err(), "800 PASS lines are over the cap");
        let (comments, _, _) = plan_comments(&whole).expect("a range over the cap splits");
        assert!(comments.len() >= 2);
        let mut at = 0usize;
        for c in &comments {
            let read = parse_any(&c.text).expect("a part reads");
            assert!(read.summary.sessions.len() <= 3);
            let Kind::Pass(first) = &read.summary.lines[0].kind else {
                panic!("a PASS line");
            };
            assert_eq!(first[0].reviewer, 0, "the first reviewer of a part is s1");
            for line in &read.summary.lines {
                let (Kind::Pass(got), Kind::Pass(want)) = (&line.kind, &whole.lines[at].kind)
                else {
                    panic!("a PASS line");
                };
                let name = |s: &Summary, i: usize| s.sessions[i].clone();
                assert_eq!(
                    name(&read.summary, got[0].reviewer),
                    name(&whole, want[0].reviewer)
                );
                let got_excluded: Vec<String> = got[0]
                    .excluded
                    .iter()
                    .map(|&i| name(&read.summary, i))
                    .collect();
                let want_excluded: Vec<String> =
                    want[0].excluded.iter().map(|&i| name(&whole, i)).collect();
                assert_eq!(got_excluded, want_excluded);
                assert_eq!(line.sha, whole.lines[at].sha);
                at += 1;
            }
        }
        assert_eq!(at, whole.lines.len());
    }

    #[test]
    fn a_split_never_separates_an_absorbed_line_from_its_target() {
        let fits = largest_single();
        // Forty absorbed lines around the point where the first part would end, all pointing at
        // the line after them (the lines are shorter than the others, so the part would reach
        // into the block).
        let (from, to) = (fits - 20, fits + 21);
        let mut whole = many(fits * 2);
        for i in from..to {
            whole.lines[(i - 1) as usize].kind = Kind::Abs { target: twelve(to) };
        }
        let (comments, _, _) = plan_comments(&whole).expect("a block that fits in a part splits");
        assert!(comments.len() >= 2);
        for c in &comments {
            // `parse_any` refuses an `ABS` line whose target is no later line of the same part.
            parse_any(&c.text).expect("every absorbed line sits with its target");
        }
        let abs = format!("ABS {}", twelve(to));
        let holders = comments.iter().filter(|c| c.text.contains(&abs)).count();
        assert_eq!(holders, 1, "one part holds the whole block");
    }

    #[test]
    fn a_block_that_cannot_be_cut_and_does_not_fit_is_refused() {
        let mut whole = many(900);
        for line in &mut whole.lines[..899] {
            line.kind = Kind::Abs {
                target: twelve(900),
            };
        }
        assert!(
            comment(&whole).is_err(),
            "900 absorbed lines are over the cap"
        );
        let why = plan_comments(&whole).expect_err("no split exists");
        assert!(why.contains("cannot be cut"), "{why}");
    }

    #[test]
    fn a_set_of_more_than_99_parts_is_refused() {
        let verdicts = |i: u64| -> Vec<Verdict> {
            (0..100)
                .map(|k| Verdict {
                    card: (i * 100 + k + 1) as i64,
                    head: twelve(7),
                    tier: 2,
                    reviewer: 0,
                    excluded: vec![1],
                    event: (i * 100 + k + 1) as i64,
                })
                .collect()
        };
        let lines = (1..=1600)
            .map(|i| chain_line(i, Kind::Pass(verdicts(i))))
            .collect();
        let whole = Summary {
            head: sha(1600),
            base: sha(0),
            fork: None,
            sessions: vec![S_REVIEW.into(), S_AUTHOR.into()],
            lines,
        };
        let why = plan_comments(&whole).expect_err("more than 99 parts are refused");
        assert!(why.contains("99 parts"), "{why}");
    }

    fn line_of(time: Option<u64>, failed: Option<&str>) -> Kind {
        without_verdict(
            time,
            failed.map(str::to_string),
            vec![5],
            "a commit".to_string(),
        )
    }

    #[test]
    fn a_commit_before_the_cutoff_without_a_verdict_is_a_pre_line() {
        for t in [0, 1_700_000_000, PRE_CUTOFF_UNIX - 1] {
            assert_eq!(
                line_of(Some(t), None),
                Kind::Pre {
                    t,
                    cards: vec![5],
                    title: "a commit".into()
                },
                "t={t}"
            );
        }
    }

    #[test]
    fn a_commit_at_or_after_the_cutoff_without_a_verdict_stays_none() {
        for t in [PRE_CUTOFF_UNIX, PRE_CUTOFF_UNIX + 1, u64::MAX] {
            assert_eq!(
                line_of(Some(t), None),
                Kind::None {
                    cards: vec![5],
                    title: "a commit".into()
                },
                "t={t}"
            );
        }
    }

    #[test]
    fn a_fail_before_the_cutoff_is_never_a_pre_line() {
        for time in [
            Some(0),
            Some(PRE_CUTOFF_UNIX - 1),
            Some(PRE_CUTOFF_UNIX),
            None,
        ] {
            let kind = line_of(time, Some("verdict_fail"));
            assert!(
                matches!(&kind, Kind::Fail { why, .. } if why == "verdict_fail"),
                "{time:?}: {kind:?}"
            );
        }
    }

    #[test]
    fn a_commit_with_an_unreadable_time_stays_none() {
        assert_eq!(
            line_of(None, None),
            Kind::None {
                cards: vec![5],
                title: "a commit".into()
            }
        );
    }

    #[test]
    fn the_pre_count_is_in_the_header_only_when_positive() {
        let none = sample();
        assert!(!render(&none).lines().next().unwrap().contains("pre="));
        let pre = |title: &str| Kind::Pre {
            t: PRE_CUTOFF_UNIX - 1,
            cards: vec![],
            title: title.into(),
        };
        let mut one = sample();
        one.lines[3].kind = pre("a direct commit");
        let body = render(&one);
        let first = body.lines().next().unwrap();
        assert!(first.ends_with(" landings=5 pre=1"), "{first}");
        assert!(body.contains(&format!(
            "PRE t={} c=- | a direct commit",
            PRE_CUTOFF_UNIX - 1
        )));
        assert_eq!(parse(&body), Ok(one.clone()));
        let mut two = one.clone();
        two.lines[0].kind = pre("another one");
        let body2 = render(&two);
        assert!(body2.lines().next().unwrap().ends_with(" landings=5 pre=2"));
        assert_eq!(parse(&body2), Ok(two));
        // The count has to match the lines, and 0 is never written.
        assert!(parse(&body.replacen("pre=1", "pre=2", 1)).is_err());
        assert!(parse(&body.replacen(" pre=1", "", 1)).is_err(), "no count");
        assert!(parse(&body.replacen("pre=1", "pre=0", 1)).is_err());
        let no_line = render(&none).replacen("landings=5", "landings=5 pre=1", 1);
        assert!(parse(&no_line).is_err(), "a count with no PRE line");
        assert!(parse(&body.replace("PRE t=", "PRE x=")).is_err());
        // A part carries the count of its own lines.
        let mut parts = two_parts();
        parts[1].0.lines[0].kind = pre("early");
        let set = set_id(&parts);
        for (_, info) in &mut parts {
            info.set = set.clone();
        }
        let text = render_part(&parts[1].0, &parts[1].1);
        assert!(text
            .lines()
            .next()
            .unwrap()
            .contains(" landings=3 pre=1 part=2/2 "));
        assert!(parse_any(&text).is_ok());
        assert!(parse_any(&text.replacen("pre=1", "pre=2", 1)).is_err());
    }

    /// SPEC-20261215-release-audit-fork-base AC-2 (REQ-2): a line that starts at a commit that is
    /// no ancestor of the base, a base that is no ancestor of the head, a root commit and a broken
    /// chain are all refused; the same entries with both ancestries read.
    #[test]
    fn a_chain_that_does_not_meet_the_base_is_refused() {
        let (base, fork, one, two) = (sha(9), sha(0), sha(1), sha(2));
        let entries = [
            (one.as_str(), Some(fork.as_str())),
            (two.as_str(), Some(one.as_str())),
        ];
        let yes = |_: &str, _: &str| true;
        assert_eq!(chain_start(&base, &entries, yes), Ok(fork.as_str()));
        let start_off = |a: &str, _: &str| a != fork;
        assert!(chain_start(&base, &entries, start_off).is_err());
        let base_off = |a: &str, _: &str| a != base;
        assert!(chain_start(&base, &entries, base_off).is_err());
        // A line that does start at the base asks for no ancestry.
        let no = |_: &str, _: &str| false;
        assert_eq!(chain_start(&fork, &entries, no), Ok(fork.as_str()));
        assert!(chain_start(&base, &[(one.as_str(), None)], yes).is_err());
        let broken = [
            (one.as_str(), Some(fork.as_str())),
            (two.as_str(), Some(base.as_str())),
        ];
        assert!(chain_start(&base, &broken, yes).is_err());
    }

    /// REQ-3, REQ-6: `fork=` follows `base=`, is never written equal to it, and part 1 of a set
    /// starts at the fork.
    #[test]
    fn the_fork_is_in_the_header_only_when_it_differs_from_the_base() {
        let mut s = sample();
        let plain = render(&s);
        assert!(!plain.contains("fork="));
        s.base = sha(7);
        s.fork = Some(sha(0));
        let text = render(&s);
        let want = format!(" base={} fork={} landings=5", sha(7), sha(0));
        assert!(text.lines().next().unwrap().ends_with(&want), "{text}");
        assert_eq!(parse(&text), Ok(s.clone()));
        // Its chain fits, so only the header rule refuses a fork that equals the base.
        let mut same = sample();
        same.fork = Some(same.base.clone());
        assert!(parse(&render(&same)).is_err());
        assert!(parse(&text.replacen(&format!(" fork={}", sha(0)), "", 1)).is_err());
    }

    /// `sample()` with its fourth line (a direct commit) read as a record merge.
    fn with_rec() -> Summary {
        let mut s = sample();
        s.lines[3].kind = Kind::Rec { m: twelve(0xabc) };
        s
    }

    /// SPEC-20261218-release-summary-record-merge REQ-1, REQ-8.
    #[test]
    fn a_rec_line_round_trips_byte_for_byte() {
        let summary = with_rec();
        let body = render(&summary);
        assert!(
            body.contains(&format!(
                "\nL {} p={} REC m={}\n",
                sha(4),
                twelve(3),
                twelve(0xabc)
            )),
            "{body}"
        );
        assert_eq!(parse(&body), Ok(summary.clone()), "{body}");
        assert_eq!(render(&parse(&body).unwrap()), body);
        let posted = comment(&summary).expect("a small summary is under the cap");
        assert_eq!(parse(&posted), Ok(summary.clone()), "{posted}");
        assert_eq!(parse(&posted.replace('\n', "\r\n")), Ok(summary));
    }

    /// REQ-1: a `REC` line is `REC m=<12 lowercase hex>` and nothing else.
    #[test]
    fn a_malformed_rec_line_is_refused() {
        let good = render(&with_rec());
        assert!(parse(&good).is_ok());
        let line = format!("L {} p={} REC m={}", sha(4), twelve(3), twelve(0xabc));
        assert!(good.contains(&line), "{good}");
        let cases = [
            ("no m=", format!("L {} p={} REC", sha(4), twelve(3))),
            (
                "an empty m=",
                format!("L {} p={} REC m=", sha(4), twelve(3)),
            ),
            (
                "a short m",
                format!(
                    "L {} p={} REC m={}",
                    sha(4),
                    twelve(3),
                    &twelve(0xabc)[..11]
                ),
            ),
            (
                "a long m",
                format!("L {} p={} REC m={}0", sha(4), twelve(3), twelve(0xabc)),
            ),
            (
                "an upper-case m",
                format!(
                    "L {} p={} REC m={}",
                    sha(4),
                    twelve(3),
                    twelve(0xabc).to_uppercase()
                ),
            ),
            ("a second marker word", format!("{line} REC")),
            ("a title after it", format!("{line} | a title")),
            (
                "another field name",
                format!("L {} p={} REC t={}", sha(4), twelve(3), twelve(0xabc)),
            ),
        ];
        for (what, bad) in cases {
            let text = good.replacen(&line, &bad, 1);
            assert!(parse(&text).is_err(), "{what} must be refused:\n{text}");
        }
    }

    /// REQ-8: a part set over lines that hold a `REC` line keeps the id the gate recomputes.
    #[test]
    fn a_split_over_a_rec_line_keeps_its_set_id() {
        let mut whole = many_pass(800);
        whole.lines[400].kind = Kind::Rec { m: twelve(0xabc) };
        assert!(comment(&whole).is_err(), "800 lines are over the cap");
        let (comments, set, _) = plan_comments(&whole).expect("a range over the cap splits");
        let set = set.expect("a split has a set id");
        let mut parts: Vec<(Summary, PartInfo)> = Vec::new();
        let mut seen_rec = false;
        for c in &comments {
            let read = parse_any(&c.text).expect("a posted part reads");
            seen_rec |= read
                .summary
                .lines
                .iter()
                .any(|l| l.kind == Kind::Rec { m: twelve(0xabc) });
            parts.push((read.summary, read.part.expect("a part comment")));
        }
        assert!(seen_rec, "the REC line is in a part");
        assert_eq!(set_id(&parts), set, "the gate computes the id it reads");
    }

    /// REQ-6: event 0 is the receipt mark of a tier 0 or 1 verdict; a tier 2 verdict has a
    /// verdict event.
    #[test]
    fn event_0_is_read_only_at_tier_0_or_1() {
        let good = render(&sample());
        let verdict_3 = format!("v=12:{}:2:s1:s2.s3:77", twelve(30));
        assert!(good.contains(&verdict_3), "{good}");
        let at = |tier: u8, event: u8| {
            good.replacen(
                &verdict_3,
                &format!("v=12:{}:{tier}:s1:s2.s3:{event}", twelve(30)),
                1,
            )
        };
        assert!(
            parse(&at(0, 0)).is_ok(),
            "tier 0 with event 0 is a receipt landing"
        );
        assert!(
            parse(&at(1, 0)).is_ok(),
            "tier 1 with event 0 is a receipt landing"
        );
        let err = parse(&at(2, 0)).expect_err("tier 2 with event 0 is refused");
        assert!(err.contains("tier 2"), "{err}");
        assert!(
            parse(&at(2, 5)).is_ok(),
            "tier 2 with a verdict event reads"
        );
    }
}
