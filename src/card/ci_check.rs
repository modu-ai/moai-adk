//! What `moai card ci-check` does (SPEC-20261210-card-check-actions): the lane's card check on
//! GitHub Actions, with the local `moai check affected --card` as the fallback.
//!
//! As this session, holding the card at its generation, and only when the project setting
//! `work_flow.card_check` is `actions` (REQ-7): the command computes `head` and `base`, pushes
//! HEAD to `candidate/<card>-<head12>-from-<base12>` (the branch name carries the range, D-1; one
//! name per card, no re-push when the remote holds it, D-3; a plain push, never force), waits for
//! the workflow run of that head, downloads the run's artifacts and writes
//! `target/check-affected-<head12>/summary.txt` with the run's summary line and
//! ` runner=actions-linux` before its `result=` word (D-2), so `card submit` and `card
//! land-batch` read it unchanged. When the run ends the pushed branch is deleted, pass or fail
//! (REQ-4). When the workflow file is absent from the pushed tree, no run appears within the
//! startup window, the run ends without a usable receipt, GitHub cannot be reached, or the wait
//! passes `--timeout`, the command says so, deletes the branch and runs the local check instead
//! (REQ-5); the fallback's receipt carries no runner word. No PASS is recorded without a receipt
//! from either path, and only a lane session (the session registry's `agent` mode, D-6) may run
//! the command at all.
//!
//! The wait polls the run list through the forge transport (a `gh api` subprocess) and the clock
//! is injected, so what the tests check about time is a count and not a measure. The judgement of
//! a run list, a branch name, a remote listing and a receipt line is a pure function here, tested
//! without git, GitHub or the registry.
//!
//! With `--os win|mac|all` the command hands the range to `ci_check_os` after the same checks
//! (SPEC-20261211-candidate-os-check): the Windows and macOS run of that module's workflow, its
//! own branch name and result files, and no local fallback.

pub mod rehearsal;

use super::input;
use super::ready_receipt::write_summary;
use super::run_record;
use crate::forge::policy::Clock;
use crate::forge::transport::{GhTransport, HttpRequest, Transport};
use crate::ledger::{self, LedgerError};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

/// The pushed branch's prefix: the one form a lane may push (REQ-3 adds the push-guard
/// exception; this command creates its names under it).
pub const BRANCH_PREFIX: &str = "candidate/";

/// The workflow file the pushed tree must carry for a run to exist (REQ-1); its absence is the
/// first fallback trigger (REQ-5).
pub const WORKFLOW_FILE: &str = ".github/workflows/candidate.yml";

/// The run name that matches: the candidate workflow's `name:` when it sets one, or the run name
/// GitHub gives an unnamed workflow (its file path).
///
/// @cc:careful this is the contract with `.github/workflows/candidate.yml` (a later slice of
/// SPEC-20261210-card-check-actions): the workflow must trigger on `candidate/**` pushes and its
/// run must be named `candidate card check` (its `name:` key) — an unnamed one is matched by its
/// `path` too. A mismatch never fabricates a receipt: the wait ends in the startup window and
/// the command falls back to the local check (REQ-5).
pub const WORKFLOW_NAME: &str = "candidate card check";

/// The runner word the Actions receipt carries (D-2): inserted before the summary's `result=`
/// word; the local fallback's line has none.
pub const RUNNER_WORD: &str = "runner=actions-linux";

/// `--timeout` when it is not given, in minutes.
pub const TIMEOUT_DEFAULT_MINS: u64 = 30;
/// The longest `--timeout`, in minutes.
pub const TIMEOUT_MAX_MINS: u64 = 120;
/// How long a wait without a matching run falls back at (REQ-5): no run inside it means the
/// workflow never started, and waiting longer would only pass the timeout.
pub const STARTUP_WINDOW_SECS: u64 = 90;
/// The pause between two polls of the run list.
const POLL_EVERY_SECS: u64 = 15;
/// How many polls in a row may fail before the run source counts as unreachable (REQ-5).
const MAX_POLL_FAILURES: u32 = 3;
/// The most bytes of a downloaded receipt summary; a larger file is not one line.
const MAX_SUMMARY_BYTES: u64 = 4096;
/// How deep the summary finder walks into the downloaded artifacts.
const SUMMARY_DEPTH: usize = 8;
/// The folder of the receipt folder that holds the downloaded run artifacts.
const DOWNLOAD_DIR: &str = "actions-artifacts";
/// The remote the push goes to: the one the card's candidate branch lives on. The landing's
/// push-remote rules do not apply to a `candidate/**` name.
const REMOTE: &str = "origin";

/// `--timeout` in minutes, 1 to [`TIMEOUT_MAX_MINS`]. The command line uses it as its parser, so
/// a value it refuses is a usage error before anything is read.
pub fn timeout_arg(text: &str) -> Result<u64> {
    match text.trim().parse::<u64>() {
        Ok(n) if (1..=TIMEOUT_MAX_MINS).contains(&n) => Ok(n),
        _ => Err(format!("write minutes from 1 to {TIMEOUT_MAX_MINS}")),
    }
}

pub(super) fn short(rev: &str) -> &str {
    rev.get(..12).unwrap_or(rev)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

fn refused(why: impl std::fmt::Display) -> String {
    format!("card ci-check refused: {why}")
}

/// The branch a lane pushes for this card, head and base (D-1, D-3): the range the workflow
/// checks is read from the name, so one card pushes one name and no commit is rewritten.
pub fn branch_name(card: &str, head: &str, base: &str) -> String {
    format!(
        "{BRANCH_PREFIX}{}-{}-from-{}",
        card,
        short(head),
        short(base)
    )
}

/// Whether the remote's `git ls-remote --heads` output already holds `branch` (D-3): a line
/// `<sha>\trefs/heads/<branch>`; any other branch, or none, is no.
pub fn branch_on_remote(ls_remote: &str, branch: &str) -> bool {
    let full = format!("refs/heads/{branch}");
    ls_remote
        .lines()
        .any(|l| l.split_once('\t').is_some_and(|(_, r)| r.trim() == full))
}

/// The run of `runs` the wait follows: one whose `name` is [`WORKFLOW_NAME`] or whose `path` is
/// [`WORKFLOW_FILE`] (an unnamed workflow's run keeps the file path), the newest by id when
/// several match. `None` when none does.
pub fn pick_run<'a>(
    runs: &'a [Value],
    workflow_name: &str,
    workflow_file: &str,
) -> Option<&'a Value> {
    runs.iter()
        .filter(|run| {
            run["name"].as_str() == Some(workflow_name)
                || run["path"].as_str() == Some(workflow_file)
        })
        .max_by_key(|run| run["id"].as_u64().unwrap_or(0))
}

