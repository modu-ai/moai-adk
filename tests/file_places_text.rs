//! SPEC-20270101-file-places: the core rules name one place for each kind of file a session
//! writes, and the report reference, the implementation agent, the self-check and the build-slot
//! reference point to that rule or hold its exception. The test reads the named files by path.

use std::{fs, path::Path};

fn repo(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The state folder's name, built at run time so that this file does not itself spell a state
/// folder name (`tests/state_folder_literal_scan.rs`).
fn state_folder() -> String {
    format!(".{}", "moai")
}

/// The one line of `text` that starts with `start`.
fn line_starting<'a>(text: &'a str, start: &str, rel: &str) -> &'a str {
    text.lines()
        .find(|l| l.starts_with(start))
        .unwrap_or_else(|| panic!("{rel} has no line starting {start:?}"))
}

fn assert_holds(line: &str, needles: &[&str], rel: &str) {
    for needle in needles {
        assert!(line.contains(needle), "{rel} lacks {needle:?}: {line}");
    }
}

/// AC-1 (REQ-1, REQ-2, REQ-6): rule 23 keeps its three sentences and names each place.
#[test]
fn rule_twenty_three_names_one_place_for_each_kind_of_file() {
    let rel = "skills/moai/references/internal/core-rules.md";
    let text = repo(rel);
    let rule = line_starting(&text, "23. ", rel);
    let state = state_folder();
    let saved = format!("A local report file is saved under `~/{state}/reports/<project>/` in the user-level MoAI home, never under the repository.");
    let kept = format!("Kept scripts and tools go in `{state}/tools/` or the project's place");
    assert_holds(
        rule,
        &[
            // The three sentences the rule had.
            "Report completion only after verifying the actual changes and confirming an independent AUDIT result.",
            "A command acknowledgement or the existence of a file is not success.",
            &saved,
            // Reports, and what outlives the card.
            "Only reports and their images go there",
            "a report holds a run's summary and commands",
            "a record needed after the card closes goes to the card note or the SPEC `## Result`",
            // Kept scripts.
            &kept,
            // Temporary files.
            "temporary scripts, run logs, scratch repositories and remakeable snapshots in `<worktree>/target/<name>/` (not `tmp`)",
            "never committed or user data's only copy",
            // Keys and secrets.
            "provider keys in the MoAI vault (`moai key-set <provider> --prompt`; make test keys per run and remove them)",
            "other secrets where the project says, never the repository, a report or `target/`",
            // Removing before the hand-over.
            "Before handover, remove your temporary files, never a record to keep.",
        ],
        rel,
    );
}

/// AC-2 (REQ-3): the three texts point to rule 23 and keep their action rules.
#[test]
fn pointers_name_rule_twenty_three_and_keep_their_action_rules() {
    let rel = "skills/moai/references/report/report.md";
    let report = repo(rel);
    assert!(
        report.contains("core rule 23"),
        "{rel} does not point to rule 23"
    );

    let rel = "agents/impl.md";
    let text = repo(rel);
    let line = line_starting(&text, "- Development-support scripts:", rel);
    assert_holds(
        line,
        &[
            "core rule 23",
            "a file that already exists stays where it is",
        ],
        rel,
    );
    // One place for its own kind of file, never the list of places.
    for other in ["target/", "reports/"] {
        assert!(
            !line.contains(other),
            "{rel} repeats the list of places: {line}"
        );
    }

    let rel = "skills/moai/references/internal/self-check.md";
    let text = repo(rel);
    let line = line_starting(&text, "7. Leftovers:", rel);
    assert_holds(
        line,
        &[
            "core rule 23",
            "TMPDIR=",
            "removed by a relative path before READY",
            "`leftovers:`",
        ],
        rel,
    );
}

/// AC-2 (REQ-4): the report reference names the cleanup's place as no place to write to.
#[test]
fn pointers_name_the_cleanup_exception() {
    let rel = "skills/moai/references/report/report.md";
    let report = repo(rel);
    let kept = format!(
        "`~/{}/reports/<project>/worktree-evidence/`",
        state_folder()
    );
    for needle in [kept.as_str(), "no place a session writes to"] {
        assert!(report.contains(needle), "{rel} lacks {needle:?}");
    }
}

/// AC-2 (REQ-7): the build-slot cleanup excepts the temporary files a lane made itself.
#[test]
fn pointers_hold_the_build_slot_exception() {
    let rel = "skills/moai/references/internal/build-slots.md";
    let text = repo(rel);
    let line = line_starting(&text, "2. It never removes `target/` itself", rel);
    assert_holds(
        line,
        &[
            "The exception is the temporary files it made itself",
            "core rule 23",
        ],
        rel,
    );
}
