//! `moai card rescue` (SPEC-20261209-card-rescue-wip): the confirmed leader commits what a gone
//! holder left uncommitted in the card's worktree, so the reclaim or the release that follows
//! hands the work over instead of refusing it.
//!
//! The commit is one commit on the reserved branch, in the recorded worktree, holding every
//! uncommitted change git sees there except the tool cache. Nothing is deleted, moved, reset,
//! stashed or checked out, and nothing is pushed. It goes ahead only when
//! 1. the caller is the confirmed leader session (the proof `card land-batch` asks for),
//! 2. the reservation is `held` by another session at the given generation, and its lease has
//!    ended or the holder is proven gone (the launcher exited or the recorded host process
//!    exited: the same proof `card release --by leader` reads, without its word about the
//!    worktree),
//! 3. the worktree is on the reserved branch, holds no merge, rebase, cherry-pick or revert in
//!    progress and no unmerged path, and no process has it as its working folder, and
//! 4. no changed path has a credential-shaped name and no added line is shaped like a
//!    credential: such a change is refused before anything is staged.
//!
//! Every refusal changes neither the worktree nor the ledger. The `card.rescue` event is written
//! after the commit, and only while the reservation is still the one that was read.

use super::command::open_for_write;
use super::dispatch::{card_id, checked_reason, git_entries, git_output, recorded_worktree};
use super::early_reclaim;
use crate::ledger::reservation::{self, Reservation};
use crate::ledger::{self};
use serde_json::{json, Value};
use std::io::Write as _;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;

/// How much of an untracked file is read for the credential screen.
const SCREEN_BYTES: u64 = 2 * 1024 * 1024;

/// What `card rescue` was given.
pub struct RescueRequest<'a> {
    pub generation: i64,
    /// The caller's own session id: the leader proof reads it.
    pub session: Option<&'a str>,
    pub by: &'a str,
    pub reason: &'a str,
}

/// The counts of what the commit holds.
#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    changed: u64,
    added: u64,
    deleted: u64,
}

impl Counts {
    fn json(&self) -> Value {
        json!({"changed": self.changed, "added": self.added, "deleted": self.deleted})
    }
}

/// One entry of `git status --porcelain=v1 -z`: the two status letters and the path (the new
/// path of a rename).
fn parse_entry(entry: &str) -> Option<(&str, &str)> {
    let code = entry.get(..2)?;
    let path = entry.get(3..)?;
    (!path.is_empty()).then_some((code, path))
}

/// The counts of the entries that are no tool cache.
fn count_entries(entries: &[(&str, &str)]) -> Counts {
    let mut counts = Counts::default();
    for (code, _) in entries {
        if code.contains('D') {
            counts.deleted += 1;
        } else if *code == "??" || code.starts_with('A') {
            counts.added += 1;
        } else {
            counts.changed += 1;
        }
    }
    counts
}

/// The SPEC a branch named `<kind>/<slug>-<yyyymmdd>` points at, `SPEC-<yyyymmdd>-<slug>`, when
/// that SPEC is in the worktree.
fn spec_named_by_branch(worktree: &Path, branch: &str) -> Option<String> {
    let tail = branch.rsplit('/').next()?;
    let (slug, date) = tail.rsplit_once('-')?;
    if slug.is_empty() || date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let id = format!("SPEC-{date}-{slug}");
    worktree
        .join(crate::state_root::rel(
            worktree,
            crate::state_root::SPECS_DIR,
        ))
        .join(&id)
        .join("spec.md")
        .is_file()
        .then_some(id)
}

/// The commit message: the subject names the SPEC when there is one, the body says why the
/// commit exists, and the trailers end it.
fn commit_message(
    spec: Option<&str>,
    holder: &str,
    generation: i64,
    reason: &str,
    counts: &Counts,
    trailers: &str,
) -> String {
    let who: String = holder.chars().take(8).collect();
    let subject = match spec {
        Some(spec) => format!("wip({spec}): rescued unfinished work of session {who}"),
        None => format!("wip: rescued unfinished work of session {who}"),
    };
    format!(
        "{subject}\n\nThe leader's `card rescue` committed what session {who} left uncommitted \
         when it ended (reservation generation {generation}).\nChanged {}, added {}, deleted {}.\n\
         Reason: {reason}\n\n{trailers}",
        counts.changed, counts.added, counts.deleted
    )
}

fn refuse(what: &str, why: impl std::fmt::Display) -> String {
    format!("card rescue refused: conflict in {what}: {why}; nothing was changed")
}