/// The summary line with ` <runner>` inserted before its one `result=` word (D-2): every other
/// field stays where the run wrote it, so the consumers of the local receipt read the line
/// unchanged. `Err` says in words what the line breaks: it must be one line, its first word
/// `check-affected`, and it must carry exactly one `result=` word.
///
/// @cc:proves the runner word's value is not a number, so `ready_receipt::passed_run_base` reads
/// it as no step's exit code and the READY and landing gates accept the line as a receipt.
pub fn insert_runner_word(line: &str, runner: &str) -> Result<String> {
    let line = line.trim_end();
    if line.is_empty() || line.contains('\n') {
        return Err("not one line".to_string());
    }
    let words: Vec<&str> = line.split(' ').collect();
    if words.first() != Some(&"check-affected") {
        return Err("not a check-affected summary line".to_string());
    }
    let mut found = words.iter().filter(|w| w.starts_with("result="));
    if found.next().is_none() {
        return Err("has no result word".to_string());
    }
    if found.next().is_some() {
        return Err("has more than one result word".to_string());
    }
    let at = words.iter().position(|w| w.starts_with("result=")).unwrap();
    let mut out = words;
    out.insert(at, runner);
    Ok(out.join(" "))
}

/// What a poll of the run list ends in.
#[derive(Debug)]
pub(super) enum Stop {
    /// A matching run of the head ended; its receipt decides, pass or fail.
    Completed { run: Value, conclusion: String },
    /// No matching run appeared within the startup window (REQ-5).
    NoRun { why: String },
    /// A matching run appeared but never ended inside `--timeout` (REQ-5).
    TimedOut { why: String },
    /// GitHub could not be asked (REQ-5).
    Unreachable { why: String },
}

impl Stop {
    /// The word a run record closes with.
    pub(super) fn word(&self) -> &'static str {
        match self {
            Stop::Completed { .. } => "completed",
            Stop::NoRun { .. } => "no_run",
            Stop::TimedOut { .. } => "timed_out",
            Stop::Unreachable { .. } => "unreachable",
        }
    }
}

/// Polls the run list of `head` until a matching run ends, the startup window passes without
/// one, the deadline passes, or the source goes dead. One poll at once, then one every
/// [`POLL_EVERY_SECS`], the last one at the deadline; a failed poll never sleeps past it.
fn wait_for_run<T: Transport, C: Clock>(
    transport: &T,
    clock: &C,
    owner: &str,
    repo: &str,
    head: &str,
    start: i64,
    timeout_secs: u64,
) -> Stop {
    wait_for_named_run(
        transport,
        clock,
        owner,
        repo,
        head,
        start,
        timeout_secs,
        (WORKFLOW_NAME, WORKFLOW_FILE),
    )
}

/// [`wait_for_run`] for the run of any one workflow: `workflow` is the run name and the file path
/// the matching run carries (the OS card check of SPEC-20261211-candidate-os-check waits for its
/// own workflow through this).
#[allow(clippy::too_many_arguments)]
pub(super) fn wait_for_named_run<T: Transport, C: Clock>(
    transport: &T,
    clock: &C,
    owner: &str,
    repo: &str,
    head: &str,
    start: i64,
    timeout_secs: u64,
    workflow: (&str, &str),
) -> Stop {
    let (workflow_name, workflow_file) = workflow;
    let url = format!(
        "https://api.github.com/repos/{owner}/{repo}/actions/runs?head_sha={head}&per_page=100"
    );
    let startup_end = start + STARTUP_WINDOW_SECS.min(timeout_secs) as i64;
    let deadline = start + timeout_secs as i64;
    let mut failures = 0u32;
    let mut last_why = String::new();
    let mut seen = false;
    loop {
        let request = HttpRequest::new("GET", &url);
        let runs: Option<Vec<Value>> = match transport.send(&request) {
            Ok(resp) if resp.status == 200 => resp
                .body
                .as_ref()
                .and_then(|b| b.get("workflow_runs"))
                .and_then(Value::as_array)
                .cloned(),
            Ok(resp) => {
                failures += 1;
                last_why = format!("the run list answered HTTP {}", resp.status);
                None
            }
            Err(why) => {
                failures += 1;
                last_why = why;
                None
            }
        };
        let now = clock.now();
        if let Some(runs) = runs {
            failures = 0;
            if let Some(run) = pick_run(&runs, workflow_name, workflow_file) {
                seen = true;
                if run["status"].as_str() == Some("completed") {
                    return Stop::Completed {
                        run: run.clone(),
                        conclusion: run["conclusion"].as_str().unwrap_or("unknown").to_string(),
                    };
                }
            }
            if !seen && now >= startup_end {
                return Stop::NoRun {
                    why: format!(
                        "no workflow run named `{workflow_name}` (or from `{workflow_file}`) \
                         appeared for the pushed head within {} s",
                        now - start
                    ),
                };
            }
        } else if failures >= MAX_POLL_FAILURES {
            return Stop::Unreachable { why: last_why };
        }
        if now >= deadline {
            return Stop::TimedOut {
                why: if seen {
                    format!(
                        "the run of the pushed head did not end within {} s ({last_why})",
                        now - start
                    )
                } else {
                    format!("the wait passed its timeout ({last_why})")
                },
            };
        }
        clock.sleep(POLL_EVERY_SECS.min((deadline - now).max(1) as u64));
    }
}

/// One git command in `project`, run the way the card commands run git.
pub(super) fn git(
    project: &Path,
    args: &[&str],
) -> std::result::Result<std::process::Output, String> {
    let program = std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string());
    let mut cmd = Command::new(program);
    crate::identity::scrub_git_env(&mut cmd);
    cmd.arg("--no-optional-locks")
        .arg("-C")
        .arg(project)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("git could not run: {e}"))
}

