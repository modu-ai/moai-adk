//! `moai card ci-check --rehearsal` and the macOS slots (SPEC-20261217-release-rehearsal REQ-24,
//! REQ-25): before it pushes, the command reads the queued and in-progress runs of `release.yml`
//! and `release-rehearsal.yml` and pushes only when there is none. A busy run is named in the
//! refusal, and a list it cannot read is `rehearsal: UNKNOWN` with nothing pushed. The fixture is
//! the one of `card_rehearsal_cli`: a throwaway repository and HOME, a local bare repository
//! standing in for GitHub and a stand-in `gh`.
#![cfg(unix)]

// check-affected: when-changed src/card/ci_check/rehearsal.rs
use crate::card_rehearsal_cli::{refusal, result, world, Remote, WORKFLOW};
use serde_json::json;
use std::fs;

const RELEASE: &str = ".github/workflows/release.yml";

fn run(id: u64, name: &str, path: &str, status: &str) -> serde_json::Value {
    json!({"id": id, "name": name, "path": path, "status": status, "conclusion": null})
}

#[test]
fn an_in_progress_release_run_refuses_the_push_and_is_named() {
    let w = world(true, Remote::Github);
    w.green();
    w.answer(
        "busy-in_progress",
        &json!({"workflow_runs": [run(4101, "release", RELEASE, "in_progress")]}),
    );
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: REFUSED "), "{message}");
    assert!(
        message.contains("release.yml run 4101 (in_progress)"),
        "{message}"
    );
    w.assert_no_answer(&head);
    assert!(
        !w.asked().contains("head_sha="),
        "no run of the head was waited for: {}",
        w.asked()
    );
}

#[test]
fn a_queued_rehearsal_run_refuses_the_push_and_is_named() {
    let w = world(true, Remote::Github);
    w.green();
    w.answer(
        "busy-queued",
        &json!({"workflow_runs": [run(4102, "release rehearsal", WORKFLOW, "queued")]}),
    );
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: REFUSED "), "{message}");
    assert!(
        message.contains("release-rehearsal.yml run 4102 (queued)"),
        "{message}"
    );
    w.assert_no_answer(&head);
}

#[test]
fn every_busy_run_is_named_and_another_workflow_is_no_reason_to_wait() {
    let w = world(true, Remote::Github);
    w.green();
    w.answer(
        "busy-queued",
        &json!({"workflow_runs": [
            run(4103, "release", RELEASE, "queued"),
            run(4104, "candidate card check", ".github/workflows/candidate.yml", "queued"),
        ]}),
    );
    w.answer(
        "busy-in_progress",
        &json!({"workflow_runs": [run(4105, "release rehearsal", WORKFLOW, "in_progress")]}),
    );
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(
        message.contains("release.yml run 4103 (queued)"),
        "{message}"
    );
    assert!(
        message.contains("release-rehearsal.yml run 4105 (in_progress)"),
        "{message}"
    );
    assert!(!message.contains("4104"), "{message}");
    w.assert_no_answer(&head);

    // The same lists with only the other workflow busy: the push goes.
    let w = world(true, Remote::Github);
    w.green();
    w.answer(
        "busy-queued",
        &json!({"workflow_runs": [run(
            4104, "candidate card check", ".github/workflows/candidate.yml", "queued"
        )]}),
    );
    let r = result(&w.rehearse(&[], &[]));
    assert_eq!(r["result"], json!("PASS"), "{r}");
    assert_eq!(r["pushed"], json!(true), "{r}");
}

#[test]
fn no_busy_run_means_the_command_pushes_and_waits() {
    let w = world(true, Remote::Github);
    w.green();
    let head = w.head();
    let r = result(&w.rehearse(&[], &[]));
    assert_eq!(r["pushed"], json!(true), "{r}");
    assert_eq!(r["result"], json!("PASS"), "{r}");
    let updates = w.received();
    assert_eq!(updates.len(), 2, "one push and one delete: {updates:?}");
    assert!(updates[0].contains(&head), "{updates:?}");
}

#[test]
fn a_busy_list_that_cannot_be_read_is_unknown_and_pushes_nothing() {
    // The list of queued runs answers 404.
    let w = world(true, Remote::Github);
    w.green();
    fs::remove_file(w.dir.join("busy-queued.json")).unwrap();
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    assert!(message.contains("busy runs"), "{message}");
    w.assert_no_answer(&head);

    // The list of in-progress runs answers something that is no list.
    let w = world(true, Remote::Github);
    w.green();
    w.answer("busy-in_progress", &json!({"message": "Bad credentials"}));
    let head = w.head();
    let message = refusal(&w.rehearse(&[], &[]));
    assert!(message.starts_with("rehearsal: UNKNOWN "), "{message}");
    w.assert_no_answer(&head);
}
