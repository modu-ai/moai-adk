//! SPEC-20261124-ready-receipt-gate: a `LANE-READY-INTEGRATION` or `REPAIRED` note is kept only
//! when a worktree that has the note's head as its HEAD holds the PASS receipt of that head.
//!
//! The receipt is `summary.txt` in `target/check-affected-<head12>/` of that worktree: the one
//! `check-affected` summary line `moai check affected` answers, written by [`write_summary`]. The
//! gate is a check against going on without the run, not a security boundary: a person can write
//! the file by hand.

use super::land::check::git_text;
use std::fs;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The receipt file inside `target/check-affected-<head12>/`.
pub const SUMMARY_FILE: &str = "summary.txt";

/// What a note that hands a head back starts with, and the word it is called: `READY` needs its
/// space so that a longer word is no marker.
const MARKERS: [(&str, &str); 3] = [
    ("LANE-READY-INTEGRATION", "LANE-READY-INTEGRATION"),
    ("REPAIRED", "REPAIRED"),
    ("READY ", "READY"),
];

/// A receipt is one short line; a larger file is not one.
const MAX_RECEIPT_BYTES: u64 = 4096;

fn short(head: &str) -> &str {
    head.get(..12).unwrap_or(head)
}

fn is_head(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The hand-back marker a line starts with (SPEC-20261124-ready-receipt-followup REQ-1, REQ-2,
/// REQ-4): the one judge of the `card note` gate, `card inbox` and the status line. Whatever
/// follows the marker does not matter here; the gate then demands the exact shape. Blanks before
/// the marker are the caller's business: the gate and the inbox skip them, the status line does
/// not (its own rule, pinned by its tests).
pub fn marker_of_line(line: &str) -> Option<&'static str> {
    MARKERS
        .iter()
        .find(|(prefix, _)| line.starts_with(prefix))
        .map(|(_, word)| *word)
}

/// The head a hand-back note names: `Ok(None)` when its first line starts with no marker, the
/// head when the line reads `<marker> <card> head=<40 lowercase hex>` followed by the end of the
/// line or a space, and the refusal when it starts with a marker and reads otherwise.
pub fn marker_head(text: &str, card: &str) -> Result<Option<String>> {
    let first = text.lines().next().unwrap_or("");
    // Blanks before a marker do not hide it (`card inbox` counts such a line); the shape below is
    // read from the line as it is, so such a line is refused.
    let Some(marker) = marker_of_line(first.trim_start()) else {
        return Ok(None);
    };
    let shown: String = first.chars().take(120).collect();
    let wrong = || {
        Err(format!(
            "card note refused: a note that starts with `{marker}` must read \
             `{marker} {card} head=<40 lowercase hex>` for this card on its first line, not `{shown}`"
        ))
    };
    let Some(rest) = first.strip_prefix(marker).and_then(|r| r.strip_prefix(' ')) else {
        return wrong();
    };
    let Some((named, rest)) = rest.split_once(' ') else {
        return wrong();
    };
    let Some(rest) = rest.strip_prefix("head=") else {
        return wrong();
    };
    let Some(head) = rest.get(..40).filter(|h| is_head(h)) else {
        return wrong();
    };
    let after = &rest[40..];
    if named != card || !(after.is_empty() || after.starts_with(' ')) {
        return wrong();
    }
    Ok(Some(head.to_string()))
}

/// What a worktree's receipt folder says about a head.
#[derive(Debug, PartialEq, Eq)]
enum Receipt {
    /// A PASS summary line of the head; the base its range started from, as the line wrote it.
    Pass(String),
    /// Anything else, in words: `missing`, `result=FAIL`, `names another head`, and so on.
    Not(String),
}

fn not(why: impl Into<String>) -> Receipt {
    Receipt::Not(why.into())
}

/// The summary line `text` holds, as a receipt of `head`.
fn judge(text: &str, head: &str) -> Receipt {
    let line = text.strip_suffix('\n').unwrap_or(text);
    if line.contains('\n') {
        return not("not one line");
    }
    let words: Vec<&str> = line.split(' ').collect();
    if words.first() != Some(&"check-affected") {
        return not("not a check-affected summary line");
    }
    match words.iter().find_map(|w| w.strip_prefix("head=")) {
        Some(named) if named == short(head) => {}
        Some(named) => return not(format!("names another head ({named})")),
        None => return not("names no head"),
    }
    // A `--lane` run checked a part of what the head changed (SPEC-20261124-ready-receipt-followup).
    if words.contains(&"selection=lane") {
        return not(
            "a --lane run (selection=lane) checks only a part; run the bare `moai check affected`",
        );
    }
    let base = words.iter().find_map(|w| w.strip_prefix("base="));
    match result_of(&words) {
        Ok("PASS") => match base {
            Some(b) if (12..=40).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_hexdigit()) => {
                Receipt::Pass(b.to_string())
            }
            Some(b) => not(format!("names a base that is no commit id ({b})")),
            None => not("names no base"),
        },
        Ok(other) => not(format!("result={other}")),
        Err(why) => not(why),
    }
}