/// One git command whose output the caller reads, or its failure in words.
pub(super) fn git_ok(project: &Path, args: &[&str]) -> Result<String> {
    let out = git(project, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Whether the pushed tree holds [`WORKFLOW_FILE`] (REQ-5): git's own verdict on the commit.
fn workflow_file_in_tree(project: &Path, head: &str) -> Result<bool> {
    file_in_tree(project, head, WORKFLOW_FILE)
}

/// Whether `head`'s tree holds `path`: git's own verdict on the commit.
pub(super) fn file_in_tree(project: &Path, head: &str, path: &str) -> Result<bool> {
    let out = git(project, &["cat-file", "-e", &format!("{head}:{path}")])?;
    Ok(out.status.success())
}

/// The owner and repo of `origin`, as GitHub's API names them. `Err` names why they cannot be
/// read: the reason of a fallback, never a refusal.
pub(super) fn owner_repo(project: &Path) -> std::result::Result<(String, String), String> {
    let url = git_ok(project, &["remote", "get-url", "origin"])?;
    crate::claim_verify::github_owner_repo(&url).ok_or_else(|| {
        "origin is not a github.com remote, so the Actions run of the pushed head cannot be read"
            .to_string()
    })
}

/// The pushed branch's state on [`REMOTE`]: `Ok(Some(sha))` when it is there, `Ok(None)` when it
/// is not, `Err` when the remote could not be reached at all.
pub(super) fn remote_branch(project: &Path, branch: &str) -> Result<Option<String>> {
    let out = git(
        project,
        &[
            "ls-remote",
            "--heads",
            "--",
            REMOTE,
            &format!("refs/heads/{branch}"),
        ],
    )?;
    if !out.status.success() {
        return Err(format!(
            "git ls-remote failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let full = format!("refs/heads/{branch}");
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.split_once('\t'))
        .filter(|(_, r)| r.trim() == full)
        .map(|(sha, _)| sha.trim().to_string()))
}

/// One push of HEAD to `refs/heads/<branch>` (a plain push; no force flag anywhere), read from
/// git's porcelain output like the landing's copy: `('!', why)` is a refused or failed push,
/// any other flag a created or updated ref.
pub(super) fn push_head(project: &Path, branch: &str) -> Result<(char, String)> {
    push_rev(project, "HEAD", branch)
}

/// [`push_head`] for any commit `rev` of the repository: the landing gate pushes the join commit,
/// which no checkout holds as HEAD (SPEC-20261212-land-gate-ci REQ-1).
pub(super) fn push_rev(project: &Path, rev: &str, branch: &str) -> Result<(char, String)> {
    let spec = format!("{rev}:refs/heads/{branch}");
    let out = git(
        project,
        &[
            "push",
            "--porcelain",
            "--no-follow-tags",
            "--",
            REMOTE,
            &spec,
        ],
    )?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        let mut chars = line.chars();
        if let (Some(flag), Some('\t')) = (chars.next(), chars.next()) {
            if " *+=-!".contains(flag) {
                let summary = line.rsplit_once('\t').map(|(_, s)| s.trim()).unwrap_or("");
                return Ok((flag, summary.to_string()));
            }
        }
    }
    if out.status.success() {
        return Ok((' ', String::new()));
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let why = stderr
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or(&stderr);
    Ok(('!', why.trim().to_string()))
}

/// Deletes the pushed `candidate/**` branch (REQ-4): the branch is this card's own name, so the
/// lane may remove it whatever the run answered. `Err` names what git answered, and the caller
/// records the failure without making it the verdict.
pub(super) fn delete_branch(project: &Path, branch: &str) -> Result<()> {
    let out = git(
        project,
        &["push", "--porcelain", "--delete", "--", REMOTE, branch],
    )?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(stderr
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or(&stderr)
            .trim()
            .to_string())
    }
}

/// `target/check-affected-<head12>/` of the worktree: the folder the local receipt and the
/// Actions receipt both live in.
pub(super) fn receipt_dir(project: &Path, head: &str) -> PathBuf {
    project
        .join("target")
        .join(format!("check-affected-{}", short(head)))
}

/// Downloads the run's artifacts with the same `gh` the forge transport uses. Everything the
/// workflow uploaded lands under `out` (one subfolder per artifact), and the step logs stay
/// there (REQ-2).
pub(super) fn download_artifacts(
    gh_bin: &str,
    owner: &str,
    repo: &str,
    run_id: u64,
    out: &Path,
) -> Result<()> {
    download_artifacts_named(gh_bin, owner, repo, run_id, None, out)
}

/// [`download_artifacts`] for one artifact by its name: a rehearsal run holds the release
/// archives too, and the p0 fast path needs the Linux job's summary only
/// (SPEC-20261217-release-rehearsal REQ-16).
pub(super) fn download_artifacts_named(
    gh_bin: &str,
    owner: &str,
    repo: &str,
    run_id: u64,
    name: Option<&str>,
    out: &Path,
) -> Result<()> {
    fs::create_dir_all(out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    let mut args = vec![
        "run".to_string(),
        "download".to_string(),
        run_id.to_string(),
        "--repo".to_string(),
        format!("{owner}/{repo}"),
        "--dir".to_string(),
        out.to_string_lossy().into_owned(),
    ];
    if let Some(name) = name {
        args.push("--name".to_string());
        args.push(name.to_string());
    }
    let output = Command::new(gh_bin)
        .args(&args)
        .current_dir(out)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("cannot start {gh_bin} run download: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = crate::forge::transport::redact(&String::from_utf8_lossy(&output.stderr));
    Err(format!(
        "gh run download {} failed: {}",
        run_id,
        stderr.chars().take(200).collect::<String>().trim()
    ))
}

/// The one `check-affected` summary line among the downloaded artifacts: a regular (never a
/// linked) `summary.txt` under `out`. `Err` names what was found instead.
pub(super) fn find_summary(out: &Path) -> Result<String> {
    let mut found = None;
    let mut why = format!("{} holds no summary.txt", out.display());
    walk_summaries(out, 0, &mut found, &mut why);
    found.ok_or(why)
}

fn walk_summaries(dir: &Path, depth: usize, found: &mut Option<String>, why: &mut String) {
    if found.is_some() || depth > SUMMARY_DEPTH {
        return;
    }
    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) => {
            *why = format!("{} cannot be read ({e})", dir.display());
            return;
        }
    };
    let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue; // a link at an artifact's place sends the read somewhere else
        }
        if meta.is_dir() {
            walk_summaries(&path, depth + 1, found, why);
        } else if path.file_name().is_some_and(|n| n == "summary.txt") {
            if meta.len() > MAX_SUMMARY_BYTES {
                *why = format!("{} is larger than a receipt line", path.display());
                continue;
            }
            match fs::read(&path).and_then(|b| {
                String::from_utf8(b).map_err(|_| {
                    std::io::Error::new(std::io::ErrorKind::InvalidData, "not UTF-8 text")
                })
            }) {
                Ok(text) => *found = Some(text),
                Err(e) => *why = format!("{} cannot be read ({e})", path.display()),
            }
            if found.is_some() {
                return;
            }
        }
    }
}

/// The receipt of one completed run (D-2): the artifacts are downloaded, the summary line is
/// found and read into the local shape with [`RUNNER_WORD`] before its result word, and the line
/// must name this head. The step logs stay in the folder. `Err` is the fallback trigger.
fn build_receipt(
    gh_bin: &str,
    owner: &str,
    repo: &str,
    run_id: u64,
    conclusion: &str,
    out: &Path,
    head: &str,
) -> Result<String> {
    // The artifacts go to a folder of their own that this call empties first, so the summary
    // read is always the run's: a receipt that an earlier local check left in `out` is never
    // taken for it.
    let downloaded = out.join(DOWNLOAD_DIR);
    if downloaded.exists() {
        fs::remove_dir_all(&downloaded)
            .map_err(|e| format!("cannot clear {}: {e}", downloaded.display()))?;
    }
    download_artifacts(gh_bin, owner, repo, run_id, &downloaded)?;
    let summary = find_summary(&downloaded)?;
    let line = insert_runner_word(&summary, RUNNER_WORD)?;
    // A run that did not succeed never yields a PASS receipt.
    if conclusion != "success" && line.split(' ').any(|w| w == "result=PASS") {
        return Err(format!(
            "the run {run_id} concluded `{conclusion}` but its summary says result=PASS"
        ));
    }
    let named = line
        .split(' ')
        .find_map(|w| w.strip_prefix("head="))
        .unwrap_or_default();
    if named != short(head) {
        return Err(format!(
            "the run's summary names head {named}, not {}",
            short(head)
        ));
    }
    write_summary(out, &line)?;
    Ok(line)
}

/// The receipt folder's summary, read back after the local check wrote it.
fn read_receipt_line(out: &Path) -> Option<String> {
    let text = fs::read_to_string(out.join(super::ready_receipt::SUMMARY_FILE)).ok()?;
    let line = text.trim_end().to_string();
    (!line.is_empty()).then_some(line)
}

