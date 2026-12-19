//! The merged-tree stage of the card check (SPEC-20261218-card-check-merged-registry): a test that
//! says "every X has one row" passes on the head alone and breaks only on the merge of the head
//! with the integration tip. After the head's own steps passed, this stage merges the two with
//! `git merge-tree --write-tree`, cuts the merge into a detached worktree under the run's folder,
//! and runs the cargo checks of the registered scans the pair needs (`repo_scans::needed_between`)
//! there, inside the heavy slot the run already holds. The outcome is one `merged=` word of the
//! summary line; it never changes the line's `result=`, the landing gate does the blocking.

use super::{RunOptions, Step};
use crate::heavy_slot::Held;
use crate::landcore;
use crate::repo_scans::{self, Needed};
use std::path::{Path, PathBuf};

/// The folder of the merged tree under the run's output folder.
const FOLDER: &str = "merged";

/// The most ids a `fail:` word names; the rest is a `+<n>` count.
const CAP: usize = 8;

/// What the stage found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Outcome {
    /// Every selected check passed on the merged tree.
    Pass,
    /// These registry ids had a failing check on the merged tree.
    Fail { ids: Vec<String> },
    /// The registry selected no entry for the pair.
    NoneSelected,
    /// The head and the tip do not merge.
    Conflict,
    /// The stage could not run; the reason is one word.
    NotRun(String),
}

impl Outcome {
    /// The value of the `merged=` word: `pass`, `fail:<ids>`, `none`, `conflict`,
    /// `not_run:<reason>`.
    pub(super) fn word(&self) -> String {
        match self {
            Outcome::Pass => "pass".to_string(),
            Outcome::Fail { ids } => format!("fail:{}", ids_text(ids)),
            Outcome::NoneSelected => "none".to_string(),
            Outcome::Conflict => "conflict".to_string(),
            Outcome::NotRun(reason) => format!("not_run:{reason}"),
        }
    }

    /// `line` with ` merged=<word>` right before its last ` result=` word, so it follows every
    /// other word the run wrote (`base_from=` included).
    pub(super) fn with_word(&self, line: &str) -> String {
        crate::check_flaky::with_words(line, &[format!("merged={}", self.word())])
    }
}

/// The ids of a `fail:` word: comma joined with no spaces, at most [`CAP`] of them and then
/// `+<count of the rest>`. An id's white space becomes `_`, so the word stays one word.
fn ids_text(ids: &[String]) -> String {
    let shown: Vec<String> = ids
        .iter()
        .take(CAP)
        .map(|id| id.split_whitespace().collect::<Vec<_>>().join("_"))
        .collect();
    let mut text = shown.join(",");
    if ids.len() > CAP {
        text.push_str(&format!("+{}", ids.len() - CAP));
    }
    text
}

/// One check run on the merged tree.
pub(super) struct Log {
    id: String,
    check: String,
    exit: i32,
    path: PathBuf,
}

/// The stage's result: the outcome, what was selected, every check's log and, for a failure, the
/// one line the READY note quotes.
pub(super) struct Stage {
    pub(super) outcome: Outcome,
    ids: Vec<String>,
    logs: Vec<Log>,
    pub(super) line: Option<String>,
}

impl Stage {
    fn of(outcome: Outcome) -> Stage {
        Stage {
            outcome,
            ids: Vec::new(),
            logs: Vec::new(),
            line: None,
        }
    }

    /// A stage that did not run, for a reason of one word.
    pub(super) fn not_run(reason: &str) -> Stage {
        Stage::of(Outcome::NotRun(reason.to_string()))
    }

    /// The answer's `merged` object.
    pub(super) fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "word": self.outcome.word(),
            "ids": self.ids,
            "logs": self.logs.iter().map(|l| serde_json::json!({
                "id": l.id,
                "check": l.check,
                "exit": l.exit,
                "log": l.path.to_string_lossy(),
            })).collect::<Vec<_>>(),
            "line": self.line,
        })
    }
}

/// The commit of the integration tip: the explicit ref wins, else the profile's branch.
fn tip_of(project: &Path, integration_ref: Option<&str>) -> Option<String> {
    let name = match integration_ref {
        Some(given) => given.to_string(),
        None => {
            let branch = crate::card::landed::profile_branch(project).ok()?;
            crate::card::landed::branch_ref(&branch).ok()?
        }
    };
    // A name that starts with `-` would be read as an option.
    if name.is_empty() || name.starts_with('-') {
        return None;
    }
    let out = landcore::verify(project, &format!("{name}^{{commit}}")).ok()?;
    let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !sha.is_empty()).then_some(sha)
}

