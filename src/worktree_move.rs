//! `worktree-move-plan` / `worktree-move-apply` (Issue #2723): an inventory of a clone's
//! linked worktrees with a preview of moving each into one common root as
//! `<root>/<project>-<name>`, and a move that runs only on a fresh, identical preview.
//!
//! Without `--root` the root is the primary checkout's `.claude/worktrees`
//! (SPEC-20261122-worktree-place REQ-20), also when the call comes from a linked worktree, and
//! the destination name is the one `worktree-plan` gives a new worktree
//! (`crate::home_workdir::worktree_name`), so a moved worktree and a new one sit side by side
//! (#2835 D3, user instruction #1975 6866725877); `--root` names another absolute folder. Two
//! worktrees that map to the same destination name never merge. The project key (`<repository
//! folder name>-<first 12 hex of clone_id>`) is still reported to name the clone. Without a
//! root, a worktree in the project's `.claude/worktrees`, in the home worktree folder or in the
//! Go generation's `<HOME>/.moai/worktrees/projects/` is kept, and so is one that holds any of
//! those folders (REQ-21); HOME is read only to recognise those places, and a call without a
//! root is refused when it cannot be read (REQ-22). With `--root`, worktrees already in the
//! root and in the Go generation's folder are kept. `location` names the place of each, and a
//! kept one is never moved. The earlier HOME state folder is never opened or followed
//! (SPEC-20261123-home-state-retire REQ-18): a worktree that lives under it is an ordinary
//! `other` one.
//!
//! A root inside a worktree is refused; the one exception is the primary checkout's own
//! `.claude/worktrees` folder, compared after links are resolved. When the root is that place
//! and `.claude` or `.claude/worktrees` is a symbolic link, the preview and the move answer
//! `would_refuse` and go on, and a call that moves records one line (observe mode, REQ-23).
//!
//! A worktree is a move candidate only when every fact was read and none blocks it. Blocked:
//! the main worktree (git cannot move it), a bare entry, a missing (prunable) or locked
//! worktree, one holding submodules (git cannot move it), uncommitted or untracked files,
//! commits on no remote-tracking ref (no fetch is made), a stash entry of its branch, a
//! process working inside it, the caller's own directory inside it, a branch the caller's
//! observations list as held (HOLD, unconfirmed handoff) and, without those observations, the
//! hold check itself (`hold_check_not_run`). A fact that cannot be read blocks with its name.
//!
//! A root below `<HOME>/.moai` is refused when `.moai` or a folder between it and the root is a
//! symbolic link (SPEC-20261124-home-state-link-refusal); the apply recomputes the plan first,
//! so it is refused the same way before it writes anything.
//!
//! The plan writes nothing (git runs with `--no-optional-locks` and a scrubbed environment).
//! The apply recomputes the plan, refuses before any write unless the digest is the same,
//! re-checks each candidate for processes and open files right before moving it, and moves it
//! with `git worktree move` (never `--force`). Then it checks that git lists the worktree at
//! its new path with the same HEAD and branch and that git works inside it; if not, it runs
//! `git worktree repair` there once and checks again. The answer names, for each moved
//! worktree, the `git worktree move` that puts it back. Nothing else under the project's
//! state folders is written; the only folder created is `<root>` itself. A move into the
//! project's `.claude/worktrees` leaves that folder listed in the repository's local exclude
//! file (`crate::home_workdir::ensure_place_ignored`), and a failure there is named in the
//! answer without undoing a move.

use crate::identity::scrub_git_env;
use crate::worktree_report::parse_worktree_list;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

type Result<T> = std::result::Result<T, String>;

/// The observations file (typed JSON, unknown keys rejected). Without `holds` the hold check
/// has not run and every worktree is blocked by it.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observations {
    pub schema_version: u32,
    #[serde(default)]
    pub holds: Option<HoldsObservation>,
}