/// The local check the fallback runs, exactly as `card submit` runs it: this program (or the
/// debug build's test program) with the session id unset, in the worktree, its output in the
/// receipt folder's log. The exit code.
fn run_local_check(
    project: &Path,
    base: &str,
    head: &str,
    out: &Path,
    check_cmd: Option<&Path>,
) -> Result<i32> {
    let log = out.join("local-check.log");
    let open = |f: std::io::Error| format!("cannot write {}: {f}", log.display());
    let file = fs::File::create(&log).map_err(open)?;
    let err = file.try_clone().map_err(open)?;
    let (program, args): (String, Vec<String>) = match check_cmd {
        // The seam of the tests: `<program> <worktree> <base> <head> <out folder>`, as the
        // check seam of `card submit`.
        Some(program) => (
            program.to_string_lossy().into_owned(),
            vec![
                project.to_string_lossy().into_owned(),
                base.to_string(),
                head.to_string(),
                out.to_string_lossy().into_owned(),
            ],
        ),
        None => (
            std::env::current_exe()
                .map_err(|e| format!("cannot find this program to run a check: {e}"))?
                .to_string_lossy()
                .into_owned(),
            vec![
                "check".to_string(),
                "affected".to_string(),
                "--card".to_string(),
                format!("{base}..{head}"),
                "--dir".to_string(),
                project.to_string_lossy().into_owned(),
            ],
        ),
    };
    let mut cmd = Command::new(&program);
    cmd.args(&args)
        .current_dir(project)
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(err);
    // The rules say the check runs with the session id unset (the shape `card submit` runs).
    cmd.env_remove("CLAUDE_CODE_SESSION_ID");
    match cmd.status() {
        Ok(status) => Ok(status.code().unwrap_or(1)),
        Err(e) => {
            let _ = fs::remove_file(&log);
            Err(format!("cannot start {program}: {e}"))
        }
    }
}

/// What `card ci-check` was asked, after the command line read it.
pub struct CiCheckRequest<'a> {
    /// `C-<n>`; a `#<source number>` is refused (name the card by its C-number).
    pub card: &'a str,
    /// The generation `take` or `handoff` answered with; the card must be held by this session
    /// at it.
    pub generation: i64,
    /// The longest wait for the run, in minutes (1 to [`TIMEOUT_MAX_MINS`]).
    pub timeout_minutes: u64,
    /// `--base`: the range start, 40-hex or a branch name; `None` takes the merge base with the
    /// profile's integration branch.
    pub base: Option<&'a str>,
    /// The debug build's test program that stands in for the local `check affected` of the
    /// fallback (`<program> <worktree> <base> <head> <out folder>`); a release build takes none.
    pub check_cmd: Option<&'a Path>,
    /// `--os`: the operating systems whose card check runs on a pushed `candidate/os-…` branch
    /// (SPEC-20261211-candidate-os-check); empty keeps the Linux card check.
    pub os: &'a [super::ci_check_os::OsKind],
    /// `--rehearsal`: push HEAD to `candidate/release-dry-<head12>` and wait for the release
    /// rehearsal run (SPEC-20261217-release-rehearsal); no local fallback.
    pub rehearsal: bool,
}

/// The lane mode the registry records for this session: `Some("agent")` only when a live entry
/// names this session (its own id or a previous one of the same lane) and its mode is exactly
/// `agent` (D-6). `Some("leader")` names a leader entry, which is refused like no entry; an
/// entry without a mode proves no lane. `Ok(None)` when no live entry names it; an unreadable
/// registry is an error, never a "no".
pub(crate) fn lane_mode(
    project: &Path,
    session: &str,
    now: i64,
) -> std::result::Result<Option<&'static str>, String> {
    let entries = crate::lane_registry::session_entries(project)?;
    let modes: Vec<&str> = entries
        .iter()
        .filter(|e| {
            (e.session.as_deref() == Some(session)
                || e.previous_sessions.iter().any(|s| s == session))
                && e.lease_until > now
        })
        .filter_map(|e| e.mode.as_deref())
        .collect();
    Ok(if modes.contains(&"leader") {
        Some("leader")
    } else if modes.contains(&"agent") {
        Some("agent")
    } else {
        None
    })
}

/// Whether any live entry that names this session holds the mode `agent`, whatever other mode
/// an entry of the same session holds. The push guard uses this reading, so a lane that also
/// writes a `leader` entry for its own session id is still a lane. An unreadable registry is an
/// error, never a "no".
pub(crate) fn lane_entry_live(
    project: &Path,
    session: &str,
    now: i64,
) -> std::result::Result<bool, String> {
    let entries = crate::lane_registry::session_entries(project)?;
    Ok(entries.iter().any(|e| {
        (e.session.as_deref() == Some(session) || e.previous_sessions.iter().any(|s| s == session))
            && e.lease_until > now
            && e.mode.as_deref() == Some("agent")
    }))
}

/// The `work_flow.card_check` and `work_flow.integration_branch` of the project profile, read
/// from the raw profile bytes: a missing (or unreadable) profile is the default `false` and no
/// branch. `true` only when the setting is exactly `actions`.
///
/// @cc:careful the setting is read from the bytes, not through `profile::read_profile`:
/// `WorkFlowSettings` refuses unknown fields (`deny_unknown_fields`) until the profile slice of
/// this SPEC adds `card_check`, so a parsed read would refuse every profile that carries the
/// key. The raw read keeps this slice working before and after that slice.
pub(crate) fn card_check_setting(bytes: Option<&[u8]>) -> (bool, Option<String>) {
    let Some(value) = bytes.and_then(|b| serde_json::from_slice::<Value>(b).ok()) else {
        return (false, None);
    };
    let work = value.get("work_flow");
    let actions = work
        .and_then(|w| w.get("card_check"))
        .and_then(Value::as_str)
        .is_some_and(|v| v == "actions");
    let branch = work
        .and_then(|w| w.get("integration_branch"))
        .and_then(Value::as_str)
        .filter(|b| !b.trim().is_empty())
        .map(str::to_string);
    (actions, branch)
}

/// The project profile's raw bytes, when there is one to read.
///
/// @cc:careful the tracked `.moai/project.yaml` is read first. The generation marker
/// (`.moai/moai.json`) is ignored by git, so a lane worktree has none and the state folder
/// resolves to the earlier `.moai-cli`, whose tracked profile carries no `work_flow` setting;
/// reading only that path would never see `card_check`. Only when `.moai/project.yaml` is absent
/// does the state folder's own resolution decide, as before. The resolution itself is not changed
/// here: other commands depend on it.
pub(crate) fn profile_bytes(project: &Path) -> Option<Vec<u8>> {
    fs::read(
        project
            .join(crate::state_root::MOAI_DIR)
            .join("project.yaml"),
    )
    .or_else(|_| fs::read(crate::state_root::path(project, "project.yaml")))
    .ok()
}

/// The tail of every Actions stop that is a fallback: the branch goes (REQ-4) when it is on the
/// remote, the fixed sentence names the fallback, and the local check decides the answer.
#[allow(clippy::too_many_arguments)]
fn fallback_from_actions(
    project: &Path,
    req: &CiCheckRequest,
    card: &str,
    card_id: i64,
    head: &str,
    base: &str,
    branch: &str,
    on_remote: bool,
    reason: &str,
) -> Result<Value> {
    if on_remote {
        let _ = delete_branch(project, branch);
    }
    eprintln!(
        "moai: {reason}; running the local check instead (REQ-5 of \
         SPEC-20261210-card-check-actions)"
    );
    fallback(
        project, req, card, card_id, head, base, branch, on_remote, reason,
    )
}

