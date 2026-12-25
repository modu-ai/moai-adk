//! A head that changes only documents stands on the card-set receipt of an earlier head
//! (SPEC-20261221-docs-only-receipt-reuse).
//!
//! `moai check affected --card <earlier>..<head>` writes, for such a head, the earlier receipt's
//! PASS line with the head's own id and the word `docs_receipt_of=<12 hex of the earlier head>`.
//! Every reader of a receipt (the READY gate, `card land`, the landing batch) calls
//! [`verify_line`]: it does not believe the word, it recomputes from the repository that the
//! earlier head is an ancestor, that everything between the two heads is a document of the list
//! ([`crate::gate::docs_only_path`], regular files only), and that the earlier head's own receipt
//! (a card-set PASS, or again such a line, at most [`MAX_HOPS`] hops) sits in the same `target/`
//! folder. Each earlier line must also be one a run wrote: it says `selection=card` and the
//! ledger holds its runner row ([`runner_row::confirms`]), so a file written by hand is never
//! stood on. A line that fails any of it is no receipt. The writer asks the same question
//! before it writes a line.

use crate::card::land::runner_row;
use crate::gate;
use crate::landcore;
use std::fs;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// The word a docs-only head's receipt line carries.
pub const WORD: &str = "docs_receipt_of";

/// The most hops of docs-only heads between a head and the run that really checked.
pub const MAX_HOPS: usize = 8;

/// A receipt line is one short line; a larger file is not one.
const MAX_RECEIPT_BYTES: u64 = 4096;

fn short(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}

/// The value of the `docs_receipt_of=` word of `line`, or `None` when it has none.
pub fn word_value(line: &str) -> Option<&str> {
    let prefix = format!("{WORD}=");
    line.split(' ')
        .find_map(|w| w.strip_prefix(prefix.as_str()))
}

/// Whether `line` carries the word, with any value.
pub fn has_word(line: &str) -> bool {
    let prefix = format!("{WORD}=");
    line.split(' ').any(|w| w.starts_with(prefix.as_str()))
}

/// Whether everything `earlier..head` changes is a document of the list (REQ-1): `earlier` is a
/// proper ancestor of `head`, at least one path changed, every path (a rename or delete counts
/// its old and new path) is on the list, and each side holds it as a regular file or not at all.
pub fn docs_range(project: &Path, earlier: &str, head: &str) -> Result<()> {
    if earlier == head {
        return Err("the earlier head is the head itself".to_string());
    }
    let ancestor = landcore::is_ancestor(project, earlier, head)?;
    if !ancestor.status.success() {
        return Err(format!(
            "{} is not an ancestor of {}",
            short(earlier),
            short(head)
        ));
    }
    let names = landcore::changed_names(project, earlier, head)?;
    let paths: Vec<&str> = names.split('\0').filter(|p| !p.is_empty()).collect();
    if paths.is_empty() {
        return Err("the range changes no path".to_string());
    }
    for path in paths {
        if !gate::docs_only_path(path) {
            return Err(format!("{path} is not a document of the list"));
        }
        for rev in [earlier, head] {
            let out = landcore::tree_entry(project, rev, path)?;
            if !out.status.success() {
                return Err(format!("cannot read {path} at {}", short(rev)));
            }
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            let entry = text.trim_end_matches('\0');
            if entry.is_empty() {
                continue;
            }
            let mode = entry.split(' ').next().unwrap_or("");
            let kind = entry.split(' ').nth(1).unwrap_or("");
            if !(kind == "blob" && (mode == "100644" || mode == "100755")) {
                return Err(format!("{path} is not a regular file at {}", short(rev)));
            }
        }
    }
    Ok(())
}

/// The id a 12-hex prefix names in this repository.
fn full_id(project: &Path, prefix: &str) -> Result<String> {
    if prefix.len() != 12 || !prefix.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("`{WORD}={prefix}` is not 12 hex digits"));
    }
    let id = landcore::git_text(
        project,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{prefix}^{{commit}}"),
        ],
    )
    .map_err(|_| format!("`{WORD}={prefix}` names no commit of this repository"))?;
    Ok(id.trim().to_string())
}

fn receipt_file(path: &Path) -> Result<String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() || meta.len() > MAX_RECEIPT_BYTES {
        return Err(format!("{} is not a receipt file", path.display()));
    }
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    String::from_utf8(bytes).map_err(|_| format!("{} is not UTF-8 text", path.display()))
}

/// The folder of `head`'s check result that sits beside `folder` (the `check-affected-<head12>`
/// folder of the line being read).
fn sibling(folder: &Path, head: &str) -> std::path::PathBuf {
    folder
        .parent()
        .unwrap_or(folder)
        .join(format!("check-affected-{}", short(head)))
}

/// Recomputes the claim of a receipt line `text` of `head` (REQ-4, REQ-5, REQ-6): `Ok` when the
/// line has no `docs_receipt_of=` word (nothing to recompute) or when everything it claims holds.
/// `folder` is the `target/check-affected-<head12>` folder the line was read from. `Err` says in
/// words what failed: the line is then no receipt. The runner rows are read from the ledger of
/// `$HOME`, where `check affected` wrote them.
pub fn verify_line(project: &Path, folder: &Path, text: &str, head: &str) -> Result<()> {
    if !has_word(text.strip_suffix('\n').unwrap_or(text)) {
        return Ok(());
    }
    let home = crate::ledger::command::resolve_home(None)?;
    verify_line_in(project, &home, folder, text, head)
}