/// Branches that must not move, as read from the forge (HOLD rows, claims whose handoff is
/// not confirmed). An empty list is an observation that nothing is held.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldsObservation {
    pub source: String,
    pub branches: Vec<HeldBranch>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldBranch {
    pub branch: String,
    /// `hold` or `handoff_pending`.
    pub reason: String,
}

const HOLD_REASONS: &[&str] = &["hold", "handoff_pending"];

/// Reads the observations file; none means `schema_version` 1 with no part observed.
pub fn read_observations(path: Option<&Path>) -> Result<Observations> {
    match path {
        None => Ok(Observations {
            schema_version: 1,
            ..Default::default()
        }),
        Some(p) => {
            let text = fs::read_to_string(p)
                .map_err(|e| format!("observations file unavailable: {}: {e}", p.display()))?;
            serde_json::from_str(&text).map_err(|e| format!("invalid observations: {e}"))
        }
    }
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let mut cmd = Command::new(crate::program::resolve("git"));
    scrub_git_env(&mut cmd);
    let out = cmd
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A folder name of 1 to 64 of ASCII letters, digits, `.`, `_`, `-`; anything else becomes
/// `-`, and a name that would be empty or start with `.` is prefixed with `p`.
fn safe_name(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .take(64)
        .collect();
    if s.is_empty() || s.starts_with('.') {
        s.insert(0, 'p');
    }
    s
}

/// `<folder name>-<12 hex>` from the primary worktree's folder name and the clone id.
pub fn project_key(primary_name: &str, clone_id: &str) -> Result<String> {
    let hex = clone_id.strip_prefix("sha256:").unwrap_or(clone_id);
    if hex.len() < 12 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("clone id unavailable".into());
    }
    Ok(format!("{}-{}", safe_name(primary_name), &hex[..12]))
}

/// The root must be absolute and plain (no `.` or `..` part); it is not created here.
fn check_root(root: &Path) -> Result<()> {
    if !root.is_absolute() {
        return Err("--root must be an absolute path".into());
    }
    // `components()` drops an inner `.`, so the text is read part by part.
    let text = root.to_string_lossy();
    if text.split(['/', '\\']).any(|p| p == "." || p == "..")
        || root.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err("--root must not contain `.` or `..` parts".into());
    }
    Ok(())
}

/// SPEC-20261124-home-state-link-refusal REQ-6, REQ-7: a root below the HOME state folder
/// `<HOME>/.moai` is refused when `.moai` or a folder between it and the root is a symbolic link,
/// because the apply creates the root and moves worktrees into it. A root outside `<HOME>/.moai`
/// is the caller's own choice and is not read for links (a temporary folder on macOS is one).
fn refuse_linked_move_root(root: &Path) -> Result<()> {
    match crate::home_workdir::home() {
        Ok(home) if home.is_absolute() => {
            crate::layout::refuse_linked_home_path(&crate::home_workdir::root(&home), root)
        }
        _ => Ok(()),
    }
}

fn has_submodules(wt: &Path) -> Option<bool> {
    if wt.join(".gitmodules").exists() {
        return Some(true);
    }
    let staged = git(wt, &["ls-files", "--stage"])?;
    Some(staged.lines().any(|l| l.starts_with("160000 ")))
}

/// REQ-22: the HOME a call without a root recognises the old home places by (`$HOME`, on
/// Windows `%USERPROFILE%`). Without it such a call is refused, so a worktree in an old home
/// place is never planned for a move.
fn home_for_default_root() -> Result<PathBuf> {
    let home = crate::home_workdir::home().map_err(|e| format!("{e}; pass --root"))?;
    if !home.is_absolute() {
        return Err("HOME is not an absolute path; pass --root".into());
    }
    Ok(home)
}

/// The checks a root passes before it is used, whether the caller named it or not.
fn refuse_root(root: &Path) -> Result<()> {
    check_root(root)?;
    refuse_linked_move_root(root)?;
    crate::worktree::refuse_in_build_folder(root, "--root")
}