/// The fallback (REQ-5): the local `moai check affected --card <base>..<head>` runs in the
/// worktree with the session id unset, and its receipt lands in the same folder; the line
/// carries no runner word. A PASS answers, anything else is the command's failure with the
/// receipt line quoted.
#[allow(clippy::too_many_arguments)]
fn fallback(
    project: &Path,
    req: &CiCheckRequest,
    card: &str,
    card_id: i64,
    head: &str,
    base: &str,
    branch: &str,
    pushed: bool,
    reason: &str,
) -> Result<Value> {
    let out = receipt_dir(project, head);
    fs::create_dir_all(&out)
        .map_err(|e| refused(format!("cannot create {}: {e}", out.display())))?;
    let exit = run_local_check(project, base, head, &out, req.check_cmd)?;
    let line = read_receipt_line(&out);
    let passed = line
        .as_deref()
        .is_some_and(|l| l.split(' ').any(|w| w == "result=PASS"));
    if exit == 0 && passed {
        Ok(json!({
            "action": "ci-check",
            "card": card, "card_id": card_id,
            "head": head, "base": base, "branch": branch,
            "pushed": pushed,
            "outcome": "fallback", "runner": "local",
            "summary": line,
            "receipt": out.join(super::ready_receipt::SUMMARY_FILE).to_string_lossy(),
            "fallback_reason": reason,
            "writes": true,
        }))
    } else {
        Err(match line {
            Some(l) => format!(
                "card ci-check: the local check ended with exit {exit} and its receipt does not \
                 say PASS: {l}"
            ),
            None => format!(
                "card ci-check: the local check ended with exit {exit} and left no receipt in {}",
                out.display()
            ),
        })
    }
}

