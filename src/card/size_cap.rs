//! The size of a hand-in (SPEC-20261215-card-size-cap): the lines a card's range adds plus
//! deletes, counted at submit and worded against a cap. It only advises: a count above the cap
//! is a warning line, never a refusal.

use std::path::Path;
use std::process::Command;

/// The cap when `work_flow.card_size_cap` is not set.
pub const DEFAULT_CAP: u32 = 300;

/// The cap of the project: the profile's `work_flow.card_size_cap`, else [`DEFAULT_CAP`]. A
/// profile that cannot be read takes the default; the profile check refuses a bad value
/// elsewhere.
pub fn cap(project: &Path) -> u32 {
    crate::profile::read_profile(project)
        .ok()
        .and_then(|(p, _)| p.work_flow)
        .and_then(|w| w.card_size_cap)
        .filter(|n| *n >= 1)
        .unwrap_or(DEFAULT_CAP)
}

/// The lines added plus deleted between `base` and `head` (`git diff --numstat`); a binary file
/// counts 0.
pub fn count(dir: &Path, base: &str, head: &str) -> Result<u64, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "diff",
            "--numstat",
            "--no-renames",
            &format!("{base}..{head}"),
        ])
        .output()
        .map_err(|e| format!("cannot start git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git diff --numstat exit {}",
            out.status.code().unwrap_or(-1)
        ));
    }
    Ok(sum(&String::from_utf8_lossy(&out.stdout)))
}

/// Adds the two counts of every `--numstat` line; a `-` (binary) counts 0.
fn sum(numstat: &str) -> u64 {
    numstat
        .lines()
        .map(|l| {
            let mut f = l.split('\t');
            let n = |s: Option<&str>| s.and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            n(f.next()) + n(f.next())
        })
        .sum()
}

/// The `size:` line of the READY note.
pub fn size_line(lines: &Result<u64, String>, cap: u32) -> String {
    match lines {
        Ok(n) => format!("size: {n} lines (cap {cap})"),
        Err(why) => format!("size: not_run ({why})"),
    }
}

/// The warning for a count above the cap: the count, the cap, why it matters and how to split.
/// A count at the cap, or one that could not be read, has none.
pub fn warning(lines: &Result<u64, String>, cap: u32) -> Option<String> {
    let n = *lines.as_ref().ok()?;
    if n <= u64::from(cap) {
        return None;
    }
    Some(format!(
        "size-warning: this hand-in changes {n} lines, above the cap of {cap}; one card is one \
         landing, and a large head is slower to audit and more often held. To split it: land the \
         part that stands alone first (a test seam, a helper, a document), keep the rest open on \
         this card with `card submit --keep-open`, or open a follow-up card for it. The cap is \
         `work_flow.card_size_cap` in `.moai/project.yaml`; this warning never blocks the submit"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numstat_counts_added_plus_deleted_and_binary_as_zero() {
        assert_eq!(sum("3\t2\ta.rs\n-\t-\timg.png\n10\t0\tb.rs\n"), 15);
        assert_eq!(sum(""), 0);
    }

    #[test]
    fn the_warning_starts_above_the_cap_not_at_it() {
        assert!(warning(&Ok(300), 300).is_none());
        assert!(warning(&Ok(301), 300).is_some());
        assert!(warning(&Err("x".into()), 300).is_none());
        assert!(warning(&Ok(6), 5).is_some());
    }
}