/// [`verify_line`] against the ledger of `home`.
pub fn verify_line_in(
    project: &Path,
    home: &Path,
    folder: &Path,
    text: &str,
    head: &str,
) -> Result<()> {
    verify_hop(project, home, folder, text, head, 0)
}

fn verify_hop(
    project: &Path,
    home: &Path,
    folder: &Path,
    text: &str,
    head: &str,
    depth: usize,
) -> Result<()> {
    let line = text.strip_suffix('\n').unwrap_or(text);
    if !has_word(line) {
        return Ok(());
    }
    let prefix = format!("{WORD}=");
    if line
        .split(' ')
        .filter(|w| w.starts_with(prefix.as_str()))
        .count()
        != 1
    {
        return Err(format!("the line names `{WORD}=` more than once"));
    }
    if line
        .split(' ')
        .any(|w| w.starts_with("reused_of=") || w.starts_with("rerun_of="))
    {
        return Err("a line that stands on an earlier run's result is no receipt".to_string());
    }
    if depth >= MAX_HOPS {
        return Err(format!("more than {MAX_HOPS} docs-only hops to a real run"));
    }
    let named = word_value(line).unwrap_or("");
    let earlier = full_id(project, named)?;
    docs_range(project, &earlier, head)?;
    let beside = sibling(folder, &earlier);
    let text = receipt_file(&beside.join("summary.txt"))?;
    let base = crate::card::ready_receipt::passed_run_base(&text, &earlier, true)
        .map_err(|why| format!("the receipt of {}: {why}", short(&earlier)))?;
    let earlier_line = text.strip_suffix('\n').unwrap_or(&text);
    if !earlier_line.split(' ').any(|w| w == "selection=card") {
        return Err(format!(
            "the receipt of {}: it is no card-set result (`selection=card`)",
            short(&earlier)
        ));
    }
    runner_row::confirms(project, home, short(&earlier), earlier_line)
        .map_err(|why| format!("the receipt of {}: {why}", short(&earlier)))?;
    let ok = landcore::is_ancestor(project, &base, &earlier)?;
    if !ok.status.success() {
        return Err(format!(
            "the receipt of {}: base {base} is not an ancestor of it",
            short(&earlier)
        ));
    }
    verify_hop(project, home, &beside, &text, &earlier, depth + 1)
}

/// The receipt line of a docs-only `head` that stands on `earlier_line`, the PASS line of the
/// earlier head `earlier`: the earlier line's words with the head's id, then the docs word before
/// the verdict (REQ-2, REQ-7).
pub fn line_for(earlier_line: &str, earlier: &str, head: &str) -> String {
    let own = format!("head={}", short(head));
    let words: Vec<String> = earlier_line
        .trim_end_matches('\n')
        .split(' ')
        .map(|w| {
            if w.starts_with("head=") {
                own.clone()
            } else {
                w.to_string()
            }
        })
        .collect();
    let mut out = Vec::with_capacity(words.len() + 1);
    let mut put = false;
    for w in words {
        // The earlier line may itself stand on a docs hop: the new line names only its own hop.
        if w.starts_with(&format!("{WORD}=")) {
            continue;
        }
        if w.starts_with("result=") && !put {
            out.push(format!("{WORD}={}", short(earlier)));
            put = true;
        }
        out.push(w);
    }
    if !put {
        out.push(format!("{WORD}={}", short(earlier)));
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EARLIER: &str = "0123456789abcdef0123456789abcdef01234567";
    const HEAD: &str = "89abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn the_line_of_a_docs_head_names_its_own_head_and_the_earlier_one() {
        let earlier = "check-affected base=aaaaaaaaaaaa head=0123456789ab targets=4 scans=none \
                       selection=card card_rule=2 test-threads=5 diff_check=0 fmt=0 test=0 result=PASS";
        let line = line_for(earlier, EARLIER, HEAD);
        assert!(line.contains(" head=89abcdef0123 "));
        assert!(line.contains(" base=aaaaaaaaaaaa "));
        assert!(line.contains(" selection=card "));
        assert!(
            line.ends_with(" docs_receipt_of=0123456789ab result=PASS"),
            "{line}"
        );
        assert_eq!(word_value(&line), Some("0123456789ab"));
        // A line that already stands on a docs hop gives its word to the new hop, not a second one.
        let hop = line_for(&line, HEAD, "fedcba9876543210fedcba9876543210fedcba98");
        assert_eq!(hop.matches("docs_receipt_of=").count(), 1, "{hop}");
        assert!(hop.contains(" docs_receipt_of=89abcdef0123 "), "{hop}");
    }

    #[test]
    fn a_line_without_the_word_has_nothing_to_recompute() {
        let line = "check-affected base=aaaaaaaaaaaa head=0123456789ab result=PASS";
        assert!(!has_word(line));
        assert!(verify_line(Path::new("."), Path::new("."), line, HEAD).is_ok());
    }

    #[test]
    fn a_line_that_names_the_word_twice_or_stands_on_a_reuse_is_refused() {
        let twice = "check-affected head=89abcdef0123 docs_receipt_of=0123456789ab \
                     docs_receipt_of=0123456789ab result=PASS";
        assert!(verify_line(Path::new("."), Path::new("."), twice, HEAD).is_err());
        let reused = "check-affected head=89abcdef0123 docs_receipt_of=0123456789ab \
                      result=PASS reused_of=/x";
        assert!(verify_line(Path::new("."), Path::new("."), reused, HEAD).is_err());
    }
}
