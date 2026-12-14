//! SPEC-20261214-lane-evict-detect (REQ-10 to REQ-12): the skill package tells the leader what to
//! do when `lane-check` answers `host_session` `absent`, and the Orca adapter reference names the
//! symptom, the setting with its source and read time, and how to wake the lane, marking what was
//! not run. The tests read the package files of this checkout and pin sentences whole; whitespace
//! is collapsed so a re-wrapped line does not break a pin. Nothing is run and no HOME is touched.
mod common;

use std::{fs, path::Path};

fn package(rel: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn assert_has(file: &str, text: &str, needle: &str) {
    assert!(
        text.contains(needle),
        "{file} lacks the sentence:\n  {needle}"
    );
}

const LEADER: &str = "skills/moai/workflows/leader.md";
const TABLE: &str = "skills/moai/references/flows/team-messages.md";
const ORCA: &str = "skills/moai/references/adapters/orca.md";

/// REQ-11: on `absent` the sender sends nothing, writes one ledger note and tells the user the
/// `hint`; on `listed` and `unknown` the earlier rule holds.
#[test]
fn the_leader_sends_nothing_to_a_lane_the_host_stopped() {
    let leader = package(LEADER);
    assert_has(
        LEADER,
        &leader,
        "send only when it answers `lane` (`host_session` `absent`: send nothing, tell the user its `hint`)",
    );
    let table = package(TABLE);
    for needle in [
        "A `lane` answer also carries `host_session`: `listed` or `unknown` change nothing",
        "on `absent` the host holds no process of that lane's session",
        "so send nothing, write one ledger note that names the lane and the answer, and tell the user the answer's `hint`",
    ] {
        assert_has(TABLE, &table, needle);
    }
}

/// REQ-12: the Orca adapter names the symptom, the setting with its source and the time it was
/// read, and how to wake the lane, and marks what was not run.
#[test]
fn the_orca_adapter_names_the_symptom_the_setting_and_the_wake() {
    let orca = package(ORCA);
    for needle in [
        "`closeCause: evict`",
        "its tab is still open in Orca",
        "the lane is missing from `ListAgents`",
        "`host_session` `absent`",
        "Settings → Chat UI → Behavior",
        "select Never to keep them running",
        "https://orca.dev/docs/agents/native-chat, read 2026-12-14T10:11:37Z",
        "an input typed into that lane's window starts it again",
        "Not run on this machine: whether either command wakes an evicted chat",
    ] {
        assert_has(ORCA, &orca, needle);
    }
}

/// REQ-10: the product code that decides the answer names no host application.
#[test]
fn the_detection_code_names_no_host_application() {
    for file in [
        "src/lane_registry.rs",
        "src/host_wake.rs",
        "src/ops/session_register.rs",
    ] {
        let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
        assert!(
            !text.to_lowercase().contains("orca"),
            "{file} names a host application"
        );
    }
}