/// `card rescue C-n`. See the module comment for what must hold.
pub fn rescue(
    project: &Path,
    home: &Path,
    reference: &str,
    req: &RescueRequest<'_>,
) -> Result<Value> {
    if req.by != ledger::workflow::LEADER_BY {
        return Err(format!(
            "card rescue refused: --by must be `{}`; nothing was changed",
            ledger::workflow::LEADER_BY
        ));
    }
    let card = card_id("rescue", reference)?;
    let reason = checked_reason("rescue", req.reason)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    if let Err(inner) = super::land::batch::confirm_leader(project, req.session, now) {
        let inner = inner
            .strip_prefix("card land-batch refused: ")
            .unwrap_or(&inner);
        let inner = inner.strip_suffix("; nothing was changed").unwrap_or(inner);
        return Err(format!(
            "card rescue refused: conflict in leader: not_leader: {inner}; nothing was changed"
        ));
    }
    let (cur, proof, spec_link) = read_reservation(project, home, card, req)?;
    let Some(wt) = recorded_worktree(project, cur.worktree.as_deref())? else {
        return Ok(nothing_to_rescue(card, req.generation, "gone"));
    };
    let wt = wt.as_path();
    early_reclaim::on_reserved_branch(wt, cur.branch.as_deref())
        .map_err(|e| refuse("branch", e))?;
    in_progress_state(wt)?;
    match early_reclaim::processes_in(wt) {
        Ok(0) => {}
        Ok(n) => {
            return Err(refuse(
                "process",
                format!("{n} running process(es) have the worktree as their working folder"),
            ));
        }
        Err(e) => {
            return Err(refuse(
                "process",
                format!("no process probe answered, so a process in the worktree is not ruled out ({e})"),
            ));
        }
    }
    let state = super::early_reclaim::state_prefix(wt);
    let raw = git_entries(
        wt,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )
    .map_err(|e| refuse("worktree", format!("its status could not be read: {e}")))?;
    let entries: Vec<(&str, &str)> = raw
        .iter()
        .filter(|e| !early_reclaim::is_tool_cache_entry(&state, e))
        .filter_map(|e| parse_entry(e))
        .collect();
    if entries.is_empty() {
        return Ok(nothing_to_rescue(card, req.generation, "clean"));
    }
    screen(wt, &entries)?;
    let counts = count_entries(&entries);

    let branch = cur.branch.clone().unwrap_or_default();
    let spec = spec_link.or_else(|| spec_named_by_branch(wt, &branch));
    let trailers = trailer_text(spec.as_deref(), &cur.holder, wt);
    let name = super::input::card_name(card);
    let message = commit_message(
        spec.as_deref(),
        &cur.holder,
        req.generation,
        &reason,
        &counts,
        &trailers,
    );
    let commit = commit_all(wt, &state, &message)?;
    let undo = format!("git -C {} revert {commit}", wt.display());

    let detail = json!({
        "commit": commit,
        "branch": branch,
        "worktree": wt.to_string_lossy(),
        "files": counts.json(),
        "proof": proof,
    });
    let (id, mut ledger) = open_for_write(project, home)?;
    reservation::record_rescue(
        &mut ledger,
        card,
        req.generation,
        &cur.holder,
        req.by,
        &reason,
        &detail,
    )
    .map_err(|e| {
        format!(
            "card rescue: the commit {commit} was made in {} but the ledger did not record it \
             ({e}); the commit stays on the branch, and `{undo}` takes it back",
            wt.display()
        )
    })?;
    Ok(json!({
        "action": "rescue", "outcome": "committed", "project_id": id,
        "card": name, "generation": req.generation, "holder": cur.holder,
        "by": req.by, "reason": reason,
        "worktree": wt.to_string_lossy(), "branch": branch,
        "commit": commit, "files": counts.json(), "proof": proof,
        "undo": undo, "events": 1, "writes": true,
    }))
}

/// The answer for a worktree with nothing to commit: no write.
fn nothing_to_rescue(card: i64, generation: i64, worktree: &str) -> Value {
    json!({
        "action": "rescue", "outcome": "nothing_to_rescue",
        "card": super::input::card_name(card), "generation": generation,
        "worktree": worktree, "events": 0, "writes": false,
    })
}