/// Whether the head already holds the tip, so the merge would be the head itself.
fn on_tip(project: &Path, tip: &str, head: &str) -> bool {
    landcore::is_ancestor(project, tip, head).is_ok_and(|o| o.status.success())
}

/// A scan keeps its cargo checks only; one with none is dropped (as the landing's `cargo_only`).
fn cargo_only(needed: Vec<Needed>) -> Vec<Needed> {
    needed
        .into_iter()
        .map(|mut need| {
            need.checks
                .retain(|c| c.split_whitespace().next() == Some("cargo"));
            need
        })
        .filter(|need| !need.checks.is_empty())
        .collect()
}

/// The registered scans the pair needs, cargo checks only; `Err` is an unreadable registry.
fn selected(project: &Path, tip: &str, head: &str) -> Result<Vec<Needed>, String> {
    let needed = repo_scans::needed_between(project, tip, head)?;
    Ok(cargo_only(needed.unwrap_or_default()))
}

/// What `--list` shows of the stage: reads only. No merge, no worktree, nothing under the run's
/// folder.
pub(super) fn plan(project: &Path, head: &str, integration_ref: Option<&str>) -> serde_json::Value {
    let Some(tip) = tip_of(project, integration_ref) else {
        return serde_json::json!({
            "tip": serde_json::Value::Null,
            "on_tip": serde_json::Value::Null,
            "ids": [],
            "reason": "no_tip",
            "writes": false,
        });
    };
    let held = on_tip(project, &tip, head);
    let (ids, reason) = if held {
        (Vec::new(), Some("on_tip"))
    } else {
        match selected(project, &tip, head) {
            Ok(needed) => (needed.into_iter().map(|n| n.id).collect(), None),
            Err(_) => (Vec::new(), Some("registry_unreadable")),
        }
    };
    serde_json::json!({
        "tip": tip,
        "on_tip": held,
        "ids": ids,
        "reason": reason,
        "writes": false,
    })
}

/// Runs the stage for the head `head` of the checkout `project`. `held` is the heavy slot of the
/// run's own steps (taken here when the run has held none); `refused` says the run's own slot
/// request was refused.
pub(super) fn run(
    project: &Path,
    head: &str,
    integration_ref: Option<&str>,
    out: &Path,
    opts: &RunOptions,
    held: &mut Option<(Held, usize)>,
    refused: bool,
) -> Stage {
    let Some(tip) = tip_of(project, integration_ref) else {
        return Stage::not_run("no_tip");
    };
    if on_tip(project, &tip, head) {
        return Stage::not_run("on_tip");
    }
    let tree = match landcore::merge_tree(project, &tip, head) {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_string(),
        Ok(o) if o.status.code() == Some(1) => return Stage::of(Outcome::Conflict),
        _ => return Stage::not_run("merge_failed"),
    };
    if tree.is_empty() || !tree.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Stage::not_run("merge_failed");
    }
    let needs = match selected(project, &tip, head) {
        Ok(needs) => needs,
        Err(_) => return Stage::not_run("registry_unreadable"),
    };
    if needs.is_empty() {
        return Stage::of(Outcome::NoneSelected);
    }
    // The checks are shell command lines of the registry.
    if cfg!(not(unix)) {
        return Stage::not_run("no_shell");
    }
    if refused {
        return Stage::not_run("slot_refused");
    }
    if held.is_none() {
        match super::hold_slot(opts, out, project, needs.len()) {
            Ok(h) => *held = Some(h),
            Err(_) => return Stage::not_run("slot_refused"),
        }
    }
    let Some((slot, slots)) = held.as_ref() else {
        return Stage::not_run("slot_refused");
    };
    let Ok(abs) = out.canonicalize() else {
        return Stage::not_run("worktree_failed");
    };
    let work = abs.join(FOLDER);
    let Some(work_text) = work.to_str() else {
        return Stage::not_run("worktree_failed");
    };
    let Ok(commit) = landcore::commit_tree(
        project,
        &tree,
        &tip,
        head,
        "check affected: the merged tree of the head and the integration tip",
    ) else {
        return Stage::not_run("worktree_failed");
    };
    if remove_leftover(project, &abs).is_err() {
        return Stage::not_run("worktree_failed");
    }
    if landcore::worktree::add_detached(project, work_text, commit.trim()).is_err() {
        let _ = remove_leftover(project, &abs);
        return Stage::not_run("worktree_failed");
    }
    let (failed, logs) = execute(&work, out, &needs, slot, *slots);
    if let Err(why) = remove_leftover(project, &abs) {
        eprintln!("check affected: the merged tree was not removed: {why}");
    }
    let ids: Vec<String> = needs.into_iter().map(|n| n.id).collect();
    if failed.is_empty() {
        return Stage {
            outcome: Outcome::Pass,
            ids,
            logs,
            line: None,
        };
    }
    let places: Vec<String> = logs
        .iter()
        .filter(|l| l.exit != 0)
        .map(|l| l.path.to_string_lossy().into_owned())
        .collect();
    let outcome = Outcome::Fail { ids: failed };
    let line = format!(
        "merged fail: {} logs {}",
        outcome.word().trim_start_matches("fail:"),
        places.join(" ")
    );
    Stage {
        outcome,
        ids,
        logs,
        line: Some(line),
    }
}