/// The plan for the clone holding `project`; without `root` it is the primary checkout's
/// `.claude/worktrees`.
pub fn plan(project: &Path, root: Option<&Path>, obs: &Observations) -> Result<Value> {
    let default_home = match root {
        Some(_) => None,
        None => Some(home_for_default_root()?),
    };
    if obs.schema_version != 1 {
        return Err("observations schema_version must be 1".into());
    }
    if let Some(h) = &obs.holds {
        if h.source.trim().is_empty() {
            return Err("holds.source must name where the holds were read".into());
        }
        if let Some(b) = h
            .branches
            .iter()
            .find(|b| !HOLD_REASONS.contains(&b.reason.as_str()))
        {
            return Err(format!(
                "holds reason `{}` must be hold or handoff_pending",
                b.reason
            ));
        }
    }
    if let Some(r) = root {
        refuse_root(r)?;
    }
    let top = git(
        project,
        &["rev-parse", "--path-format=absolute", "--show-toplevel"],
    )
    .map(|s| PathBuf::from(s.trim()))
    .ok_or("not inside a git work tree")?;
    let listing =
        git(&top, &["worktree", "list", "--porcelain"]).ok_or("git worktree list failed")?;
    let entries = parse_worktree_list(&listing);
    let primary = entries
        .first()
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .ok_or("no worktree listed")?;
    let id = crate::identity::identity_in(&primary, None)?;
    let clone_id = id["clone_id"].as_str().ok_or("clone id unavailable")?;
    let name = primary
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let key = project_key(&name, clone_id)?;
    // `primary` is resolved, so this is the place as it stands with no link in it.
    let place = crate::home_workdir::place_root(&primary);
    let root = match root {
        Some(r) => r.to_path_buf(),
        None => {
            if entries.first().is_some_and(|e| e.bare) {
                return Err(
                    "the primary checkout is bare, so it has no .claude/worktrees; pass --root"
                        .into(),
                );
            }
            refuse_root(&place)?;
            place.clone()
        }
    };
    // REQ-23, observed: only a root in the place goes through its folders.
    let would_refuse = crate::home_workdir::place_owner(&primary, &root)
        .and_then(|_| crate::home_workdir::linked_place_report(&primary));
    let root_resolved = crate::worktree::resolve_existing(&root);
    let all_paths: Vec<PathBuf> = entries
        .iter()
        .filter(|e| !e.bare)
        .map(|e| fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone()))
        .collect();
    // The one folder inside a worktree that is accepted: the primary checkout's own place. A
    // link in it resolves elsewhere and gets no exception.
    if let Some(inside) = all_paths
        .iter()
        .find(|p| root_resolved.starts_with(p) && !(root_resolved == place && **p == primary))
    {
        return Err(format!(
            "--root lies inside the worktree {}; choose a folder outside every worktree",
            inside.display()
        ));
    }
    // #2835 D3: one level — destinations sit directly in the root.
    let project_root = root_resolved.clone();
    let home = crate::home_workdir::home().ok();
    // The folders whose direct children are named `home`: the root the caller named, or without
    // one the home worktree folder, as written and resolved.
    let home_roots: Vec<PathBuf> = match &default_home {
        None => vec![root_resolved.clone()],
        Some(h) => {
            let folder = crate::home_workdir::worktrees_root(h);
            vec![crate::worktree::resolve_existing(&folder), folder]
        }
    };
    let go_roots: Vec<PathBuf> = home
        .iter()
        .map(|h| crate::home_workdir::go_worktrees_root(h))
        .chain(
            home_roots
                .iter()
                .map(|r| r.join(crate::home_workdir::PROJECTS)),
        )
        .flat_map(|p| [fs::canonicalize(&p).unwrap_or_else(|_| p.clone()), p])
        .collect();
    // REQ-21: without a root, nothing in these folders moves, and neither does a worktree that
    // holds one of them. With a root the list is empty.
    let never_moved: Vec<PathBuf> = match &default_home {
        None => Vec::new(),
        Some(_) => std::iter::once(place.clone())
            .chain(home_roots.iter().cloned())
            .chain(go_roots.iter().cloned())
            .flat_map(|p| [crate::worktree::resolve_existing(&p), p])
            .collect(),
    };
    let cwd = std::env::current_dir()
        .ok()
        .and_then(|p| fs::canonicalize(p).ok());
    let cwds = crate::worktree_gc::process_cwds().map(|v| {
        v.into_iter()
            .map(|p| fs::canonicalize(&p).unwrap_or(p))
            .collect::<Vec<_>>()
    });
    let stashes = crate::lane_reset::stash_counts(&primary);

    let mut items = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let path = fs::canonicalize(&e.path).unwrap_or_else(|_| e.path.clone());
        let base = path
            .file_name()
            .map(|n| safe_name(&n.to_string_lossy()))
            .unwrap_or_else(|| "p".into());
        let destination = project_root.join(
            crate::home_workdir::worktree_name(&primary, &base)
                .unwrap_or_else(|_| format!("{}-{base}", safe_name(&name))),
        );
        let location = if i == 0 {
            "primary"
        } else {
            crate::home_workdir::location_in(&path, &home_roots, &go_roots, &primary)
        };
        let mut reasons: Vec<String> = Vec::new();
        let mut action = "move";
        if e.bare {
            reasons.push("bare".into());
        } else if i == 0 {
            reasons.push("main_worktree".into());
        } else if path == destination
            || matches!(location, "home" | "go")
            || never_moved
                .iter()
                .any(|p| path.starts_with(p) || p.starts_with(&path))
        {
            action = "keep";
        } else if e.prunable {
            reasons.push("missing".into());
        } else {
            if e.locked {
                reasons.push("locked".into());
            }
            match has_submodules(&path) {
                Some(true) => reasons.push("has_submodules".into()),
                Some(false) => {}
                None => reasons.push("submodule_check_unknown".into()),
            }
            match git(&path, &["status", "--porcelain", "--untracked-files=no"]) {
                Some(s) if s.trim().is_empty() => {}
                Some(_) => reasons.push("uncommitted".into()),
                None => reasons.push("status_unknown".into()),
            }
            match crate::worktree_gc::census(&path) {
                Some((0, _, _)) => {}
                Some(_) => reasons.push("untracked".into()),
                None => reasons.push("untracked_unknown".into()),
            }
            match git(
                &path,
                &["rev-list", "--count", "HEAD", "--not", "--remotes"],
            )
            .and_then(|t| t.trim().parse::<u64>().ok())
            {
                Some(0) => {}
                Some(_) => reasons.push("unpushed".into()),
                None => reasons.push("unpushed_unknown".into()),
            }
            let label = e.branch.clone().unwrap_or_else(|| "(no branch)".into());
            match &stashes {
                Some(s) if s.contains(&label) => reasons.push("stash".into()),
                Some(_) => {}
                None => reasons.push("stash_unknown".into()),
            }
            match &cwds {
                Some(list) if list.iter().any(|c| c.starts_with(&path)) => {
                    reasons.push("in_use".into())
                }
                Some(_) => {}
                None => reasons.push("process_check_unavailable".into()),
            }
            if cwd.as_ref().is_some_and(|c| c.starts_with(&path)) {
                reasons.push("current_directory".into());
            }
            match &obs.holds {
                None => reasons.push("hold_check_not_run".into()),
                Some(h) => {
                    for b in &h.branches {
                        if e.branch.as_deref() == Some(b.branch.as_str()) {
                            reasons.push(b.reason.clone());
                        }
                    }
                }
            }
            if destination.exists() || fs::symlink_metadata(&destination).is_ok() {
                reasons.push("destination_exists".into());
            }
        }
        if !reasons.is_empty() {
            action = "blocked";
        }
        items.push(json!({
            "path": path.display().to_string(),
            "location": location,
            "branch": e.branch,
            "head": e.head,
            "action": action,
            "reasons": reasons,
            "destination": if action == "blocked" && (e.bare || i == 0) { Value::Null } else { json!(destination.display().to_string()) },
        }));
    }
    // Two worktrees whose names map to one destination: neither moves.
    let moving: Vec<String> = items
        .iter()
        .filter(|it| it["action"] == "move")
        .filter_map(|it| it["destination"].as_str().map(str::to_string))
        .collect();
    for it in items.iter_mut() {
        let dest = it["destination"].as_str().map(str::to_string);
        if it["action"] == "move"
            && dest
                .as_ref()
                .is_some_and(|d| moving.iter().filter(|m| *m == d).count() > 1)
        {
            it["action"] = json!("blocked");
            it["reasons"] = json!(["destination_collision"]);
        }
    }
    let bound: Vec<Value> = items
        .iter()
        .map(|it| json!({"path": it["path"], "branch": it["branch"], "head": it["head"], "action": it["action"], "reasons": it["reasons"], "destination": it["destination"]}))
        .collect();
    let plan_digest = crate::digest(
        serde_json::to_string(&json!({"root": project_root, "items": bound}))
            .unwrap_or_default()
            .as_bytes(),
    );
    let count = |a: &str| items.iter().filter(|it| it["action"] == a).count();
    let state = if count("move") == 0 {
        "unchanged"
    } else {
        "changes"
    };
    let mut out = json!({
        "schema_version": 1,
        "project_key": key,
        "root": root_resolved.display().to_string(),
        "project_root": project_root.display().to_string(),
        "state": state,
        "totals": {"move": count("move"), "keep": count("keep"), "blocked": count("blocked")},
        "items": items,
        "holds_source": obs.holds.as_ref().map(|h| h.source.clone()),
        "plan_digest": plan_digest,
        "apply": "worktree-move-apply with the same --root and observations, this plan_digest and a permission reference, only after the user approves the moves",
        "network": "disabled",
        "writes": false,
    });
    if let Some(report) = would_refuse {
        out["would_refuse"] = report;
    }
    Ok(out)
}