/// The reservation, the proof of the holder's end and the SPEC the card links. Refuses what
/// `card rescue` may not touch: no reservation, another generation, a reservation that is not
/// `held`, the caller's own, and a live lease whose holder is not proven gone.
fn read_reservation(
    project: &Path,
    home: &Path,
    card: i64,
    req: &RescueRequest<'_>,
) -> Result<(Reservation, Value, Option<String>)> {
    let id = crate::ledger::command::project_id_of(project)
        .map_err(|e| format!("card rescue refused: {e}"))?;
    let ro = ledger::open_read_only(home, &id).map_err(|e| format!("card rescue refused: {e}"))?;
    let cur = reservation::current(ro.conn(), card)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| refuse("reservation", "the card has no reservation"))?;
    if cur.generation != req.generation {
        return Err(refuse(
            "generation",
            format!(
                "the card's reservation is at generation {}, not {}",
                cur.generation, req.generation
            ),
        ));
    }
    if cur.status != "held" {
        return Err(refuse(
            "reservation",
            format!("the reservation is {}, not held", cur.status),
        ));
    }
    if req.session == Some(cur.holder.as_str()) {
        return Err(refuse(
            "holder",
            "the reservation is held by this session; commit its work with git",
        ));
    }
    let clock = ro
        .conn()
        .query_row("SELECT unixepoch()", [], |r| r.get::<_, i64>(0))
        .map_err(|e| format!("card rescue refused: the ledger clock cannot be read: {e}"))?;
    let proof = if reservation::lease_ended(cur.lease_until, clock) {
        json!({"liveness": "lease-ended"})
    } else {
        let host = reservation::host_process_of(ro.conn(), card, cur.generation, &cur.holder);
        early_reclaim::holder_gone_detail(project, &cur, clock, host.as_ref()).map_err(|why| {
            refuse(
                "lease_live",
                format!(
                    "lease_live: a rescue of a live reservation needs the proof that the holder \
                     is gone, and {why}"
                ),
            )
        })?
    };
    let spec = super::spec_link::kind_and_spec(ro.conn(), card)
        .ok()
        .flatten()
        .and_then(|(_, spec)| spec);
    Ok((cur, proof, spec))
}

/// Refuses a worktree in the middle of a merge, a rebase, a cherry-pick or a revert, and one with
/// an unmerged path: a commit there would record a half-made state.
fn in_progress_state(wt: &Path) -> Result<()> {
    for (marker, what) in [
        ("MERGE_HEAD", "a merge"),
        ("CHERRY_PICK_HEAD", "a cherry-pick"),
        ("REVERT_HEAD", "a revert"),
        ("REBASE_HEAD", "a rebase"),
    ] {
        if git_output(wt, &["rev-parse", "-q", "--verify", marker]).is_some() {
            return Err(refuse(
                "state",
                format!("{what} is in progress in the worktree"),
            ));
        }
    }
    if let Some(dir) = git_output(wt, &["rev-parse", "--absolute-git-dir"]) {
        let dir = Path::new(dir.trim_end_matches('\n'));
        for name in ["rebase-merge", "rebase-apply"] {
            if dir.join(name).exists() {
                return Err(refuse(
                    "state",
                    "a rebase is in progress in the worktree".to_string(),
                ));
            }
        }
    }
    let unmerged =
        git_entries(wt, &["diff", "--name-only", "--diff-filter=U", "-z"]).map_err(|e| {
            refuse(
                "worktree",
                format!("its unmerged paths could not be read: {e}"),
            )
        })?;
    if !unmerged.is_empty() {
        return Err(refuse(
            "unmerged",
            format!("the worktree has unmerged path(s): {}", unmerged.join(", ")),
        ));
    }
    Ok(())
}

