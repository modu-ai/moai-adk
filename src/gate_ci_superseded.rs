//! SPEC-20261130-ci-python-removal: tells a superseded post-merge `ci` run from a failed one
//! (SPEC-20261117-ci-superseded-neutral).
//!
//! On a push to the integration branch each macOS target of `.github/workflows/ci.yml` shares one
//! concurrency group across runs, so a newer merge replaces a macOS job that is still waiting.
//! The replaced job ends `cancelled` and the matrix result reads `cancelled` although no test
//! failed; the newer run carries that merge's macOS result. The check jobs are
//! `ci / <target> / <leg>` and a waiting job's group is `ci-push-<target>-<leg>`
//! (SPEC-20261119-ci-check-set-legs).
//!
//! The state is `superseded` only when every `ci / <target> / <leg>` job passed, except at least
//! one macOS leg job that was cancelled before it started (no runner, no step) with exactly
//! GitHub's concurrency message for its own group. Anything else is `fail`.

use crate::forge::transport::{GhTransport, HttpRequest, Transport};
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

const TARGET_PREFIX: &str = "ci / ";
const NOT_A_JOB: &str = "a job of the live answer is not an object or its name is not a string";

pub struct Verdict {
    /// `superseded` or `fail`.
    pub state: &'static str,
    pub reasons: Vec<String>,
}

impl Verdict {
    pub fn markdown(&self) -> String {
        let mut text = format!("## ci-verdict: {}\n\n", self.state);
        for reason in &self.reasons {
            text.push_str(&format!("- {reason}\n"));
        }
        text
    }
}

fn fail(reasons: Vec<String>) -> Verdict {
    Verdict {
        state: "fail",
        reasons,
    }
}

/// A job's conclusion as the summary spells it.
fn shown(conclusion: Option<&Value>) -> String {
    match conclusion {
        None | Some(Value::Null) => "None".to_string(),
        Some(Value::String(text)) => format!("'{text}'"),
        Some(other) => other.to_string(),
    }
}

/// A macOS leg job replaced while waiting: cancelled, never started, and cancelled with the
/// concurrency message of its own push group. A job that does not report its steps is not known
/// to be unstarted.
fn superseded(job: &Value, target: &str, leg: &str) -> bool {
    let message = format!(
        "Canceling since a higher priority waiting request for ci-push-{target}-{leg} exists"
    );
    let no_runner = job
        .get("runner_name")
        .is_none_or(|runner| runner.is_null() || runner == "");
    target.starts_with("macos-")
        && job["conclusion"] == "cancelled"
        && job["steps"].as_array().is_some_and(Vec::is_empty)
        && no_runner
        && job["annotations"]
            .as_array()
            .is_some_and(|notes| notes.iter().any(|note| *note == message.as_str()))
}

/// The state of one run from its event, its matrix result and its jobs.
pub fn decide(event: &str, check_result: &str, jobs: &Value) -> Verdict {
    if event != "push" {
        return fail(vec![format!(
            "event '{event}': only a push run can be superseded"
        )]);
    }
    if check_result != "cancelled" {
        return fail(vec![format!(
            "matrix result '{check_result}', not 'cancelled'"
        )]);
    }
    let Some(jobs) = jobs.as_array() else {
        return fail(vec!["the run's jobs could not be read".into()]);
    };
    let (mut reasons, mut replaced, mut targets) = (Vec::new(), 0, 0);
    for job in jobs {
        // A job that is no object has no `name` either.
        let Some(name) = job.get("name").and_then(Value::as_str) else {
            return fail(vec!["a job of the run could not be read".into()]);
        };
        let Some(rest) = name.strip_prefix(TARGET_PREFIX) else {
            continue;
        };
        targets += 1;
        let (target, leg) = rest.split_once(" / ").unwrap_or((rest, ""));
        if job["conclusion"] == "success" {
            reasons.push(format!("`{name}`: success"));
        } else if superseded(job, target, leg) {
            replaced += 1;
            reasons.push(format!(
                "`{name}`: replaced while waiting by a newer merge (its result comes from that run)"
            ));
        } else {
            reasons.push(format!(
                "`{name}`: {}, not a superseded wait",
                shown(job.get("conclusion"))
            ));
            return fail(reasons);
        }
    }
    if targets == 0 || replaced == 0 {
        reasons.push("no target was superseded".into());
        return fail(reasons);
    }
    Verdict {
        state: "superseded",
        reasons,
    }
}