fn listed(primary: &Path) -> Option<Vec<crate::worktree_report::WorktreeEntry>> {
    git(primary, &["worktree", "list", "--porcelain"]).map(|t| parse_worktree_list(&t))
}

/// After a move: git lists `dst` with the same HEAD and branch, no longer lists `src`, and
/// git runs inside `dst` at that HEAD.
fn verify(
    primary: &Path,
    src: &Path,
    dst: &Path,
    head: Option<&str>,
    branch: Option<&str>,
) -> bool {
    let Some(list) = listed(primary) else {
        return false;
    };
    let canon = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let at = list.iter().find(|e| canon(&e.path) == canon(dst));
    let still_src = list.iter().any(|e| e.path == src);
    let inside = git(dst, &["rev-parse", "HEAD"]).map(|s| s.trim().to_string());
    match at {
        Some(e) => {
            !still_src
                && e.head.as_deref() == head
                && e.branch.as_deref() == branch
                && inside.as_deref() == head
        }
        None => false,
    }
}

/// SPEC-20261127-home-write-check REQ-35, REQ-36: nothing is moved into or out of a HOME state
/// folder while that HOME is refused. Asked for the whole plan before its first move; without a
/// usable HOME there is none to ask about.
fn check_home_touched(plan: &Value) -> Result<()> {
    let Ok(home) = home_for_default_root() else {
        return Ok(());
    };
    let below = |it: &Value, key: &str| {
        let path = Path::new(it[key].as_str().unwrap_or_default());
        crate::home_write::under_state_folder(&home, path)
    };
    let touches = plan["items"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|it| it["action"] == "move" && (below(it, "path") || below(it, "destination")));
    if touches {
        crate::home_write::check(&home)?;
    }
    Ok(())
}