/// Runs each selected scan's checks as `sh -c` in `work`, one log `<out>/merged-NN.log` per check.
/// A scan's later checks do not run once one of its checks failed. The environment is the one the
/// run's own heavy steps get.
fn execute(
    work: &Path,
    out: &Path,
    needs: &[Needed],
    slot: &Held,
    slots: usize,
) -> (Vec<String>, Vec<Log>) {
    let mut extra: Vec<(&str, std::ffi::OsString)> =
        vec![(crate::heavy_slot::SLOT_FD_ENV, slot.env_value())];
    if std::env::var_os("RUSTC_WRAPPER").is_none_or(|v| v.is_empty()) {
        if let Some(found) = crate::heavy_slot::sccache_on_path() {
            extra.push(("RUSTC_WRAPPER", found));
        }
    }
    if let Some(jobs) = super::build_jobs(slots) {
        extra.push(("CARGO_BUILD_JOBS", jobs));
    }
    let mut failed: Vec<String> = Vec::new();
    let mut logs: Vec<Log> = Vec::new();
    let mut number = 0usize;
    for need in needs {
        for check in &need.checks {
            number += 1;
            let path = out.join(format!("merged-{number:02}.log"));
            let step = Step {
                label: format!("merged_{number:02}"),
                program: "sh".to_string(),
                args: vec!["-c".to_string(), check.clone()],
                heavy: true,
                env: Vec::new(),
                report: None,
            };
            let exit = super::run_step(work, &step, &path, &extra);
            logs.push(Log {
                id: need.id.clone(),
                check: check.clone(),
                exit,
                path,
            });
            if exit != 0 {
                failed.push(need.id.clone());
                break;
            }
        }
    }
    (failed, logs)
}

/// Removes `<out>/merged` when it is there: a worktree of this repository goes through git with
/// its record; anything else goes by [`remove_folder`]. `out` is the run's folder, absolute.
fn remove_leftover(project: &Path, out: &Path) -> Result<(), String> {
    let work = out.join(FOLDER);
    match work.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{FOLDER} cannot be read ({})", e.kind())),
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
        Ok(_) => return Err(format!("{FOLDER} is not a folder")),
    }
    if let Some(text) = work.to_str() {
        let _ = landcore::worktree::remove(project, text);
    }
    let result = if work.symlink_metadata().is_ok() {
        remove_folder(out, &work)
    } else {
        Ok(())
    };
    let _ = landcore::worktree::prune(project);
    result
}