/// The one `result=` word of a summary line, wherever it stands: a reused result carries
/// `reused_of=` (and maybe `reuse_wait=`) after it. The verdict is one word, so a line with none or
/// with more than one has no verdict (C-818).
pub(crate) fn result_of<'a>(words: &[&'a str]) -> std::result::Result<&'a str, &'static str> {
    let mut found = words.iter().filter_map(|w| w.strip_prefix("result="));
    match (found.next(), found.next()) {
        (Some(word), None) => Ok(word),
        (None, _) => Err("has no result word"),
        (Some(_), Some(_)) => Err("has more than one result word"),
    }
}

/// The text of the receipt file at `path`, or what is wrong with it in words: it is a small regular
/// file of UTF-8 text.
fn receipt_text(path: &Path) -> std::result::Result<String, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err("missing".into()),
        Err(e) => return Err(format!("unreadable ({e})")),
    };
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    if meta.len() > MAX_RECEIPT_BYTES {
        return Err("larger than a receipt line".into());
    }
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|_| "not UTF-8 text".to_string()),
        Err(e) => Err(format!("unreadable ({e})")),
    }
}

fn read_receipt(project: &Path, path: &Path, head: &str) -> Receipt {
    match receipt_text(path) {
        Ok(text) => match judge(&text, head) {
            // A line that stands on an earlier docs-only run is recomputed, never believed
            // (SPEC-20261221-docs-only-receipt-reuse REQ-4, REQ-5).
            Receipt::Pass(base) => match path
                .parent()
                .map(|folder| super::ready_receipt_docs::verify_line(project, folder, &text, head))
            {
                Some(Err(why)) => not(why),
                _ => Receipt::Pass(base),
            },
            other => other,
        },
        Err(why) => not(why),
    }
}

/// The worktrees of `project`'s repository that have `head` as their HEAD, by `git worktree list
/// --porcelain`.
fn worktrees_at(project: &Path, head: &str) -> Result<Vec<PathBuf>> {
    let text = git_text(project, &["worktree", "list", "--porcelain"]).map_err(|e| {
        format!(
            "card note refused: cannot list the worktrees of {}: {e}",
            project.display()
        )
    })?;
    let mut found = Vec::new();
    for block in text.split("\n\n") {
        let path = block.lines().find_map(|l| l.strip_prefix("worktree "));
        let at = block.lines().find_map(|l| l.strip_prefix("HEAD "));
        if let (Some(path), Some(at)) = (path, at) {
            if at == head {
                found.push(PathBuf::from(path));
            }
        }
    }
    Ok(found)
}

/// The refusal of a hand-back note whose head has no PASS receipt, or `Ok` when one holds it.
/// `text` is the note; a note that starts with no marker is not judged.
pub fn check_note(project: &Path, card: &str, text: &str) -> Result<()> {
    check_note_warned(project, card, text).map(|_| ())
}

/// The warnings about a receipt line that continues an earlier run (SPEC-20261208-rerun-runs-
/// unrun-groups REQ-5, REQ-6), none when the line has no `rerun_of=` word. The warnings start in
/// observe: they never refuse a note (D-3).
///
/// - `rerun_unrun_missing`: the earlier summary's `test_not_run` names a test group that the
///   line's `rerun_unrun` word does not, so that group may have run in neither run.
/// - `rerun_earlier_unreadable`: the summary `rerun_of=` names is not a small regular file with
///   one `check-affected` line, so the groups cannot be compared.
pub fn rerun_warnings(line: &str) -> Vec<String> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let words: Vec<&str> = line.split(' ').collect();
    let Some(folder) = words.iter().find_map(|w| w.strip_prefix("rerun_of=")) else {
        return Vec::new();
    };
    let ran: Vec<&str> = words
        .iter()
        .find_map(|w| w.strip_prefix("rerun_unrun="))
        .map(|v| v.split('+').collect())
        .unwrap_or_default();
    let path = Path::new(folder).join(SUMMARY_FILE);
    let unreadable = |why: &str| {
        vec![format!(
            "rerun_earlier_unreadable: {} ({why})",
            path.display()
        )]
    };
    let text = match receipt_text(&path) {
        Ok(text) => text,
        Err(why) => return unreadable(&why),
    };
    let earlier = text.strip_suffix('\n').unwrap_or(&text);
    let earlier_words: Vec<&str> = earlier.split(' ').collect();
    if earlier.contains('\n') || earlier_words.first() != Some(&"check-affected") {
        return unreadable("not one check-affected summary line");
    }
    let Some(not_run) = earlier_words
        .iter()
        .find_map(|w| w.strip_prefix("test_not_run="))
    else {
        return Vec::new();
    };
    not_run
        .split('+')
        .filter(|group| !ran.contains(group))
        .map(|group| {
            format!(
                "rerun_unrun_missing: the earlier run {folder} never started the {group} test \
                 group and this receipt's rerun_unrun word does not name it"
            )
        })
        .collect()
}

