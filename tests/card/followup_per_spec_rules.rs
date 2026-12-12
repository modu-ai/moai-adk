//! SPEC-20261124-followup-per-spec, as `SPEC-20261125-completion-flow` changed it: the rule texts
//! that used to add a criterion to a follow-up card now add one line to `docs/later.md`. The
//! recurrence rule and the failed-remote-run sentence of `CLAUDE.md` and of the flow reference.
//! The tests read files only; no host, no HOME and no command runs here.

use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The first line of `text` that starts with `prefix`.
fn line_starting(text: &str, prefix: &str) -> String {
    text.lines()
        .find(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starts with `{prefix}`"))
        .to_string()
}

fn assert_has(what: &str, text: &str, phrases: &[&str]) {
    for phrase in phrases {
        assert!(text.contains(phrase), "{what} lacks: {phrase}\n{text}");
    }
}

/// A recurrence adds one line to the later list, and a failed remote run becomes one line of it
/// too; neither opens a card or adds a criterion.
#[test]
fn recurrence_and_remote_failure_rules_use_the_later_list() {
    let claude = read("CLAUDE.md");
    let recurring = line_starting(&claude, "- Recurring problems change the source");
    assert_has(
        "the recurrence rule",
        &recurring,
        &["adds one line to `docs/later.md` that names the cause and the change at the source"],
    );
    let landing = line_starting(&claude, "7. Landing.");
    let flow = read("skills/moai/references/flows/next-flow.md");
    let remote = line_starting(&flow, "- Remote checks never block a landing");
    let sentence = "Remote checks never block a landing; a failed remote run becomes one line \
                    of `docs/later.md`.";
    assert_has("Flow 7 of CLAUDE.md", &landing, &[sentence]);
    assert_has("the flow reference", &remote, &[sentence]);
    assert!(
        !landing.contains("criterion-add") && !remote.contains("criterion-add"),
        "a failed run no longer adds a criterion"
    );
}