/// `card ci-check <card> --generation <g> [--timeout <minutes>] [--base <40hex|branch>]`: push
/// this card's HEAD to its `candidate/**` branch, wait for the workflow run of that head, and
/// leave the run's receipt in the worktree in the local shape (D-2); fall back to the local
/// check when the Actions path does not answer (REQ-5). The guard clauses refuse, in order, a
/// session without an id, a session that is no live lane (D-6), a card not held by this session
/// at `--generation`, and, without `--os`, a project whose `work_flow.card_check` is not
/// `actions` (REQ-7); a `--os` run does not read that setting.
pub fn run(project: &Path, home: &Path, req: &CiCheckRequest) -> Result<Value> {
    if !(1..=TIMEOUT_MAX_MINS).contains(&req.timeout_minutes) {
        return Err(refused(format!(
            "--timeout must be 1 to {TIMEOUT_MAX_MINS} minutes"
        )));
    }
    let timeout_secs = req.timeout_minutes * 60;
    // (a) The session must be a lane (D-6): the id the host set, live in the registry, `agent`.
    let Some(session) = crate::lane_registry::running_session() else {
        return Err(refused(
            "this session has no host session id, and only a lane session may push a candidate \
             branch; a host sets CLAUDE_CODE_SESSION_ID or CODEX_THREAD_ID for the session it starts",
        ));
    };
    match lane_mode(project, &session, now_secs()) {
        Err(e) => return Err(refused(format!("the session registry cannot be read: {e}"))),
        Ok(Some(mode)) if mode != "agent" => {
            return Err(refused(format!(
                "only a lane session may run the card check on GitHub Actions, and this session \
                 is registered as `{mode}`, not a lane (D-6 of SPEC-20261210-card-check-actions)"
            )))
        }
        Ok(None) => {
            return Err(refused(
                "only a lane session may run the card check on GitHub Actions, and the session \
                 registry holds no live `agent` entry for this session (D-6 of \
                 SPEC-20261210-card-check-actions)",
            ))
        }
        Ok(Some(_)) => {}
    }
    // (b) The card must be held by this session at the given generation, read-only.
    let card_id = match input::parse_ref(req.card).map_err(|e| refused(e.to_string()))? {
        input::CardRef::Id(n) => n,
        input::CardRef::SourceNumber(_) => {
            return Err(refused(
                "name the card by its C-number (`card show #N` finds it)",
            ))
        }
    };
    let card = input::card_name(card_id);
    let project_id = ledger::command::project_id_of(project).map_err(refused)?;
    let ro = ledger::open_read_only(home, &project_id)
        .map_err(|e| match e {
            LedgerError::Absent => {
                "the card ledger is not found; run the command in the project that holds it"
                    .to_string()
            }
            other => other.to_string(),
        })
        .map_err(refused)?;
    crate::ledger::reservation::fence_check_with(&ro, card_id, &session, req.generation, false)
        .map_err(|e| {
            refused(format!(
                "card {card} is not held by this session at generation {}: {e}",
                req.generation
            ))
        })?;
    drop(ro);
    // A rehearsal is evidence of its own commit like `--os`: it does not read the setting, has its
    // own pushed name and workflow, and never falls back to a local check (REQ-13, REQ-14).
    if req.rehearsal {
        return rehearsal::run(project, home, &card, card_id, timeout_secs);
    }
    // The setting decides the place of the card check (REQ-7, D-5). A `--os` run is evidence
    // only and writes no gate receipt, so it runs whatever the setting is (decision 242).
    let (actions, integration_branch) = card_check_setting(profile_bytes(project).as_deref());
    if !actions && req.os.is_empty() {
        return Err(refused(
            "the card check runs locally per the project setting (work_flow.card_check is not \
             `actions`), and the local `moai check affected --card` is the evidence (REQ-7, D-5 \
             of SPEC-20261210-card-check-actions)",
        ));
    }
    // The range: HEAD and the base the branch name will carry (D-1).
    let head = git_ok(project, &["rev-parse", "HEAD"]).map_err(refused)?;
    if !crate::gate::is_full_sha(&head) {
        return Err(refused("git did not name a full commit for HEAD"));
    }
    let base = match req.base {
        Some(b) if crate::gate::is_full_sha(b) => b.to_string(),
        Some(b) => git_ok(project, &["rev-parse", b])
            .map_err(|e| refused(format!("--base {b} cannot be resolved: {e}")))?,
        None => {
            let Some(branch) = integration_branch.as_deref() else {
                return Err(refused(
                    "the project profile names no work_flow.integration_branch; pass --base",
                ));
            };
            git_ok(project, &["merge-base", "HEAD", branch])
                .or_else(|_| {
                    git_ok(
                        project,
                        &["merge-base", "HEAD", &format!("origin/{branch}")],
                    )
                })
                .map_err(|_| {
                    refused(format!(
                        "git cannot name the range start (the merge base of HEAD and {branch}); \
                         pass --base"
                    ))
                })?
        }
    };
    if !crate::gate::is_full_sha(&base) {
        return Err(refused("the range start is not a full commit id"));
    }
    let ancestor = git(project, &["merge-base", "--is-ancestor", &base, &head])
        .map(|out| out.status.success())
        .unwrap_or(false);
    if !ancestor {
        return Err(refused(format!(
            "--base {} is not an ancestor of HEAD; the candidate branch name carries the range start",
            short(&base)
        )));
    }
    // `--os` runs the card check on Windows and macOS runners instead of Linux (REQ-6): its
    // own pushed name, its own workflow, and never a local fallback (REQ-7).
    if !req.os.is_empty() {
        return super::ci_check_os::run(
            project,
            home,
            req,
            super::ci_check_os::Range {
                card: &card,
                card_id,
                head: &head,
                base: &base,
            },
        );
    }
    let branch = branch_name(&card, &head, &base);
    // The workflow file decides whether an Actions run can exist at all (REQ-5): without it no
    // run is waited for and nothing is pushed.
    if !workflow_file_in_tree(project, &head)? {
        return fallback_from_actions(
            project,
            req,
            &card,
            card_id,
            &head,
            &base,
            &branch,
            false,
            &format!(
                "the workflow file {WORKFLOW_FILE} is not in the pushed commit's tree, so no \
                 Actions run can handle this push"
            ),
        );
    }
    // D-3: the name is pushed once; when the remote holds it the run it has is waited for.
    let held = match remote_branch(project, &branch) {
        Ok(held) => held,
        Err(why) => {
            return fallback_from_actions(
                project,
                req,
                &card,
                card_id,
                &head,
                &base,
                &branch,
                false,
                &format!("the remote could not be asked about {branch}: {why}"),
            )
        }
    };
    let mut on_remote = held.is_some();
    if held.is_none() {
        if let ('!', why) = push_head(project, &branch)? {
            return fallback_from_actions(
                project,
                req,
                &card,
                card_id,
                &head,
                &base,
                &branch,
                false,
                &format!("the push of {branch} was refused: {why}"),
            );
        }
        on_remote = true;
    }
    // The wait needs the repo the API names and the `gh` the forge transport uses.
    let (owner, repo) = match owner_repo(project) {
        Ok(found) => found,
        Err(why) => {
            return fallback_from_actions(
                project, req, &card, card_id, &head, &base, &branch, on_remote, &why,
            )
        }
    };
    let transport = match GhTransport::from_env() {
        Ok(t) => t,
        Err(why) => {
            return fallback_from_actions(
                project, req, &card, card_id, &head, &base, &branch, on_remote, &why,
            )
        }
    };
    let gh_bin = transport.bin.clone();
    let clock = crate::forge::policy::SystemClock;
    // The run record (SPEC-20261215-lane-status-line REQ-6): a failed write changes nothing
    // below (REQ-7).
    let record = std::cell::RefCell::new(run_record::Writer::open(
        project,
        Some(home),
        run_record::CI_CHECK,
        std::slice::from_ref(&card),
        &head,
        clock.now(),
    ));
    let tracked = run_record::Tracked {
        inner: &transport,
        writer: &record,
        clock: &clock,
        workflow: (WORKFLOW_NAME, WORKFLOW_FILE),
    };
    let stop = wait_for_run(
        &tracked,
        &clock,
        &owner,
        &repo,
        &head,
        clock.now(),
        timeout_secs,
    );
    record.borrow_mut().close(stop.word(), clock.now());
    let out = receipt_dir(project, &head);
    match stop {
        Stop::Completed { run, conclusion } => {
            let run_id = run["id"].as_u64().unwrap_or(0);
            match build_receipt(&gh_bin, &owner, &repo, run_id, &conclusion, &out, &head) {
                Ok(line) => {
                    // REQ-4: the run ended, pass or fail; the branch goes.
                    let deleted = delete_branch(project, &branch);
                    let pass = line.split(' ').any(|w| w == "result=PASS");
                    if !pass {
                        return Err(format!(
                            "card ci-check: the run {run_id} of {branch} ended as `{conclusion}` \
                             and its receipt says result=FAIL: {line}"
                        ));
                    }
                    let mut answer = json!({
                        "action": "ci-check",
                        "card": card, "card_id": card_id,
                        "head": head, "base": base, "branch": branch,
                        "pushed": on_remote, "run_id": run_id, "conclusion": conclusion,
                        "outcome": "receipt", "runner": "actions-linux",
                        "summary": line,
                        "receipt": out.join(super::ready_receipt::SUMMARY_FILE).to_string_lossy(),
                        "branch_deleted": deleted.is_ok(),
                        "writes": true,
                    });
                    if let Err(why) = deleted {
                        answer["branch_delete_why"] = json!(why);
                    }
                    Ok(answer)
                }
                Err(why) => fallback_from_actions(
                    project,
                    req,
                    &card,
                    card_id,
                    &head,
                    &base,
                    &branch,
                    on_remote,
                    &format!(
                        "the run {run_id} of {branch} completed as `{conclusion}` but left no \
                         usable receipt ({why})"
                    ),
                ),
            }
        }
        Stop::NoRun { why } | Stop::TimedOut { why } | Stop::Unreachable { why } => {
            fallback_from_actions(
                project, req, &card, card_id, &head, &base, &branch, on_remote, &why,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::transport::{Exchange, HttpResponse, RecordedTransport};
    use std::cell::{Cell, RefCell};

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
    const BASE: &str = "fedcba0987654321fedcba0987654321fedcba09";
    const RUNS_URL: &str =
        "https://api.github.com/repos/o/r/actions/runs?head_sha=0123456789abcdef0123456789abcdef01234567&per_page=100";

    fn ok(body: Value) -> HttpResponse {
        HttpResponse::new(200)
            .with_header("x-ratelimit-limit", "5000")
            .with_header("x-ratelimit-remaining", "4999")
            .with_body(body)
    }

    /// A clock moved by hand: `sleep` records the pause and moves the time.
    struct FakeClock {
        now: Cell<i64>,
        slept: RefCell<Vec<u64>>,
    }

    impl Clock for FakeClock {
        fn now(&self) -> i64 {
            self.now.get()
        }
        fn sleep(&self, secs: u64) {
            self.slept.borrow_mut().push(secs);
            self.now.set(self.now.get() + secs as i64);
        }
    }

    fn clock() -> FakeClock {
        FakeClock {
            now: Cell::new(1_000),
            slept: RefCell::new(Vec::new()),
        }
    }

    fn run(id: u64, name: &str, status: &str, conclusion: Value) -> Value {
        json!({"id": id, "name": name, "path": ".github/workflows/candidate.yml",
               "status": status, "conclusion": conclusion})
    }

    fn wait(stops: Vec<Exchange>, timeout: u64) -> Stop {
        let t = RecordedTransport::new(stops);
        let c = clock();
        wait_for_run(&t, &c, "o", "r", HEAD, 1_000, timeout)
    }

    fn exchange(body: Value) -> Exchange {
        Exchange {
            request: HttpRequest::new("GET", RUNS_URL),
            response: ok(body),
        }
    }

    #[test]
    fn the_branch_name_carries_the_card_the_head_and_the_base() {
        // D-1: the name is `candidate/<card>-<head12>-from-<base12>`; the workflow reads the
        // range from it, so no commit is rewritten to carry the base.
        assert_eq!(
            branch_name("C-960", HEAD, BASE),
            "candidate/C-960-0123456789ab-from-fedcba098765"
        );
        assert_eq!(
            branch_name("C-1", HEAD, BASE),
            "candidate/C-1-0123456789ab-from-fedcba098765"
        );
    }

    #[test]
    fn the_remote_listing_decides_the_re_push() {
        // D-3: the exact ref means "wait for that run"; other branches mean nothing.
        let listing = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\trefs/heads/NeXT\n\
                       bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\trefs/heads/candidate/C-960-0123456789ab-from-fedcba098765\n";
        let name = branch_name("C-960", HEAD, BASE);
        assert!(branch_on_remote(listing, &name));
        assert!(!branch_on_remote(
            listing,
            "candidate/C-1-0123456789ab-from-fedcba098765"
        ));
        assert!(!branch_on_remote("", &name));
        // A ref that only extends the name is not the name.
        assert!(!branch_on_remote(
            "cccccccccccccccccccccccccccccccccccccccc\trefs/heads/candidate/C-960-0123456789ab-from-fedcba098765-x\n",
            &name
        ));
    }

    #[test]
    fn the_runner_word_stands_before_the_result_word_and_nowhere_else() {
        let line = "check-affected base=fedcba098765 head=0123456789ab targets=3 scans=listed:0 \
                    selection=card test-threads=4 diff_check=0 fmt=0 clippy=0 test=0 result=PASS";
        let got = insert_runner_word(line, RUNNER_WORD).unwrap();
        assert_eq!(
            got,
            "check-affected base=fedcba098765 head=0123456789ab targets=3 scans=listed:0 \
             selection=card test-threads=4 diff_check=0 fmt=0 clippy=0 test=0 \
             runner=actions-linux result=PASS"
        );
        // A FAIL line keeps its verdict; the runner word changes nothing about it.
        let failed = line.replace("result=PASS", "result=FAIL");
        assert!(insert_runner_word(&failed, RUNNER_WORD)
            .unwrap()
            .ends_with("runner=actions-linux result=FAIL"));
        // The words the receipt gate refuses one by one.
        for bad in [
            "",
            "not a summary line result=PASS",
            "check-affected result=PASS\nsecond line",
            "check-affected result=PASS result=FAIL",
            "check-affected has no result word",
        ] {
            assert!(insert_runner_word(bad, RUNNER_WORD).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_wait_follows_the_named_run_of_the_head() {
        // The run appears on the first poll, already completed: one poll, no sleep.
        let stops = vec![exchange(json!({"workflow_runs": [run(
            7,
            WORKFLOW_NAME,
            "completed",
            json!("success")
        )]}))];
        match wait(stops, 600) {
            Stop::Completed { run, conclusion } => {
                assert_eq!(run["id"], json!(7));
                assert_eq!(conclusion, "success");
            }
            other => panic!("a completed run was not the answer: {other:?}"),
        }
        // The run of another workflow on the same head is not followed (a wrong receipt would
        // name another workflow's numbers): the wait polls the startup window out and stops
        // there, so every poll answers the other workflow's run, whose file path is its own.
        let other_run = || {
            exchange(json!({"workflow_runs": [json!({"id": 9, "name": "release",
                "path": ".github/workflows/release.yml", "status": "completed",
                "conclusion": "success"})]}))
        };
        match wait((0..7).map(|_| other_run()).collect(), 600) {
            Stop::NoRun { why } => assert!(why.contains(WORKFLOW_NAME), "{why}"),
            other => panic!("another workflow's run was followed: {other:?}"),
        }
    }

    #[test]
    fn the_wait_falls_back_when_no_run_appears_in_the_startup_window() {
        // Empty run lists until the startup window passes: the wait stops at it, not at the
        // timeout, and never sleeps past it. Seven polls cover the 90 s window at one poll
        // every 15 s (the last one lands on the window's end).
        let empty = || exchange(json!({"workflow_runs": []}));
        match wait((0..7).map(|_| empty()).collect(), 600) {
            Stop::NoRun { why } => assert!(why.contains("appeared"), "{why}"),
            other => panic!("no run was not the answer: {other:?}"),
        }
    }

    #[test]
    fn a_run_that_never_ends_is_a_timeout_and_a_dead_source_is_unreachable() {
        // A run that stays in progress: the wait polls until the deadline.
        match wait(
            vec![
                exchange(
                    json!({"workflow_runs": [run(7, WORKFLOW_NAME, "in_progress", Value::Null)]}),
                ),
                exchange(
                    json!({"workflow_runs": [run(7, WORKFLOW_NAME, "in_progress", Value::Null)]}),
                ),
            ],
            30,
        ) {
            Stop::TimedOut { why } => assert!(why.contains("did not end"), "{why}"),
            other => panic!("a running run was not a timeout: {other:?}"),
        }
        // A source that answers nothing three times in a row is unreachable at once.
        let dead = |status: u16| Exchange {
            request: HttpRequest::new("GET", RUNS_URL),
            response: HttpResponse::new(status),
        };
        match wait(
            vec![
                exchange(json!({"workflow_runs": [run(7, WORKFLOW_NAME, "queued", Value::Null)]})),
                dead(502),
                dead(502),
                dead(502),
            ],
            600,
        ) {
            Stop::Unreachable { why } => assert!(why.contains("502"), "{why}"),
            other => panic!("a dead source was not unreachable: {other:?}"),
        }
    }

    #[test]
    fn one_poll_finding_the_run_completes_the_wait_without_oversleeping() {
        // A queued run on the first poll, completed on the second: one sleep, cut to what was
        // left of a 10 s timeout, never the whole interval.
        let t = RecordedTransport::new(vec![
            exchange(json!({"workflow_runs": [run(7, WORKFLOW_NAME, "queued", Value::Null)]})),
            exchange(
                json!({"workflow_runs": [run(7, WORKFLOW_NAME, "completed", json!("success"))]}),
            ),
        ]);
        let c = clock();
        let stop = wait_for_run(&t, &c, "o", "r", HEAD, 1_000, 10);
        assert!(matches!(stop, Stop::Completed { .. }));
        assert_eq!(
            *c.slept.borrow(),
            vec![10],
            "the sleep stops at the deadline"
        );
        assert_eq!(c.now.get(), 1_010);
    }

    #[test]
    fn the_unnamed_workflow_is_matched_by_its_path() {
        let runs = [run(7, "candidate", "completed", json!("success"))];
        assert!(pick_run(&runs, WORKFLOW_NAME, WORKFLOW_FILE).is_some());
        let other = [
            json!({"id": 7, "name": "other", "path": ".github/workflows/other.yml",
                            "status": "completed", "conclusion": "success"}),
        ];
        assert!(pick_run(&other, WORKFLOW_NAME, WORKFLOW_FILE).is_none());
        // The newest of several matching runs is the one waited for.
        let runs = [
            run(3, WORKFLOW_NAME, "completed", json!("success")),
            run(9, WORKFLOW_NAME, "in_progress", Value::Null),
        ];
        assert_eq!(
            pick_run(&runs, WORKFLOW_NAME, WORKFLOW_FILE).unwrap()["id"],
            json!(9)
        );
    }

    #[test]
    fn the_timeout_is_read_in_minutes_at_both_edges() {
        assert_eq!(timeout_arg("1"), Ok(1));
        assert_eq!(timeout_arg("30"), Ok(TIMEOUT_DEFAULT_MINS));
        assert_eq!(timeout_arg("120"), Ok(TIMEOUT_MAX_MINS));
        for bad in ["0", "121", "-1", "1.5", "30m", "", "x"] {
            assert!(timeout_arg(bad).is_err(), "{bad:?}");
        }
    }

    /// The receipt of a completed run, through a `gh` that stands in for the real one: the
    /// artifact summary gains the runner word and lands as the worktree's receipt line.
    #[cfg(unix)]
    #[test]
    fn the_actions_receipt_keeps_the_local_shape_and_names_the_runner() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let out = dir.path().join("out");
        fs::write(
            &gh,
            format!(
                "#!/bin/sh\ndir=\nprev=\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--dir\" ]; \
                 then dir=\"$a\"; fi\n  prev=\"$a\"\ndone\nmkdir -p \"$dir/card-check\"\n\
                 cat > \"$dir/card-check/summary.txt\" <<'EOF'\n\
                 check-affected base=fedcba098765 head={} targets=3 scans=listed:0 selection=card \
                 test-threads=4 diff_check=0 fmt=0 clippy=0 test=0 result=PASS\nEOF\n",
                short(HEAD)
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let line = build_receipt(gh.to_str().unwrap(), "o", "r", 7, "success", &out, HEAD).unwrap();
        assert!(line.contains(" runner=actions-linux result=PASS"), "{line}");
        assert!(
            line.starts_with("check-affected base=fedcba098765"),
            "{line}"
        );
        assert_eq!(
            fs::read_to_string(out.join(crate::card::ready_receipt::SUMMARY_FILE)).unwrap(),
            format!("{line}\n")
        );
        // The step logs the artifact carried stay in the same folder (REQ-2).
        assert!(
            out.join(DOWNLOAD_DIR).join("card-check").is_dir(),
            "{:?}",
            fs::read_dir(&out)
        );
    }

    /// A run whose artifact summary names another head is no receipt of this head: the line is
    /// refused, which is the fallback trigger (REQ-5), never a receipt of the wrong head.
    #[cfg(unix)]
    #[test]
    fn a_summary_that_names_another_head_is_no_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let out = dir.path().join("out");
        fs::write(
            &gh,
            "#!/bin/sh\ndir=\nprev=\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--dir\" ]; then dir=\"$a\"; fi\n  prev=\"$a\"\ndone\nmkdir -p \"$dir/card-check\"\nprintf 'check-affected base=fedcba098765 head=ffffffffffff targets=1 test=0 result=PASS\\n' > \"$dir/card-check/summary.txt\"\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let why =
            build_receipt(gh.to_str().unwrap(), "o", "r", 7, "success", &out, HEAD).unwrap_err();
        assert!(why.contains("ffffffffffff"), "{why}");
    }

    /// A run that uploaded no summary at all leaves nothing to read: the receipt is refused and
    /// the command falls back (REQ-5: no PASS without a receipt).
    #[cfg(unix)]
    #[test]
    fn a_run_without_a_summary_artifact_is_no_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let out = dir.path().join("out");
        fs::write(&gh, "#!/bin/sh\nexit 0\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let why =
            build_receipt(gh.to_str().unwrap(), "o", "r", 7, "success", &out, HEAD).unwrap_err();
        assert!(why.contains("no summary.txt"), "{why}");
    }

    /// A receipt an earlier local check left in the folder is never read for the run: a run that
    /// uploaded nothing is no receipt even beside a PASS summary of the same head, and the
    /// run's own summary wins over it.
    #[cfg(unix)]
    #[test]
    fn a_receipt_left_in_the_folder_is_not_the_runs() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let out = dir.path().join("out");
        fs::create_dir_all(&out).unwrap();
        let stale = format!(
            "check-affected base=fedcba098765 head={} targets=1 test=0 result=PASS\n",
            short(HEAD)
        );
        fs::write(out.join("summary.txt"), &stale).unwrap();
        fs::write(&gh, "#!/bin/sh\nexit 0\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let why =
            build_receipt(gh.to_str().unwrap(), "o", "r", 7, "success", &out, HEAD).unwrap_err();
        assert!(why.contains("no summary.txt"), "{why}");
    }

    /// A run that did not succeed never gives a PASS receipt, whatever its summary says.
    #[cfg(unix)]
    #[test]
    fn a_failed_run_with_a_pass_summary_is_no_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let out = dir.path().join("out");
        fs::write(
            &gh,
            format!(
                "#!/bin/sh\ndir=\nprev=\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--dir\" ]; then dir=\"$a\"; fi\n  prev=\"$a\"\ndone\nmkdir -p \"$dir/card-check\"\nprintf 'check-affected base=fedcba098765 head={} targets=1 test=0 result=PASS\\n' > \"$dir/card-check/summary.txt\"\n",
                short(HEAD)
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let why =
            build_receipt(gh.to_str().unwrap(), "o", "r", 7, "failure", &out, HEAD).unwrap_err();
        assert!(why.contains("concluded `failure`"), "{why}");
    }

    #[test]
    fn the_setting_is_read_from_the_profile_bytes_at_both_values() {
        let work = |card_check: Option<&str>| {
            let setting = card_check
                .map(|v| format!(", \"card_check\": \"{v}\""))
                .unwrap_or_default();
            format!(
                "{{\"schema_version\":1,\"project_id\":\"demo\",\"purpose\":\"p\",\"tools\":[\"rust\"],\
                 \"development_methods\":[\"tdd\"],\"hosts\":[\"claude\"],\
                 \"work_flow\":{{\"flow\":\"next-flow\",\"integration_branch\":\"NeXT\"{setting}}}}}"
            )
        };
        assert_eq!(card_check_setting(None), (false, None));
        assert_eq!(
            card_check_setting(Some(work(Some("actions")).as_bytes())),
            (true, Some("NeXT".to_string()))
        );
        // Anything that is not exactly `actions` is the local default (D-5).
        for value in [None, Some("local"), Some("actions "), Some("Actions")] {
            let (actions, branch) = card_check_setting(Some(work(value).as_bytes()));
            assert!(!actions, "{value:?}");
            assert_eq!(branch.as_deref(), Some("NeXT"), "{value:?}");
        }
        // A profile that is not the shape the parser knows is the local default too.
        assert_eq!(
            card_check_setting(Some(b"not json".as_slice())),
            (false, None)
        );
    }

    /// A lane worktree has no generation marker (git ignores it) but holds the tracked
    /// `.moai-cli/project.yaml` of an earlier generation: the tracked `.moai/project.yaml` is
    /// the profile that is read, whatever the state folder resolves to.
    #[test]
    fn a_worktree_without_the_marker_reads_the_tracked_moai_profile() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        let earlier = project.join(crate::state_root::EARLIER_PROJECT_DIR);
        let tracked = project.join(crate::state_root::MOAI_DIR);
        fs::create_dir_all(&earlier).unwrap();
        fs::create_dir_all(&tracked).unwrap();
        fs::write(earlier.join("project.yaml"), b"{\"earlier\": true}").unwrap();
        fs::write(tracked.join("project.yaml"), b"{\"tracked\": true}").unwrap();
        assert_eq!(
            profile_bytes(project).as_deref(),
            Some(b"{\"tracked\": true}".as_slice())
        );
    }

    /// Without a `.moai/project.yaml` the state folder's own resolution decides, as before.
    #[test]
    fn without_a_moai_profile_the_state_folder_resolution_decides() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        assert_eq!(profile_bytes(project), None);
        let earlier = project.join(crate::state_root::EARLIER_PROJECT_DIR);
        fs::create_dir_all(&earlier).unwrap();
        fs::write(earlier.join("project.yaml"), b"{\"earlier\": true}").unwrap();
        assert_eq!(
            profile_bytes(project).as_deref(),
            Some(b"{\"earlier\": true}".as_slice())
        );
    }
}