/// [`check_note`], answering the observe-only warnings of the PASS receipt that held the note.
pub fn check_note_warned(project: &Path, card: &str, text: &str) -> Result<Vec<String>> {
    let Some(head) = marker_head(text, card)? else {
        return Ok(Vec::new());
    };
    let mut seen = Vec::new();
    let worktrees = worktrees_at(project, &head)?;
    for wt in &worktrees {
        let path = wt
            .join("target")
            .join(format!("check-affected-{}", short(&head)))
            .join(SUMMARY_FILE);
        match read_receipt(project, &path, &head) {
            // The range of the run began at a commit the head grew from.
            Receipt::Pass(base) => {
                if git_text(project, &["merge-base", "--is-ancestor", &base, &head]).is_ok() {
                    let warned = receipt_text(&path).map(|t| rerun_warnings(&t));
                    return Ok(warned.unwrap_or_default());
                }
                seen.push(format!(
                    "  - {}: base {base} is not an ancestor of the head (or not a commit of this repository)",
                    path.display()
                ));
            }
            Receipt::Not(why) => {
                seen.push(format!("  - {}: {why}", path.display()));
                // A FAIL names the failing tests that the base's recorded check lists too
                // (SPEC-20261206-dead-session-blockers REQ-7, REQ-8); the refusal stays as it is
                // (REQ-9).
                if why == "result=FAIL" {
                    seen.push(format!("  - {}", fail_diagnosis(project, &path)));
                }
            }
        }
    }
    if worktrees.is_empty() {
        seen.push(format!(
            "  - no worktree of {} has {head} as its HEAD (`git worktree list`)",
            project.display()
        ));
    }
    Err(format!(
        "card note refused: head {head} has no PASS check-affected receipt:\n{}\n\
         Run `moai check affected <base>..{head}` (bare, with every tracked file committed) in a \
         worktree that is at that head until it ends in `result=PASS`, then write the note again.",
        seen.join("\n")
    ))
}

/// The base-failure part of the refusal of a FAIL receipt (SPEC-20261206-dead-session-blockers
/// REQ-7, REQ-8): the base the summary line names, and the log folder the summary stands in.
fn fail_diagnosis(project: &Path, summary: &Path) -> String {
    let base = receipt_text(summary)
        .ok()
        .and_then(|text| {
            text.split_whitespace()
                .find_map(|word| word.strip_prefix("base=").map(str::to_string))
        })
        .unwrap_or_default();
    super::base_failures::diagnosis(project, &base, summary.parent().unwrap_or(summary))
}

/// The base a receipt line names when it is the summary of a full run of `head` that passed
/// whole (SPEC-20261206-batch-landing-reuse REQ-15, REQ-16): the line is a PASS of `head` (what
/// [`judge`] reads) and
/// - has no `selection=` word, so it is no `--card` or `--lane` run that checked a part;
/// - has no `reused_of=`, `rerun_of=` or `docs_receipt_of=` word, so no step stands on an earlier
///   run's result;
/// - has no `stopped_at=` word and every step word (`<key>=<exit code>`) is 0.
///
/// `Err` says in words which of these the line breaks.
pub fn full_run_base(text: &str, head: &str) -> Result<String> {
    passed_run_base(text, head, false)
}

/// [`full_run_base`], or with `part_ok` the same for the summary of a card-set run
/// (`selection=card`), which checks the part of the tree a range changes or names (SPEC-20261207-
/// lean-checks-auto-landing REQ-11). A `selection=lane` run is no receipt either way, and no run
/// that stopped, stands on an earlier result or has a failing step is one. The landing's receipt
/// route reads its card-set summary here, so the two readers cannot disagree about a line.
pub(crate) fn passed_run_base(text: &str, head: &str, part_ok: bool) -> Result<String> {
    // The words come first, so no change of what [`judge`] accepts (it reads a reused result as a
    // receipt once the result word may stand anywhere) can let such a line through.
    let line = text.strip_suffix('\n').unwrap_or(text);
    for word in line.split(' ') {
        if word.starts_with("selection=") && !(part_ok && word == "selection=card") {
            return Err(format!("a part run ({word}), not a full run"));
        }
        // A docs-only reuse ran no step: only the card route, which recomputes it
        // ([`super::ready_receipt_docs::verify_line`]), may stand on one.
        if word.starts_with("reused_of=")
            || word.starts_with("rerun_of=")
            || (!part_ok && word.starts_with("docs_receipt_of="))
        {
            return Err("a run that stands on an earlier run's result".to_string());
        }
        if word.starts_with("stopped_at=") {
            return Err("a run that stopped early".to_string());
        }
        if let Some((key, value)) = word.split_once('=') {
            let is_code = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
            // Every other `<word>=<digits>` is a step's exit code (an id of digits only, a count
            // or a wait in seconds stands on the list).
            let named = crate::check_affected::NOT_STEP_WORDS.contains(&key);
            if is_code && !named && value != "0" {
                return Err(format!("a step did not exit 0 ({word})"));
            }
        }
    }
    match judge(text, head) {
        Receipt::Pass(base) => Ok(base),
        Receipt::Not(why) => Err(why),
    }
}

/// The base and the file of a full-run PASS receipt of `head`, read from a worktree of this
/// repository that has `head` as its HEAD (the receipt of `moai check affected`, written to
/// `target/check-affected-<head12>/summary.txt`; like the READY gate, a check against going on
/// without the run, not a security boundary). `Err` lists, in words, what each worktree's file
/// lacked.
pub fn full_pass_receipt(project: &Path, head: &str) -> Result<(String, PathBuf)> {
    let worktrees = worktrees_at(project, head)?;
    let mut seen = Vec::new();
    for wt in &worktrees {
        let path = wt
            .join("target")
            .join(format!("check-affected-{}", short(head)))
            .join(SUMMARY_FILE);
        let judged = receipt_text(&path).and_then(|text| full_run_base(&text, head));
        match judged {
            Ok(base) => return Ok((base, path)),
            Err(why) => seen.push(format!("{}: {why}", path.display())),
        }
    }
    if worktrees.is_empty() {
        seen.push(format!("no worktree has {head} as its HEAD"));
    }
    Err(seen.join("; "))
}