/// One read of the GitHub API. Only a 200 with a JSON body is an answer.
fn get<T: Transport>(transport: &T, path: &str) -> Result<Value, String> {
    let url = format!("https://api.github.com/{path}");
    let response = transport.send(&HttpRequest::new("GET", url))?;
    if response.status != 200 {
        return Err(format!("GET {path} answered HTTP {}", response.status));
    }
    response
        .body
        .ok_or_else(|| format!("GET {path} answered no JSON body"))
}

/// The job with the messages of its check-run annotations, read for a cancelled target only.
fn with_annotations<T: Transport>(transport: &T, repo: &str, job: Value) -> Result<Value, String> {
    let Value::Object(mut job) = job else {
        return Err(NOT_A_JOB.into());
    };
    if job.get("name").is_some_and(|name| !name.is_string()) {
        return Err(NOT_A_JOB.into());
    }
    let cancelled_target = job
        .get("name")
        .and_then(Value::as_str)
        .is_some_and(|name| name.starts_with(TARGET_PREFIX))
        && job.get("conclusion").is_some_and(|c| c == "cancelled");
    let mut messages = Vec::new();
    if cancelled_target {
        let id = job
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("a cancelled job has no numeric id")?;
        let path = format!("repos/{repo}/check-runs/{id}/annotations");
        let Value::Array(notes) = get(transport, &path)? else {
            return Err(format!("the answer of {path} is not a list"));
        };
        for note in notes {
            let Value::Object(note) = note else {
                return Err(format!("an annotation of {path} is not an object"));
            };
            messages.push(note.get("message").cloned().unwrap_or_else(|| json!("")));
        }
    }
    job.insert("annotations".into(), Value::Array(messages));
    Ok(Value::Object(job))
}

/// The jobs of one run attempt, one page of 100.
fn fetch_jobs<T: Transport>(
    transport: &T,
    repo: &str,
    run: &str,
    attempt: &str,
) -> Result<Value, String> {
    let path = format!("repos/{repo}/actions/runs/{run}/attempts/{attempt}/jobs?per_page=100");
    let mut answer = get(transport, &path)?;
    let Some(Value::Array(jobs)) = answer.get_mut("jobs").map(Value::take) else {
        return Err(format!("the answer of {path} has no `jobs` list"));
    };
    jobs.into_iter()
        .map(|job| with_annotations(transport, repo, job))
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

fn live_jobs() -> Result<Value, String> {
    let named =
        |variable: &str| std::env::var(variable).map_err(|_| format!("{variable} is not set"));
    let repo = named("GITHUB_REPOSITORY")?;
    let run = named("GITHUB_RUN_ID")?;
    let attempt = named("GITHUB_RUN_ATTEMPT")?;
    fetch_jobs(&GhTransport::from_env()?, &repo, &run, &attempt)
}

fn file_jobs(path: &Path) -> Result<Value, String> {
    let text =
        std::fs::read(path).map_err(|e| format!("the jobs file cannot be read: {}", e.kind()))?;
    serde_json::from_slice(&text).map_err(|_| "the jobs file is not JSON".into())
}

/// The run's jobs, from `file` or else from GitHub.
pub fn read_jobs(file: Option<&Path>) -> Result<Value, String> {
    file.map_or_else(live_jobs, file_jobs)
        .map_err(|why| format!("ci-verdict: the run's jobs could not be read ({why})"))
}

/// Appends `text` to the file the runner names in `variable`; unset or empty names no file.
pub fn append_step_file(variable: &str, text: &str) -> Result<(), String> {
    let Some(path) = std::env::var_os(variable).filter(|path| !path.is_empty()) else {
        return Ok(());
    };
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|e| format!("cannot write {variable} ({})", e.kind()))
}