/// Refuses a change that has a credential-shaped name or an added line shaped like a credential.
/// The value is never named. Reads only; nothing is staged.
fn screen(wt: &Path, entries: &[(&str, &str)]) -> Result<()> {
    for (code, path) in entries {
        let last = path.rsplit('/').next().unwrap_or(path);
        if crate::check_tree::secret_name_here(last) || crate::go_state::has_secret_component(path)
        {
            return Err(refuse(
                "secret",
                format!("{path} has a credential-shaped name; it is not committed"),
            ));
        }
        if code.contains('D') {
            continue;
        }
        let text = if *code == "??" {
            untracked_text(&wt.join(path), path)?
        } else {
            added_lines(wt, path)?
        };
        for (n, line) in text.lines().enumerate() {
            if let Some(kind) = crate::agents_local_merge::secret_kind(line) {
                return Err(refuse(
                    "secret",
                    format!(
                        "{path} line {n} looks like a {kind}; it is not committed",
                        n = n + 1
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// The whole content of an untracked regular file, lossy as text (the bytes that `git add` would
/// stage, never a prefix of them); empty for a link or a folder (git stages a link as the link,
/// not its target). A file above `SCREEN_BYTES` or one that cannot be read is refused: a value
/// past the cap would otherwise pass a screen that never read it.
fn untracked_text(path: &Path, shown: &str) -> Result<String> {
    use std::io::Read as _;
    let unreadable = |why: &dyn std::fmt::Display| {
        refuse(
            "worktree",
            format!("{shown} could not be read for the credential screen: {why}"),
        )
    };
    let meta = std::fs::symlink_metadata(path).map_err(|e| unreadable(&e))?;
    if !meta.is_file() {
        return Ok(String::new());
    }
    if meta.len() > SCREEN_BYTES {
        return Err(refuse(
            "worktree",
            format!("{shown} is larger than {SCREEN_BYTES} bytes and cannot be screened for credentials; it is not committed"),
        ));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(SCREEN_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| unreadable(&e))?;
    if bytes.len() as u64 > SCREEN_BYTES {
        return Err(refuse(
            "worktree",
            format!("{shown} grew while it was read and cannot be screened; it is not committed"),
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// The lines a tracked file gains against `HEAD`, without their `+`.
fn added_lines(wt: &Path, path: &str) -> Result<String> {
    let diff = git_output(
        wt,
        &[
            "diff",
            "HEAD",
            "-U0",
            "--text",
            "--no-ext-diff",
            "--no-color",
            "--",
            path,
        ],
    )
    .ok_or_else(|| {
        refuse(
            "worktree",
            format!("the change of {path} could not be read for the credential screen"),
        )
    })?;
    if diff.len() as u64 > SCREEN_BYTES {
        return Err(refuse(
            "worktree",
            format!("the change of {path} is larger than {SCREEN_BYTES} bytes and cannot be screened for credentials; it is not committed"),
        ));
    }
    Ok(added_text(&diff))
}

/// The added lines of a one-file `git diff -U0`, without their `+`. The file header (`+++ b/…`)
/// comes before the first `@@` line and is skipped; after it every `+` line is an added line,
/// also one whose own text starts with `++`.
fn added_text(diff: &str) -> String {
    diff.lines()
        .skip_while(|l| !l.starts_with("@@"))
        .filter(|l| l.starts_with('+'))
        .map(|l| &l[1..])
        .collect::<Vec<_>>()
        .join("\n")
}

/// The trailer lines of the commit: `Moai-Spec` when there is a SPEC, the holder's session (the
/// rescued work is the holder's, so the audit gate reads it as the holder's) with the worktree key,
/// and `Moai-Verified: none`.
fn trailer_text(spec: Option<&str>, holder: &str, wt: &Path) -> String {
    let get = |name: &str| (name == crate::session_current::SOURCES[0]).then(|| holder.to_string());
    let key = crate::trailers::worktree_key(wt);
    let none = ["none".to_string()];
    let built = match spec {
        Some(spec) => crate::trailers::format_verified(spec, &none, get, key.as_deref()),
        None => crate::trailers::format_session_only(&none, get, key.as_deref()),
    };
    let text = built
        .ok()
        .and_then(|v| v["text"].as_str().map(str::to_string))
        .unwrap_or_default();
    if text.is_empty() {
        "Moai-Verified: none\n".to_string()
    } else {
        text
    }
}

/// Stages every change but the tool cache and commits it with `message`, as one commit, running
/// the repository's hooks. Returns the commit id.
fn commit_all(wt: &Path, state: &str, message: &str) -> Result<String> {
    let cache = format!(":(top,exclude){state}");
    let go_cache = ":(top,exclude).moai/state/";
    // The tool's own output under the root `target/` is no work either (the same judgment as
    // `is_tool_cache_entry`, SPEC-20261218-target-output-clean REQ-5).
    let target = ":(top,exclude)target/";
    git_write(
        wt,
        &["add", "-A", "--", ".", &cache, go_cache, target],
        None,
    )
    .map_err(|e| {
        format!("card rescue refused: git could not stage the changes: {e}; nothing was committed")
    })?;
    git_write(wt, &["commit", "-q", "-F", "-"], Some(message)).map_err(|e| {
        format!(
            "card rescue refused: git did not commit: {e}; the changes are staged in {} and \
             nothing was committed",
            wt.display()
        )
    })?;
    let head = git_output(wt, &["rev-parse", "HEAD"]).ok_or_else(|| {
        "card rescue: the commit was made but its id could not be read".to_string()
    })?;
    Ok(head.trim().to_string())
}

/// One git command that writes, in `dir`, with the message on its standard input when given.
/// The environment is scrubbed like every spawn; hooks run.
fn git_write(dir: &Path, args: &[&str], stdin: Option<&str>) -> std::result::Result<(), String> {
    let program = std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string());
    let mut cmd = std::process::Command::new(program);
    crate::identity::scrub_git_env(&mut cmd);
    cmd.arg("-C").arg(dir).args(args);
    cmd.stdin(if stdin.is_some() {
        std::process::Stdio::piped()
    } else {
        std::process::Stdio::null()
    })
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("git could not start: {e}"))?;
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(text.as_bytes())
            .map_err(|e| format!("git did not take the message: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("git did not finish: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let first = said
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no message");
    let first: String = first.chars().take(200).collect();
    Err(format!(
        "git {} and said: {first}",
        out.status
            .code()
            .map_or("was stopped by a signal".to_string(), |c| format!(
                "exited with {c}"
            ))
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// REQ-5: an entry is its two status letters and its path; a rename carries the new path.
    #[test]
    fn an_entry_splits_into_status_and_path() {
        assert_eq!(parse_entry(" M src/a.rs"), Some((" M", "src/a.rs")));
        assert_eq!(parse_entry("?? new file.txt"), Some(("??", "new file.txt")));
        assert_eq!(parse_entry("R  new.rs"), Some(("R ", "new.rs")));
        assert_eq!(parse_entry("??"), None);
        assert_eq!(parse_entry(""), None);
    }

    /// REQ-7: only the file header is skipped; an added line whose text starts with `++` is read.
    #[test]
    fn an_added_line_that_starts_with_plus_signs_is_read() {
        let diff = "diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n\
                    @@ -1,0 +2,3 @@\n+plain\n+++ token\n++++\n-gone\n";
        assert_eq!(added_text(diff), "plain\n++ token\n+++");
        assert_eq!(added_text("diff --git a/x b/x\n+++ b/x\n"), "");
    }

    /// REQ-9: the counts split deleted, added (new or staged-new) and changed.
    #[test]
    fn the_counts_split_deleted_added_and_changed() {
        let entries = [
            (" M", "a"),
            ("M ", "b"),
            (" D", "c"),
            ("D ", "d"),
            ("??", "e"),
            ("A ", "f"),
            ("R ", "g"),
        ];
        assert_eq!(
            count_entries(&entries),
            Counts {
                changed: 3,
                added: 2,
                deleted: 2
            }
        );
    }

    /// REQ-8: the subject names the SPEC, or none; the trailers end the message.
    #[test]
    fn the_message_names_the_spec_and_ends_with_the_trailers() {
        let counts = Counts {
            changed: 1,
            added: 2,
            deleted: 3,
        };
        let with = commit_message(
            Some("SPEC-20261209-card-rescue-wip"),
            "00000001-0000-4000-8000-000000000001",
            3,
            "session ended",
            &counts,
            "Moai-Verified: none\n",
        );
        assert!(
            with.starts_with(
                "wip(SPEC-20261209-card-rescue-wip): rescued unfinished work of session 00000001\n"
            ),
            "{with}"
        );
        assert!(with.contains("Reason: session ended"), "{with}");
        assert!(with.ends_with("Moai-Verified: none\n"), "{with}");
        let without = commit_message(None, "abcdef0123456789", 1, "r", &counts, "T\n");
        assert!(
            without.starts_with("wip: rescued unfinished work of session abcdef01\n"),
            "{without}"
        );
    }

    /// REQ-8: a branch `<kind>/<slug>-<yyyymmdd>` names the SPEC of that slug and date only when
    /// the SPEC folder is there.
    #[test]
    fn a_branch_names_its_spec_only_when_the_folder_exists() {
        let dir = tempfile::tempdir().unwrap();
        let spec = dir.path().join(".moai/specs/SPEC-20261209-card-rescue-wip");
        std::fs::create_dir_all(&spec).unwrap();
        std::fs::write(spec.join("spec.md"), "x").unwrap();
        assert_eq!(
            spec_named_by_branch(dir.path(), "spec/card-rescue-wip-20261209"),
            Some("SPEC-20261209-card-rescue-wip".to_string())
        );
        assert_eq!(
            spec_named_by_branch(dir.path(), "card/other-20261209"),
            None
        );
        assert_eq!(spec_named_by_branch(dir.path(), "main"), None);
        assert_eq!(spec_named_by_branch(dir.path(), "x/-20261209"), None);
        assert_eq!(spec_named_by_branch(dir.path(), "x/a-2026120"), None);
    }
}
