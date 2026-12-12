//! #2831 AC-4 (D3): the agent workflow sends a lane to `lane-next` when a task ends, says it
//! reads GitHub afresh, lets a reversible decision go on with the safe default, and names
//! only flags the command really has.

use std::{fs, path::Path};

fn work() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai/workflows/agent.md"))
        .unwrap()
}

/// Re-pointed to WORK with the retired MODE-AGENT route (SPEC-20261122-next-flow-skills-agents
/// REQ-3): the next card comes from the ledger, read afresh each time; the name stays.
#[test]
fn the_agent_loop_runs_lane_next_and_goes_on_with_reversible_defaults() {
    let text = work();
    // Card C-53 S5: the next task comes from the ledger (`moai card next`); `lane-next` reads
    // Issue claims, so the loop no longer names it. AGENT opens no pull request, so the pull
    // request, draft, decision-applied and tip-repair phrases left with MODE-AGENT.
    for phrase in [
        "Read the state afresh each time (`moai card next`) — never what you remember",
        "a restart, a usage-limit stop or a compacted conversation misses nothing",
    ] {
        assert!(text.contains(phrase), "agent.md must say `{phrase}`");
    }
    assert!(!text.contains("lane-next"), "agent.md names `lane-next`");
}

/// #2880 W4 (AC-3), retired by the local card ledger (user decision 2026-11-16) and
/// `SPEC-20261123-claude-md-rewrite` (rule-table row R-03): the project rules no longer say that
/// the lane's PLAN comment on an Issue is part of the design; the SPEC the card names is.
#[test]
fn the_retired_plan_comment_rule_stays_retired() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rules = fs::read_to_string(root.join("CLAUDE.md")).unwrap();
    assert!(!rules.contains("PLAN #<issue>"));
}

/// The principles of the command forms the host worktree guard, the boundary hook and the
/// SPEC-branch preflight accept, in the order `agent.md` states them: one paragraph, each a
/// sentence of reasons and rules, never a list of refused words.
const COMMAND_FORM_SENTENCES: [&str; 7] = [
    "Write each shell call in a form the host and the hooks can read before it runs.",
    "One plain command per call: one `git` command with its arguments spelled out, several in separate calls in order, never `git` inside a loop, a chain of commands, a shell function, a substitution or `eval`.",
    "Write every path and branch name as literal text, not as a variable, a glob or a brace pattern.",
    "Put SQL and any long or multi-line text in a file made with the host's file tool and give the command that file's path.",
    "On a SPEC branch write the SPEC file before any other file, because the preflight refuses the rest until the SPEC exists.",
    "Search file contents with the shell's `grep`, not with a tool the host does not list.",
    "When a guard or hook refuses a call, read `internal/shell-guards` before the next try: it separates a refusal of the form, which one plain split command answers, from a refusal of the effect, which is reported as it stands and never redone through another command, tool or path.",
];

/// C-606: the lane reads, in the skill text it is given, the command forms that the host
/// worktree guard, the boundary hook and the SPEC-branch preflight accept, as principles with
/// the reason for each; the sentences stand in one paragraph of `agent.md`, in this order, after
/// the paragraph about hook settings and before the closing paragraph about lane commands.
#[test]
fn work_md_teaches_the_command_forms_the_guards_accept() {
    let text = work();
    let mut from = 0;
    for sentence in COMMAND_FORM_SENTENCES {
        let at = text[from..]
            .find(sentence)
            .unwrap_or_else(|| panic!("agent.md lacks, in order, `{sentence}`"));
        from += at + sentence.len();
    }
    let first = text.find(COMMAND_FORM_SENTENCES[0]).unwrap();
    let paragraph_start = text[..first].rfind("\n\n").map_or(0, |at| at + 2);
    let paragraph_end = text[first..]
        .find("\n\n")
        .map_or(text.len(), |at| first + at);
    let paragraph = &text[paragraph_start..paragraph_end];
    assert!(
        paragraph.starts_with(COMMAND_FORM_SENTENCES[0])
            && paragraph.ends_with(COMMAND_FORM_SENTENCES[6]),
        "the command forms are one paragraph that opens and ends with its sentences: {paragraph}"
    );
    let hooks = text
        .find(
            "Never edit the project's or the user's `.claude/settings.json` to quiet the warning.",
        )
        .expect("agent.md has the hook settings paragraph");
    let tail = text
        .find("\nWhere the project offers lane commands")
        .expect("agent.md has the lane commands paragraph");
    assert!(
        hooks < first && first < tail,
        "the paragraph is out of place: {hooks} {first} {tail}"
    );
}

/// C-606: the refusal bullet of the lane texts and the last sentence of `agent.md` point at the
/// reference that holds the refusal rule; the pointer must not dangle.
#[test]
fn the_shell_guards_reference_holds_the_refusal_rule() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let guards = fs::read_to_string(root.join("skills/moai/references/internal/shell-guards.md"))
        .expect("the reference the refusal bullet names");
    assert!(
        guards.contains("never reach the same effect by another path"),
        "shell-guards.md lost the rule the lane texts point at"
    );
}

// Retired with the MODE-AGENT route (SPEC-20261122-next-flow-skills-agents REQ-2): `the_flags_the_workflow_names_are_the_commands_own` pinned the `lane-next` and `moai wait` flags MODE-AGENT showed, and WORK names neither.
