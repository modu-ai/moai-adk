//! SPEC-20261130-ci-python-removal: summary and verdict of one candidate verification.
//!
//! `.github/workflows/candidate.yml` runs the check set on the supported platforms
//! (SPEC-20261117-supported-platforms) for one pinned commit, and its last job judges the
//! `needs` record. The verdict is PASS only when the pin job and every target ended `success`,
//! each reports the commit the run was pinned to, and each ran tests: `tests_run` is a positive
//! number and `tests_passed` equals it. A target that only compiled has no tests, so it cannot
//! pass, and anything unreadable fails.

use crate::gate::is_full_sha;
use serde_json::Value;

pub const TARGETS: [&str; 3] = ["linux-x86_64", "macos-arm64", "windows-x86_64"];

pub struct Summary {
    pub pass: bool,
    pub markdown: String,
}

/// A short, single-line, table-safe rendering of an untrusted value: its first 60 characters,
/// with `|` and everything that is not printable ASCII as `?`.
fn clean(text: &str) -> String {
    text.chars()
        .take(60)
        .map(|c| {
            if (c == ' ' || c.is_ascii_graphic()) && c != '|' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

fn cleaned(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "None".to_string(),
        Some(Value::String(text)) => clean(text),
        Some(other) => clean(&other.to_string()),
    }
}

/// A count is a string of ASCII digits, of any size: its digits without leading zeros, so zero
/// is the empty string. Anything else is no count.
fn count(value: Option<&Value>) -> Option<&str> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
        .map(|text| text.trim_start_matches('0'))
}

fn output<'a>(entry: Option<&'a Value>, name: &str) -> Option<&'a Value> {
    entry?.get("outputs")?.get(name)
}

fn is_commit(value: Option<&Value>, expected: &str) -> bool {
    value.and_then(Value::as_str) == Some(expected)
}

/// The verdict of the `needs` record for the commit the run was pinned to.
pub fn judge(needs: &Value, expected: &str) -> Summary {
    let mut problems = Vec::new();
    if !is_full_sha(expected) {
        problems.push("the run's commit is not a 40-character lowercase hex SHA".to_string());
    }

    let pin = needs.get("pin");
    let pin_sha = output(pin, "sha");
    if !pin.is_some_and(|pin| pin["result"] == "success") {
        problems.push("pin: did not succeed".to_string());
    } else if !is_commit(pin_sha, expected) {
        problems.push(format!(
            "pin: reports {}, the run is {}",
            cleaned(pin_sha),
            clean(expected)
        ));
    }

    let mut rows = Vec::new();
    for target in TARGETS {
        let Some(entry) = needs.get(target).filter(|entry| entry.is_object()) else {
            problems.push(format!("{target}: missing"));
            rows.push(format!("| {target} | missing | - | - | - | - |"));
            continue;
        };
        let result = entry.get("result");
        let [sha, run, passed, skipped] = ["sha", "tests_run", "tests_passed", "tests_skipped"]
            .map(|name| output(Some(entry), name));
        if result.and_then(Value::as_str) != Some("success") {
            problems.push(format!(
                "{target}: result '{}', not success",
                cleaned(result)
            ));
        }
        if !is_commit(sha, expected) {
            problems.push(format!(
                "{target}: checked out {}, the run is {}",
                cleaned(sha),
                clean(expected)
            ));
        }
        match count(run) {
            None | Some("") => problems.push(format!(
                "{target}: no tests ran (tests_run='{}') - compiling is not a pass",
                cleaned(run)
            )),
            Some(ran) if count(passed) != Some(ran) => problems.push(format!(
                "{target}: {} of {ran} tests passed",
                cleaned(passed)
            )),
            Some(_) => {}
        }
        rows.push(format!(
            "| {target} | {} | {} | {} | {} | {} |",
            cleaned(result),
            cleaned(sha),
            cleaned(run),
            cleaned(passed),
            cleaned(skipped)
        ));
    }

    let pass = problems.is_empty();
    let heading = if is_full_sha(expected) {
        expected
    } else {
        "(unreadable)"
    };
    let mut markdown = format!(
        "## candidate {heading}\n\n| target | result | commit | tests run | passed | skipped |\n| --- | --- | --- | --- | --- | --- |\n"
    );
    for row in rows {
        markdown.push_str(&row);
        markdown.push('\n');
    }
    markdown.push('\n');
    if pass {
        markdown.push_str("verdict: PASS - three targets, one commit, tests run on each\n");
    } else {
        markdown.push_str("verdict: FAIL\n\n");
        for problem in problems {
            markdown.push_str(&format!("- {problem}\n"));
        }
    }
    Summary { pass, markdown }
}

/// The FAIL of a run whose record could not be read at all.
pub fn unreadable(why: &str) -> Summary {
    Summary {
        pass: false,
        markdown: format!("## candidate\n\nverdict: FAIL\n\n- {why}\n"),
    }
}
