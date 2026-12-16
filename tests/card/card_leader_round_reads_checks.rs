//! SPEC-20261216-leader-round-check-place: the leader round reads where checks run. The token-
//! saving rules of the leader round gain one numbered rule that names the three attention kinds
//! the plan reports, and the leader workflow stays at or under its measured size, so this change
//! edits no byte of it. The texts are read from the checked-in tree; no process is started.

// check-affected: when-changed skills/moai/references/internal/loop.md
// check-affected: when-changed skills/moai/workflows/leader.md

use std::fs;
use std::path::Path;

const LOOP: &str = "skills/moai/references/internal/loop.md";
const LEADER: &str = "skills/moai/workflows/leader.md";

/// The measured byte size of `leader.md` at the tip the SPEC was written on (REQ-10, D-4).
const LEADER_MEASURED_BYTES: usize = 10873;

fn read(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Whether a line starts a numbered rule such as `5. **Title.**`.
fn is_rule_line(line: &str) -> bool {
    let digits = line.chars().take_while(|c| c.is_ascii_digit()).count();
    digits > 0 && line[digits..].starts_with(". ")
}

/// AC-5 (REQ-9): the token-saving rules of the leader round carry one rule numbered `5.` whose
/// text names the three attention kinds the round reads.
#[test]
fn the_loop_reference_names_the_three_kinds_in_one_numbered_rule() {
    let text = read(LOOP);
    let from = text
        .find("## Token-saving rules of the leader round")
        .unwrap_or_else(|| panic!("the loop reference has no token-saving rules section"));
    let rest = &text[from..];
    let end = rest.find("\n## ").map_or(rest.len(), |i| i + 1);
    let section = &rest[..end];
    let lines: Vec<&str> = section.lines().collect();
    let pos = lines
        .iter()
        .position(|l| l.starts_with("5. "))
        .unwrap_or_else(|| {
            panic!("the token-saving rules have no rule numbered `5.`; the section is:\n{section}")
        });
    let mut rule = String::new();
    for line in &lines[pos..] {
        if !rule.is_empty() && is_rule_line(line) {
            break;
        }
        rule.push_str(line);
        rule.push(' ');
    }
    for kind in ["land_gate_local", "card_check_local", "slot_stalled"] {
        assert!(
            rule.contains(kind),
            "rule `5.` does not name `{kind}`; the section is:\n{section}"
        );
    }
}

/// AC-6 (REQ-10): the leader workflow stays at or under its measured size; the SPEC edits no
/// byte of it.
#[test]
fn the_leader_workflow_stays_at_or_under_its_measured_size() {
    let bytes = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(LEADER))
        .unwrap_or_else(|e| panic!("{LEADER}: {e}"));
    let len = bytes.len();
    assert!(
        len <= LEADER_MEASURED_BYTES,
        "{LEADER} is {len} bytes, above its measured {LEADER_MEASURED_BYTES}"
    );
}