/// Writes the summary line of a finished `moai check affected` run to `<out>/summary.txt`.
pub fn write_summary(out: &Path, summary: &str) -> Result<()> {
    let path = out.join(SUMMARY_FILE);
    let refused = |e: std::io::Error| {
        format!(
            "check affected refused: cannot write {}: {e}",
            path.display()
        )
    };
    // A link at the receipt's place would send the write somewhere else.
    if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
        fs::remove_file(&path).map_err(refused)?;
    }
    fs::write(&path, format!("{summary}\n")).map_err(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    /// SPEC-20261221-docs-only-receipt-reuse REQ-6: a line that stands on an earlier head's
    /// result ran no step of its own, so it is no full run, with or without a `selection=` word.
    #[test]
    fn a_docs_reuse_line_is_no_full_run() {
        let own = format!(
            "check-affected base=aaaaaaaaaaaa head={} targets=1",
            &HEAD[..12]
        );
        let full = format!("{own} fmt=0 test=0 result=PASS");
        assert_eq!(full_run_base(&full, HEAD), Ok("aaaaaaaaaaaa".to_string()));
        let reused = format!("{own} fmt=0 test=0 docs_receipt_of=bbbbbbbbbbbb result=PASS");
        assert!(full_run_base(&reused, HEAD).is_err(), "{reused}");
    }

    #[test]
    fn the_marker_line_is_read_or_refused() {
        let ok = |t: &str| marker_head(t, "C-1");
        assert_eq!(
            ok(&format!("LANE-READY-INTEGRATION C-1 head={HEAD}\nbase=x")),
            Ok(Some(HEAD.to_string()))
        );
        assert_eq!(
            ok(&format!("REPAIRED C-1 head={HEAD} more")),
            Ok(Some(HEAD.to_string()))
        );
        assert_eq!(ok("LANE-BLOCKED kind=decision C-1"), Ok(None));
        assert_eq!(ok(&format!("x\nREPAIRED C-1 head={HEAD}")), Ok(None));
        assert_eq!(
            ok(&format!("READY C-1 head={HEAD}")),
            Ok(Some(HEAD.to_string()))
        );
        assert_eq!(ok(&format!("READYING C-1 head={HEAD}")), Ok(None));
        assert_eq!(ok(&format!("MERGE-READY C-1 head={HEAD}")), Ok(None));
        for bad in [
            format!("REPAIRED-X C-1 head={HEAD}"),
            format!("LANE-READY-INTEGRATION: C-1 head={HEAD}"),
            format!(" LANE-READY-INTEGRATION C-1 head={HEAD}"),
            format!("READY (head {})", &HEAD[..7]),
            format!("READY C-1 head={}", &HEAD[..12]),
            "REPAIRED".to_string(),
            "REPAIRED C-1".to_string(),
            format!("REPAIRED C-2 head={HEAD}"),
            format!("REPAIRED C-1 head={}", &HEAD[..39]),
            format!("REPAIRED C-1 head={HEAD}0"),
            format!("REPAIRED C-1 head={}", HEAD.to_uppercase()),
            format!("REPAIRED  C-1 head={HEAD}"),
        ] {
            assert!(ok(&bad).is_err(), "{bad}");
        }
    }

    /// The one judge the gate, `card inbox` and the status line share (SPEC-20261124-ready-
    /// receipt-followup REQ-1, REQ-2, REQ-4): a first line that starts with a marker is that
    /// marker, whatever follows; `READY` needs its space; a leading blank is no marker here.
    #[test]
    fn marker_of_line_table() {
        for (line, want) in [
            (
                "LANE-READY-INTEGRATION C-1 head=abc",
                Some("LANE-READY-INTEGRATION"),
            ),
            (
                "LANE-READY-INTEGRATION: C-1",
                Some("LANE-READY-INTEGRATION"),
            ),
            ("LANE-READY-INTEGRATIONC-1", Some("LANE-READY-INTEGRATION")),
            // Blanks before the marker are the caller's business (see the doc of the function).
            ("  LANE-READY-INTEGRATION C-1", None),
            ("LANE-READY-INTEGRATION", Some("LANE-READY-INTEGRATION")),
            ("REPAIRED C-1 head=abc", Some("REPAIRED")),
            ("REPAIRED-X C-1", Some("REPAIRED")),
            ("READY C-1 head=abc", Some("READY")),
            ("READY (head abc)", Some("READY")),
            ("READY", None),
            ("READYING C-1", None),
            ("MERGE-READY C-1", None),
            ("XREADY C-1", None),
            ("see REPAIRED in the middle", None),
            ("repaired in lower case", None),
            ("LANE-BLOCKED kind=decision", None),
            ("", None),
        ] {
            assert_eq!(marker_of_line(line), want, "{line:?}");
        }
    }

    /// C-818: a reused result carries `reused_of=` (and maybe `reuse_wait=`) after its result
    /// word; the gate reads the one `result=` word wherever it stands, and a second or a failing
    /// one is no receipt.
    #[test]
    fn a_reused_summary_is_a_receipt_wherever_its_result_word_stands() {
        let own = short(HEAD);
        let line = |tail: &str| {
            format!("check-affected base=aaaaaaaaaaaa head={own} targets=1 scans=none test-threads=4 test=0 result=PASS{tail}\n")
        };
        let pass = Receipt::Pass("aaaaaaaaaaaa".to_string());
        assert_eq!(judge(&line(" reused_of=/t/out"), HEAD), pass);
        assert_eq!(judge(&line(" reused_of=/t/out reuse_wait=3"), HEAD), pass);
        // The result word stays the verdict: a failure, or two words, is no receipt.
        let failed = line("").replace("result=PASS", "result=FAIL");
        assert_eq!(
            judge(&format!("{} reused_of=/t/out\n", failed.trim_end()), HEAD),
            Receipt::Not("result=FAIL".to_string())
        );
        match judge(&line(" result=FAIL reused_of=/t/out"), HEAD) {
            Receipt::Not(why) => assert!(why.contains("result"), "{why}"),
            other => panic!("two result words were taken as a receipt: {other:?}"),
        }
    }

    #[test]
    fn a_lane_summary_line_is_no_receipt() {
        let own = short(HEAD);
        let line = |result: &str, sel: &str| {
            format!("check-affected base=aaaaaaaaaaaa head={own} targets=1 scans=none{sel} test-threads=4 test=0 {result}\n")
        };
        assert_eq!(
            judge(&line("result=PASS", ""), HEAD),
            Receipt::Pass("aaaaaaaaaaaa".to_string())
        );
        let lane = judge(&line("result=PASS", " selection=lane"), HEAD);
        match lane {
            Receipt::Not(why) => {
                assert!(why.contains("selection=lane"), "{why}");
                assert!(why.contains("--lane"), "{why}");
            }
            other => panic!("a lane run was taken as a receipt: {other:?}"),
        }
    }

    /// SPEC-20261124-card-select-batch-land REQ-4, REQ-5: a `--card` run is a receipt, a `--lane`
    /// run still is not, and a `--card` run that fell back to the full set writes the bare line.
    #[test]
    fn a_card_summary_line_is_a_receipt_and_a_lane_one_is_not() {
        let own = short(HEAD);
        let line = |sel: &str, result: &str| {
            format!("check-affected base=aaaaaaaaaaaa head={own} targets=7 scans=listed:1{sel} test-threads=4 test=0 {result}\n")
        };
        assert_eq!(
            judge(&line(" selection=card", "result=PASS"), HEAD),
            Receipt::Pass("aaaaaaaaaaaa".to_string())
        );
        assert_eq!(
            judge(&line("", "result=PASS"), HEAD),
            Receipt::Pass("aaaaaaaaaaaa".to_string())
        );
        assert_eq!(
            judge(&line(" selection=card", "result=FAIL"), HEAD),
            not("result=FAIL")
        );
        assert!(matches!(
            judge(&line(" selection=lane", "result=PASS"), HEAD),
            Receipt::Not(_)
        ));
    }

    /// SPEC-20261125-check-affected-card-areas REQ-12: the `card_by=` word that a card run writes
    /// after `selection=card` changes nothing for the gate (it reads `result=` and `selection=`).
    #[test]
    fn a_card_summary_line_with_its_reasons_is_a_receipt_and_a_lane_one_is_not() {
        let own = short(HEAD);
        let line = |sel: &str, result: &str| {
            format!("check-affected base=aaaaaaaaaaaa head={own} targets=7 scans=listed:1{sel} test-threads=4 test=0 {result}\n")
        };
        let by = "card_by=area:card,module:card,units:card::work";
        assert_eq!(
            judge(&line(&format!(" selection=card {by}"), "result=PASS"), HEAD),
            Receipt::Pass("aaaaaaaaaaaa".to_string())
        );
        assert_eq!(
            judge(&line(&format!(" selection=card {by}"), "result=FAIL"), HEAD),
            not("result=FAIL")
        );
        assert!(matches!(
            judge(&line(&format!(" selection=lane {by}"), "result=PASS"), HEAD),
            Receipt::Not(_)
        ));
    }

    /// SPEC-20261125-check-affected-non-rust REQ-3: a run that checked nothing because the project
    /// declares no check writes `result=not_run`, and the gate counts that as no receipt.
    #[test]
    fn a_not_run_summary_line_is_no_receipt() {
        let own = short(HEAD);
        let line = format!(
            "check-affected base=aaaaaaaaaaaa head={own} targets=0 scans=none test-threads=4 diff_check=0 result=not_run\n"
        );
        assert_eq!(judge(&line, HEAD), not("result=not_run"));
        // The `card_by=` word of a card run changes nothing about that: `not_run` is still no
        // receipt (SPEC-20261125-check-affected-card-areas REQ-12 with the non-Rust REQ-3).
        let card = format!(
            "check-affected base=aaaaaaaaaaaa head={own} targets=0 scans=none selection=card card_by=none test-threads=4 diff_check=0 result=not_run\n"
        );
        assert_eq!(judge(&card, HEAD), not("result=not_run"));
    }

    /// A folder that holds the earlier run's `summary.txt` with `earlier` as its text.
    fn earlier_folder(earlier: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(SUMMARY_FILE), format!("{earlier}\n")).unwrap();
        dir
    }

    /// SPEC-20261208-rerun-runs-unrun-groups AC-5 (REQ-5, REQ-6): a receipt that continues an
    /// earlier run which never started a test group, and does not name that group in
    /// `rerun_unrun`, is warned about; one that names it, or continues a run that started every
    /// group, is not; an earlier summary that cannot be read is warned about with its path.
    #[test]
    fn a_rerun_receipt_that_skipped_a_group_is_warned() {
        let own = short(HEAD);
        let stopped = earlier_folder(
            "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb test=100 stopped_at=test_fast \
             test_not_run=fast+slow result=FAIL",
        );
        let of = stopped.path().display();
        let line = |words: &str| {
            format!(
                "check-affected base=aaaaaaaaaaaa head={own} targets=3 rerun_of={of} {words}result=PASS\n"
            )
        };
        // Neither group named: one warning for each.
        let warned = rerun_warnings(&line(""));
        assert_eq!(warned.len(), 2, "{warned:?}");
        assert!(warned[0].starts_with("rerun_unrun_missing:") && warned[0].contains("fast"));
        assert!(warned[1].starts_with("rerun_unrun_missing:") && warned[1].contains("slow"));
        // One named: the other is still warned about.
        let warned = rerun_warnings(&line("rerun_unrun=slow "));
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].contains("fast"), "{warned:?}");
        // Both named: no warning.
        assert!(rerun_warnings(&line("rerun_unrun=fast+slow ")).is_empty());
        // No `rerun_of=` word: nothing to read.
        let plain = format!("check-affected base=aaaaaaaaaaaa head={own} targets=3 result=PASS\n");
        assert!(rerun_warnings(&plain).is_empty());
        // An earlier run that started every group (or has no `test_not_run`) needs nothing named.
        let failed_last = earlier_folder(
            "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb test=100 stopped_at=test_slow \
             result=FAIL",
        );
        let text = format!(
            "check-affected base=aaaaaaaaaaaa head={own} rerun_of={} result=PASS\n",
            failed_last.path().display()
        );
        assert!(rerun_warnings(&text).is_empty());
        // REQ-6: a missing folder, a folder with a link, a large file and text that is not a
        // summary line are each one `rerun_earlier_unreadable` warning that names the path.
        let gone = stopped.path().join("gone");
        let text = format!(
            "check-affected base=aaaaaaaaaaaa head={own} rerun_of={} result=PASS\n",
            gone.display()
        );
        let warned = rerun_warnings(&text);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with("rerun_earlier_unreadable:")
                && warned[0].contains(&gone.display().to_string()),
            "{warned:?}"
        );
        let big = earlier_folder(&"x".repeat(5000));
        let junk = earlier_folder("not a summary line");
        for dir in [big.path(), junk.path()] {
            let text = format!(
                "check-affected base=aaaaaaaaaaaa head={own} rerun_of={} result=PASS\n",
                dir.display()
            );
            let warned = rerun_warnings(&text);
            assert_eq!(warned.len(), 1, "{warned:?}");
            assert!(
                warned[0].starts_with("rerun_earlier_unreadable:"),
                "{warned:?}"
            );
        }
    }

    /// REQ-5 through the note gate: the note is kept (`Ok`) and its answer carries the warnings of
    /// the PASS receipt that held it.
    #[test]
    fn the_note_gate_answers_the_rerun_warnings_of_its_receipt() {
        let git = |dir: &Path, args: &[&str]| {
            let mut cmd = std::process::Command::new(crate::program::resolve("git"));
            crate::identity::scrub_git_env(&mut cmd);
            let out = cmd
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .current_dir(dir)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let repo = tempfile::tempdir().unwrap();
        let root = repo.path();
        git(root, &["init", "-q", "-b", "main"]);
        fs::write(root.join("a"), "1").unwrap();
        git(root, &["add", "a"]);
        git(root, &["commit", "-q", "-m", "base"]);
        let base = git(root, &["rev-parse", "HEAD"]);
        fs::write(root.join("a"), "2").unwrap();
        git(root, &["commit", "-q", "-am", "change"]);
        let head = git(root, &["rev-parse", "HEAD"]);
        let stopped = earlier_folder(
            "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb test=100 stopped_at=test_fast \
             test_not_run=slow result=FAIL",
        );
        let folder = root
            .join("target")
            .join(format!("check-affected-{}", short(&head)));
        fs::create_dir_all(&folder).unwrap();
        let note = format!("LANE-READY-INTEGRATION C-1 head={head}");
        let write = |words: &str| {
            let line = format!(
                "check-affected base={} head={} rerun_of={} {words}result=PASS\n",
                short(&base),
                short(&head),
                stopped.path().display()
            );
            fs::write(folder.join(SUMMARY_FILE), line).unwrap();
        };
        write("");
        let warned = check_note_warned(root, "C-1", &note).unwrap();
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(warned[0].starts_with("rerun_unrun_missing:"), "{warned:?}");
        write("rerun_unrun=slow ");
        assert_eq!(check_note_warned(root, "C-1", &note), Ok(Vec::new()));
        // A note that is no hand-back is not judged and warns about nothing.
        assert_eq!(check_note_warned(root, "C-1", "plain note"), Ok(Vec::new()));
    }

    /// REQ-6: a `summary.txt` that is a link is not read.
    #[cfg(unix)]
    #[test]
    fn a_rerun_receipt_whose_earlier_summary_is_a_link_is_warned() {
        let real = earlier_folder(
            "check-affected base=aaaaaaaaaaaa head=bbbbbbbbbbbb test=100 stopped_at=test_fast \
             test_not_run=slow result=FAIL",
        );
        let linked = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(
            real.path().join(SUMMARY_FILE),
            linked.path().join(SUMMARY_FILE),
        )
        .unwrap();
        let text = format!(
            "check-affected base=aaaaaaaaaaaa head={} rerun_of={} result=PASS\n",
            short(HEAD),
            linked.path().display()
        );
        let warned = rerun_warnings(&text);
        assert_eq!(warned.len(), 1, "{warned:?}");
        assert!(
            warned[0].starts_with("rerun_earlier_unreadable:"),
            "{warned:?}"
        );
    }

    #[test]
    fn a_summary_line_is_a_receipt_only_for_its_own_head_and_a_pass() {
        let line = |head: &str, result: &str| {
            format!("check-affected base=aaaaaaaaaaaa head={head} targets=1 test=0 {result}\n")
        };
        let own = short(HEAD);
        assert_eq!(
            judge(&line(own, "result=PASS"), HEAD),
            Receipt::Pass("aaaaaaaaaaaa".to_string())
        );
        assert_eq!(
            judge(&format!("check-affected head={own} result=PASS"), HEAD),
            not("names no base")
        );
        assert_eq!(
            judge(
                &format!("check-affected base=--all head={own} result=PASS"),
                HEAD
            ),
            not("names a base that is no commit id (--all)")
        );
        assert_eq!(judge(&line(own, "result=FAIL"), HEAD), not("result=FAIL"));
        assert_eq!(
            judge(&line("bbbbbbbbbbbb", "result=PASS"), HEAD),
            not("names another head (bbbbbbbbbbbb)")
        );
        assert_eq!(
            judge(&format!("{}x\n", line(own, "result=PASS")), HEAD),
            not("not one line")
        );
        assert_eq!(
            judge("result=PASS\n", HEAD),
            not("not a check-affected summary line")
        );
        assert_eq!(
            judge(&format!("check-affected head={own} done"), HEAD),
            not("has no result word")
        );
    }

    #[test]
    fn write_summary_names_the_path_and_the_reason() {
        let dir = tempfile::tempdir().unwrap();
        // The receipt's place is a folder: the write cannot happen.
        fs::create_dir(dir.path().join(SUMMARY_FILE)).unwrap();
        let err = write_summary(dir.path(), "check-affected x").unwrap_err();
        assert!(
            err.starts_with("check affected refused: cannot write "),
            "{err}"
        );
        assert!(
            err.contains(dir.path().join(SUMMARY_FILE).to_str().unwrap()),
            "{err}"
        );
        // A free place gets the line and one line break.
        let free = tempfile::tempdir().unwrap();
        write_summary(free.path(), "check-affected y").unwrap();
        assert_eq!(
            fs::read_to_string(free.path().join(SUMMARY_FILE)).unwrap(),
            "check-affected y\n"
        );
    }

    /// SPEC-20261206-batch-landing-reuse REQ-15, REQ-16: only the summary of a full run that passed
    /// whole names its base; a part run, a run that stands on an earlier result, a stopped run, a
    /// failed step, another head and a FAIL are each refused.
    #[test]
    fn full_run_base_accepts_only_a_whole_full_pass() {
        let line = |extra: &str, result: &str| {
            format!(
                "check-affected base=aaaaaaaaaaaa head={} targets=3 scans=listed:2{extra} \
                 test-threads=4 diff_check=0 fmt=0 ledger=0 clippy=0 test=0 result={result}",
                &HEAD[..12]
            )
        };
        assert_eq!(
            full_run_base(&line("", "PASS"), HEAD),
            Ok("aaaaaaaaaaaa".to_string())
        );
        assert_eq!(
            full_run_base(&format!("{}\n", line("", "PASS")), HEAD),
            Ok("aaaaaaaaaaaa".to_string())
        );
        for (extra, result) in [
            (" selection=card", "PASS"),
            (" selection=card card_by=area:spec", "PASS"),
            (" selection=lane", "PASS"),
            (" rerun_of=/somewhere/check-affected-bbbbbbbbbbbb", "PASS"),
            (" reused_of=/somewhere/check-affected-bbbbbbbbbbbb", "PASS"),
            (" stopped_at=test", "PASS"),
            ("", "FAIL"),
            ("", "STALE"),
        ] {
            assert!(
                full_run_base(&line(extra, result), HEAD).is_err(),
                "{extra} {result}"
            );
        }
        // A reused result carries its mark after `result=PASS`. Whether the READY gate reads such a
        // line as a receipt or not, it is no full run of this head, so it never stands in for a
        // check: the mark is refused wherever the result word stands.
        for tail in [
            " reused_of=/somewhere/check-affected-bbbbbbbbbbbb",
            " reused_of=/somewhere/check-affected-bbbbbbbbbbbb reuse_wait=3",
        ] {
            let reused = format!("{}{tail}", line("", "PASS"));
            assert!(full_run_base(&reused, HEAD).is_err(), "{reused}");
        }
        let failed_step = line("", "PASS").replace("clippy=0", "clippy=101");
        assert!(full_run_base(&failed_step, HEAD)
            .unwrap_err()
            .contains("clippy=101"));
        let other = line("", "PASS").replace(&HEAD[..12], "ffffffffffff");
        assert!(full_run_base(&other, HEAD).is_err());
        // The counts are no steps: a run of many targets and threads is still whole.
        let wide = line("", "PASS").replace("targets=3", "targets=213");
        assert!(full_run_base(&wide, HEAD).is_ok());
        // A run in which a test passed on a retry carries `flaky=<n>`: a count, not a failed step.
        let flaky = line("", "PASS").replace("test=0", "test=0 flaky=1");
        assert!(full_run_base(&flaky, HEAD).is_ok(), "{flaky}");
        // The same reader serves the card-set receipt of the landing, which allows `selection=card`
        // and nothing else that stops it.
        let card = line(" selection=card", "PASS");
        assert!(passed_run_base(&card, HEAD, true).is_ok());
        assert!(passed_run_base(&card, HEAD, false).is_err());
        let lane = line(" selection=lane", "PASS");
        assert!(passed_run_base(&lane, HEAD, true).is_err());
    }

    /// `base` and `head` name commits, never a step: a short id of digits only is a commit id like
    /// any other (about one in 280 is), and a release run's landing test drew one.
    #[test]
    fn a_commit_id_of_digits_only_is_no_failed_step() {
        let head = format!("003138599819{}", "a".repeat(28));
        let line = "check-affected base=120000000009 head=003138599819 targets=3 scans=listed:0 \
                    selection=card diff_check=0 fmt=0 test=0 result=PASS\n";
        assert_eq!(
            passed_run_base(line, &head, true),
            Ok("120000000009".to_string())
        );
        // A failed step beside such ids is still refused, and another head stays another head.
        let failed = line.replace("test=0", "test=101");
        assert!(passed_run_base(&failed, &head, true)
            .unwrap_err()
            .contains("test=101"));
        assert!(passed_run_base(line, HEAD, true).is_err());
    }

    /// Every word the run writes that is no step stands on the list, so a PASS line that carries
    /// one with a number is a receipt. `slot_wait=262` (a run that waited for CPU headroom, note
    /// 13601) and `base_from=<12 digits>` were refused as a step that did not exit 0.
    #[test]
    fn a_pass_line_with_every_word_that_is_no_step_is_a_receipt() {
        let head = format!("003138599819{}", "a".repeat(28));
        let line = "check-affected base=120000000009 head=003138599819 targets=3 scans=listed:0 \
                    selection=card test-threads=4 diff_check=0 fmt=0 test=0 flaky=1 slot_wait=262 \
                    base_from=140000000004 result=PASS\n";
        assert_eq!(
            passed_run_base(line, &head, true),
            Ok("120000000009".to_string())
        );
        // The words the run writes with a number, spelled out so that the list cannot lose one.
        for key in [
            "targets",
            "test-threads",
            "flaky",
            "slot_wait",
            "reuse_wait",
            "base_from",
        ] {
            let one = line.replace(" test=0", &format!(" test=0 {key}=262"));
            assert!(
                passed_run_base(&one, &head, true).is_ok(),
                "{key}: {:?}",
                passed_run_base(&one, &head, true)
            );
        }
    }

    /// The rule for a word that is not on the list: a number other than 0 is a step's exit code,
    /// so the line is refused, naming the word. A new word of the run goes on the list.
    #[test]
    fn an_unknown_word_with_a_number_is_read_as_a_failed_step() {
        let head = format!("003138599819{}", "a".repeat(28));
        let line = "check-affected base=120000000009 head=003138599819 targets=3 scans=none \
                    selection=card test-threads=4 test=0 result=PASS\n";
        for value in ["262", "7", "101"] {
            let unknown = line.replace(" test=0", &format!(" test=0 brand_new={value}"));
            let why = passed_run_base(&unknown, &head, true).unwrap_err();
            assert!(why.contains(&format!("brand_new={value}")), "{why}");
        }
        // Zero, a word with a unit and a word that is no number are no failed step.
        for value in ["0", "262s", "none"] {
            let unknown = line.replace(" test=0", &format!(" test=0 brand_new={value}"));
            assert!(passed_run_base(&unknown, &head, true).is_ok(), "{value}");
        }
    }

    /// SPEC-20261221-docs-only-receipt-reuse AC-5 (REQ-6): a line that stands on an earlier run's
    /// result is no receipt, and the docs word beside `reused_of=` or `rerun_of=` changes nothing;
    /// the docs word alone passes this pure reader (the readers recompute it from the repository).
    #[test]
    fn a_reused_line_stays_no_receipt_beside_the_docs_word() {
        let line = "check-affected base=aaaaaaaaaaaa head=0123456789ab targets=1 scans=none \
                    selection=card card_rule=2 test-threads=4 test=0 docs_receipt_of=bbbbbbbbbbbb \
                    result=PASS";
        assert!(passed_run_base(line, HEAD, true).is_ok());
        for tail in [" reused_of=/t/out", " rerun_of=/t/out"] {
            let stood = format!("{line}{tail}");
            assert!(passed_run_base(&stood, HEAD, true).is_err(), "{tail}");
        }
    }
}
