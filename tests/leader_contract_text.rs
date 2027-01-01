//! SPEC-20270101-leader-contract AC-5: the shipped leader texts carry the recovery, the events, the
//! interval, the priority list, the stop on any refusal and the hand-over of a moved tip's
//! conflict, and no shipped text keeps the earlier wording.

use std::fs;
use std::path::{Path, PathBuf};

fn skill() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai")
}

fn read(rel: &str) -> String {
    fs::read_to_string(skill().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[track_caller]
fn has(text: &str, needle: &str) {
    assert!(text.contains(needle), "the text lacks: {needle}");
}

#[test]
fn guidance_gives_the_recovery_steps_in_order() {
    let io = read("references/internal/leader-io.md");
    let mut from = io
        .find("## Recovery of a leader in the wrong place")
        .expect("the recovery section");
    for step in [
        "keeps all work, changes and input",
        "No hook is turned off, nothing is moved by force and nothing is deleted.",
        "`git rev-parse --git-dir --git-common-dir`",
        "Commit uncommitted changes in that worktree by explicit path.",
        "`moai card note`",
        "`moai card handoff`",
        "`moai card release`",
        "`moai session-register . --name leader --release --instance <instance>`",
        "`/exit`; when asked whether to remove the worktree, keep it.",
        "start `moai cc -l` there, without `-r` or `-c`",
        "`moai card release --by leader`",
    ] {
        let at = io[from..]
            .find(step)
            .unwrap_or_else(|| panic!("missing or out of order: {step}"));
        from += at + step.len();
    }
}

#[test]
fn guidance_names_the_events_the_interval_and_the_list() {
    let io = read("references/internal/leader-io.md");
    for needle in [
        "`leader.round_interval_secs`, every 10 minutes when none is set and no other interval is stated",
        "before the first dispatch",
        "an operating failure, a near deadline, a new verdict or a finished card",
        "One timer repeats it",
        "never dispatched twice",
        "urgent, now, next, hold",
        "its holder, its block, its evidence, the next decision",
        "when its place changed, the reason",
    ] {
        has(&io, needle);
    }
    has(
        &read("references/internal/loop.md"),
        "every 10 minutes when none is set",
    );
    has(&read("workflows/leader.md"), "`internal/leader-io`");
}

#[test]
fn guidance_stops_on_any_refusal_and_hands_the_conflict_to_a_lane() {
    let leader = read("workflows/leader.md");
    has(
        &leader,
        "any other refusal, of this or of a renewal, stops the route too: report it and do no leader work",
    );
    has(
        &leader,
        "`needs_resolution` goes to the integration lane (`internal/leader-io`)",
    );
    let io = read("references/internal/leader-io.md");
    has(&io, "stops the route before any leader work");
    has(&io, "For `needs_resolution` the leader enters no worktree.");
    has(&io, "answers the tree id");
    has(
        &io,
        "`moai card rejoin <C-n> --head <40hex> --by leader --resolve-tree <tree>`",
    );
}

#[test]
fn guidance_keeps_no_earlier_wording_anywhere() {
    let mut folders = vec![skill()];
    let mut texts = 0;
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                let text = fs::read_to_string(&path).unwrap();
                for old in [
                    "20 minutes",
                    "resolve in your own worktree",
                    "--fork-session",
                ] {
                    assert!(!text.contains(old), "{}: {old}", path.display());
                }
                texts += 1;
            }
        }
    }
    assert!(texts > 20, "only {texts} texts read");
}