/// Act on a plan: recompute, compare digests, then move each `move` item.
pub fn apply(
    project: &Path,
    root: Option<&Path>,
    obs: &Observations,
    plan_digest: &str,
    permission_reference: &str,
) -> Result<Value> {
    if !crate::contract::permission_reference_ok(permission_reference) {
        return Err("permission reference required".into());
    }
    let fresh = plan(project, root, obs)?;
    if fresh["plan_digest"].as_str() != Some(plan_digest) {
        return Err("stale or altered plan: the recomputed digest differs; re-preview required, nothing was written".into());
    }
    let project_root = PathBuf::from(fresh["project_root"].as_str().unwrap_or_default());
    let primary = fresh["items"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|it| it["path"].as_str())
        .map(PathBuf::from)
        .ok_or("no primary worktree")?;
    check_home_touched(&fresh)?;
    let mut results = Vec::new();
    let mut not_done = 0usize;
    // Every destination git moved a worktree to, verified or not.
    let mut moved_to: Vec<PathBuf> = Vec::new();
    for it in fresh["items"].as_array().into_iter().flatten() {
        if it["action"] != "move" {
            continue;
        }
        let src = PathBuf::from(it["path"].as_str().unwrap_or_default());
        let dst = PathBuf::from(it["destination"].as_str().unwrap_or_default());
        let head = it["head"].as_str();
        let branch = it["branch"].as_str();
        let outcome: std::result::Result<&str, String> = (|| {
            if let Some(why) = crate::worktree_gc::busy_now(&src, false, None) {
                return Err(format!("refused: {why}"));
            }
            if dst.exists() || fs::symlink_metadata(&dst).is_ok() {
                return Err("refused: destination_exists".into());
            }
            fs::create_dir_all(&project_root)
                .map_err(|e| format!("could not create {}: {e}", project_root.display()))?;
            let mut cmd = Command::new(crate::program::resolve("git"));
            scrub_git_env(&mut cmd);
            let o = cmd
                .arg("-C")
                .arg(&primary)
                .args(["worktree", "move"])
                .arg(&src)
                .arg(&dst)
                .output()
                .map_err(|_| "git worktree move could not run".to_string())?;
            if !o.status.success() {
                return Err(format!(
                    "git worktree move refused: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                ));
            }
            moved_to.push(dst.clone());
            if verify(&primary, &src, &dst, head, branch) {
                return Ok("moved");
            }
            let mut cmd = Command::new(crate::program::resolve("git"));
            scrub_git_env(&mut cmd);
            let _ = cmd
                .arg("-C")
                .arg(&dst)
                .args(["worktree", "repair"])
                .output();
            if verify(&primary, &src, &dst, head, branch) {
                Ok("moved_after_repair")
            } else {
                Err("moved but not verified: git does not list it at the new path with the same HEAD and branch".into())
            }
        })();
        let revert = format!(
            "git -C {} worktree move {} {}",
            primary.display(),
            dst.display(),
            src.display()
        );
        let (status, detail, revert) = match outcome {
            Ok(s) => (s, Value::Null, json!(revert)),
            Err(e) => {
                not_done += 1;
                let moved = e.starts_with("moved but");
                (
                    if e.starts_with("refused") {
                        "refused"
                    } else {
                        "failed"
                    },
                    json!(e),
                    if moved { json!(revert) } else { Value::Null },
                )
            }
        };
        results.push(json!({
            "path": src.display().to_string(),
            "destination": dst.display().to_string(),
            "head": head,
            "branch": branch,
            "status": status,
            "detail": detail,
            "revert": revert,
        }));
    }
    // REQ-10: a move into the project's own place must not show in the main tree's status. The
    // exclude line follows the moves, and a failure is named and undoes nothing.
    let place = crate::worktree::resolve_existing(&crate::home_workdir::place_root(&primary));
    let place_exclude_error = moved_to
        .iter()
        .any(|dst| crate::worktree::resolve_existing(dst).starts_with(&place))
        .then(|| crate::home_workdir::ensure_place_ignored(&primary).err())
        .flatten();
    // REQ-23, observed: a call that moved something records the report it answers with.
    let record_error = fresh
        .get("would_refuse")
        .filter(|_| !moved_to.is_empty())
        .and_then(|report| {
            crate::hooks::append_receipt_line(
                &primary,
                crate::home_workdir::PLACE_LOG,
                &crate::home_workdir::place_receipt("worktree-move-apply", report),
            )
            .err()
        });
    let mut out = json!({
        "schema_version": 1,
        "project_key": fresh["project_key"],
        "project_root": fresh["project_root"],
        "plan_digest": plan_digest,
        "state": if results.is_empty() { "unchanged" } else if not_done == 0 { "applied" } else { "partial" },
        "results": results,
        "not_done": not_done,
        "rerun": "worktree-move-plan again: every moved worktree is `keep`",
    });
    if let Some(report) = fresh.get("would_refuse") {
        out["would_refuse"] = report.clone();
    }
    if let Some(err) = record_error {
        out["would_refuse_record_error"] = json!(err);
    }
    if let Some(err) = place_exclude_error {
        out["place_exclude_error"] = json!(err);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-20261124-identity-home-arg REQ-7: with a symlinked home state folder in the
    /// environment HOME the move plan answers as it does with a sound HOME.
    #[cfg(unix)]
    #[test]
    fn home_arg_claim_group_worktree_move_plan() {
        crate::identity::linked_home_test::run(
            module_path!(),
            "home_arg_claim_group_worktree_move_plan",
            |f| {
                let obs = Observations {
                    schema_version: 1,
                    holds: None,
                };
                let plan = plan(&f.project, Some(&f.scratch.join("moved")), &obs).unwrap();
                assert_eq!(plan["items"].as_array().map(Vec::len), Some(2), "{plan}");
                assert!(plan["project_key"].is_string(), "{plan}");
            },
        );
    }

    #[test]
    fn project_key_is_name_and_twelve_hex() {
        let id = format!("sha256:{}", "ab12".repeat(16));
        assert_eq!(
            project_key("moai-adk", &id).unwrap(),
            "moai-adk-ab12ab12ab12"
        );
        assert_eq!(
            project_key("my repo/x", &id).unwrap(),
            "my-repo-x-ab12ab12ab12"
        );
        assert_eq!(
            project_key(".hidden", &id).unwrap(),
            "p.hidden-ab12ab12ab12"
        );
        assert_eq!(project_key("", &id).unwrap(), "p-ab12ab12ab12");
        assert!(project_key("x", "sha256:zz").is_err());
        assert!(project_key("x", "sha256:abcdef01234").is_err());
        assert_eq!(project_key(&"n".repeat(80), &id).unwrap().len(), 64 + 13);
    }

    #[test]
    fn root_must_be_absolute_and_plain() {
        // An absolute root as this platform spells it: on Windows a path without a drive
        // prefix is not absolute, so the shapes are built on the platform's own form.
        #[cfg(windows)]
        let (plain, dotted, dotted_parent) = (
            Path::new(r"C:\a\b"),
            Path::new(r"C:\a\.\b"),
            Path::new(r"C:\a\..\b"),
        );
        #[cfg(not(windows))]
        let (plain, dotted, dotted_parent) =
            (Path::new("/a/b"), Path::new("/a/./b"), Path::new("/a/../b"));
        assert!(check_root(Path::new("rel/dir")).is_err());
        assert!(check_root(dotted_parent).is_err());
        assert!(check_root(dotted).is_err());
        assert!(check_root(plain).is_ok());
    }
}