/// Removes the folder `work` and nothing else: it must be exactly `<out>/merged`, a folder and no
/// link, under a parent that resolves to `out`. A link inside it goes as a link and is never
/// followed.
fn remove_folder(out: &Path, work: &Path) -> Result<(), String> {
    if work != out.join(FOLDER) || work.file_name() != Some(std::ffi::OsStr::new(FOLDER)) {
        return Err(format!("the folder is not {FOLDER} of the run's folder"));
    }
    match work.symlink_metadata() {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
        Ok(_) => return Err(format!("{FOLDER} is no folder or is a link")),
        Err(e) => return Err(format!("{FOLDER} cannot be read ({})", e.kind())),
    }
    let parent = work.parent().and_then(|p| p.canonicalize().ok());
    if parent.is_none() || parent != out.canonicalize().ok() {
        return Err(format!("the parent of {FOLDER} is not the run's folder"));
    }
    std::fs::remove_dir_all(work).map_err(|e| format!("{FOLDER} was not removed ({})", e.kind()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("scan-{i}")).collect()
    }

    #[test]
    fn words_of_every_outcome() {
        assert_eq!(Outcome::Pass.word(), "pass");
        assert_eq!(Outcome::NoneSelected.word(), "none");
        assert_eq!(Outcome::Conflict.word(), "conflict");
        assert_eq!(
            Outcome::NotRun("no_tip".to_string()).word(),
            "not_run:no_tip"
        );
        assert_eq!(Outcome::Fail { ids: ids(2) }.word(), "fail:scan-1,scan-2");
        assert_eq!(
            Outcome::Fail {
                ids: vec!["a b".to_string()]
            }
            .word(),
            "fail:a_b"
        );
    }

    #[test]
    fn fail_ids_are_capped_at_eight() {
        let at_cap = Outcome::Fail { ids: ids(CAP) }.word();
        assert!(!at_cap.contains('+'), "{at_cap}");
        assert_eq!(at_cap.matches(',').count(), CAP - 1);
        let over = Outcome::Fail { ids: ids(CAP + 1) }.word();
        assert!(over.ends_with("scan-8+1"), "{over}");
        assert!(!over.contains("scan-9"), "{over}");
        assert!(!over.contains(' '), "{over}");
        let many = Outcome::Fail { ids: ids(20) }.word();
        assert!(many.ends_with("scan-8+12"), "{many}");
    }

    #[test]
    fn the_word_sits_after_base_from_and_before_result() {
        let line =
            "check-affected base=a head=b targets=1 scans=none test=0 base_from=c result=PASS";
        let got = Outcome::Conflict.with_word(line);
        assert_eq!(
            got,
            "check-affected base=a head=b targets=1 scans=none test=0 base_from=c merged=conflict result=PASS"
        );
        // A line with no result word is left as it is.
        assert_eq!(Outcome::Pass.with_word("no result here"), "no result here");
    }

    fn need(id: &str, checks: &[&str]) -> Needed {
        Needed {
            id: id.to_string(),
            checks: checks.iter().map(|c| c.to_string()).collect(),
        }
    }

    #[test]
    fn only_cargo_checks_stay() {
        let got = cargo_only(vec![
            need("a", &["cargo test --test a", "python3 x.py"]),
            need("b", &["python3 y.py"]),
            need("c", &["  cargo fmt --check"]),
            need("d", &["cargo-fmt --check"]),
        ]);
        assert_eq!(
            got,
            vec![
                need("a", &["cargo test --test a"]),
                need("c", &["  cargo fmt --check"])
            ]
        );
    }

    #[test]
    fn the_cleanup_removes_a_folder_and_leaves_a_link_target() {
        let base = tempfile::tempdir().unwrap();
        let out = base.path().join("out");
        let outside = base.path().join("outside.txt");
        std::fs::write(&outside, "x").unwrap();
        std::fs::create_dir_all(out.join("merged/sub")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, out.join("merged/sub/link")).unwrap();
        std::fs::write(out.join("keep.txt"), "k").unwrap();
        remove_folder(&out, &out.join("merged")).unwrap();
        assert!(!out.join("merged").exists());
        assert!(out.join("keep.txt").is_file());
        assert!(outside.is_file(), "a link inside is not followed");
    }

    #[cfg(unix)]
    #[test]
    fn the_cleanup_refuses_a_link() {
        let base = tempfile::tempdir().unwrap();
        let out = base.path().join("out");
        let elsewhere = base.path().join("elsewhere");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("f"), "x").unwrap();
        std::os::unix::fs::symlink(&elsewhere, out.join("merged")).unwrap();
        assert!(remove_folder(&out, &out.join("merged")).is_err());
        assert!(elsewhere.join("f").is_file());
    }

    #[test]
    fn the_cleanup_refuses_a_wrong_parent_and_a_wrong_name() {
        let base = tempfile::tempdir().unwrap();
        let out = base.path().join("out");
        std::fs::create_dir_all(out.join("other")).unwrap();
        std::fs::create_dir_all(out.join("nested/merged")).unwrap();
        // The name is not `merged`.
        assert!(remove_folder(&out, &out.join("other")).is_err());
        assert!(out.join("other").is_dir());
        // A `merged` that is not directly under the run's folder.
        assert!(remove_folder(&out, &out.join("nested/merged")).is_err());
        assert!(out.join("nested/merged").is_dir());
        // A folder of another run.
        let other = base.path().join("other-run");
        std::fs::create_dir_all(other.join("merged")).unwrap();
        assert!(remove_folder(&out, &other.join("merged")).is_err());
        assert!(other.join("merged").is_dir());
    }
}
