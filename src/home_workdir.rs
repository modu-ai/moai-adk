//! The MoAI work folders under the user's home (#2811 W2, user instruction 2026-11-13; leader
//! decisions D1–D8 in the Issue body and its latest leader comment).
//!
//! Everything lives under the HOME state folder `<HOME>/.moai` — no visible `~/moai` folder:
//! - `<HOME>/.moai/worktrees/<project>-<id>/` — where worktrees made before the worktree-place
//!   decision live; a new worktree is created in the project's `.claude/worktrees/<name>/`
//!   instead;
//! - `<HOME>/.moai/projects/` — a reserved name ([`projects_root`]); nothing creates projects
//!   there since `moai init` was removed (#2935 L3);
//! - `<HOME>/.moai/<service>/` — the default folder of a MoAI service such as `moai-stock`.
//!
//! `<HOME>` is `$HOME` on Unix and `%USERPROFILE%` on Windows, with the same folder name on
//! every OS (D1; no XDG or AppData, no new environment variable). The Go generation already
//! keeps its worktrees in `<HOME>/.moai/worktrees/projects/<project>/<name>` (D8, measured by
//! the leader): that folder is recognised, never moved or deleted, so `projects` is a reserved
//! name under `worktrees/` and never a Rust worktree name (D8b). Worktrees made before this
//! change stay where they are (`<primary>/.moai-cli/worktrees/*`, `.claude/worktrees/*`, D3);
//! [`location_of`] tells all of them apart. Nothing here creates a folder: the callers create
//! `worktrees/` or `projects/` when they first need it (D5).

use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The HOME state folder every OS uses (D1).
pub const STATE_DIR: &str = ".moai";
/// The home folder of the earlier worktrees, under [`STATE_DIR`]: the classifier still names it,
/// and no new worktree is made there (new ones go to the project's `.claude/worktrees`).
pub const WORKTREES: &str = "worktrees";
/// The default parent of new projects, under [`STATE_DIR`]; also the Go generation's folder
/// under [`WORKTREES`] (D8).
pub const PROJECTS: &str = "projects";
/// Reports, under [`STATE_DIR`]: `<HOME>/.moai/reports/<project>/` (C-126, user instruction
/// 2026-11-19). A report is a local record that may hold private text, so it is never saved inside
/// the repository.
pub const REPORTS: &str = "reports";
/// Names that are never a worktree folder or a service folder: the work folders themselves.
const RESERVED: &[&str] = &[WORKTREES, PROJECTS, REPORTS];

/// The user's home from the given environment values (D1): `HOME` on Unix, `USERPROFILE` on
/// Windows. An empty value counts as unset.
pub fn home_from(
    home: Option<OsString>,
    userprofile: Option<OsString>,
    windows: bool,
) -> Result<PathBuf> {
    let (value, name) = if windows {
        (userprofile, "USERPROFILE")
    } else {
        (home, "HOME")
    };
    value
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("home directory missing: {name} is not set"))
}

/// The user's home from this process's environment (D1).
pub fn home() -> Result<PathBuf> {
    home_from(
        std::env::var_os("HOME"),
        std::env::var_os("USERPROFILE"),
        cfg!(windows),
    )
}

/// `<HOME>/.moai`.
pub fn root(home: &Path) -> PathBuf {
    home.join(STATE_DIR)
}

/// `<HOME>/.moai/worktrees`.
pub fn worktrees_root(home: &Path) -> PathBuf {
    root(home).join(WORKTREES)
}

/// `<HOME>/.moai/projects`.
pub fn projects_root(home: &Path) -> PathBuf {
    root(home).join(PROJECTS)
}

/// The Go generation's worktree folder `<HOME>/.moai/worktrees/projects` (D8): recognised only.
pub fn go_worktrees_root(home: &Path) -> PathBuf {
    worktrees_root(home).join(PROJECTS)
}

/// `<HOME>/.moai/reports`.
pub fn reports_root(home: &Path) -> PathBuf {
    root(home).join(REPORTS)
}

/// `<HOME>/.moai/reports/<project>`: where a project's reports are saved (C-126). `<project>`
/// is [`project_name`], the part `worktree_name` also uses. Creates nothing.
pub fn reports_dir(home: &Path, project_root: &Path) -> Result<PathBuf> {
    Ok(reports_root(home).join(project_name(project_root)?))
}

/// A name made safe for one path component (D2): every character other than ASCII letters,
/// digits, `.`, `_` and `-` becomes `-`, runs of `-` collapse, and `-` and `.` are trimmed at
/// both ends. `None` when nothing is left.
pub fn safe_name(raw: &str) -> Option<String> {
    let mut out = String::new();
    for c in raw.chars() {
        let c = if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
            c
        } else {
            '-'
        };
        if c == '-' && out.ends_with('-') {
            continue;
        }
        out.push(c);
    }
    let out = out.trim_matches(|c| c == '-' || c == '.').to_string();
    (!out.is_empty()).then_some(out)
}

fn reserved(name: &str) -> bool {
    RESERVED.iter().any(|r| r.eq_ignore_ascii_case(name))
}

/// `<HOME>/.moai/<service>` for a MoAI service such as `moai-stock`. The name must already be
/// a safe component and not a reserved work folder name.
pub fn service_dir(home: &Path, service: &str) -> Result<PathBuf> {
    if safe_name(service).as_deref() != Some(service) || reserved(service) {
        return Err(format!(
            "invalid service name {service:?}: [A-Za-z0-9._-], not worktrees, projects or reports"
        ));
    }
    Ok(root(home).join(service))
}

/// The project's name as one path component: the safe form of the repository's top-level folder
/// name (D2). The worktree folder name (`worktree_name`) and the reports folder (`reports_dir`)
/// both start from it, so a project has one name under the MoAI home.
pub fn project_name(project_root: &Path) -> Result<String> {
    project_root
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(safe_name)
        .ok_or_else(|| "project folder name has no usable characters".to_string())
}

/// The folder name of a new worktree (D2): `<project>-<id>`, where `<project>` is the safe
/// form of the repository's top-level folder name and `<id>` the existing worktree naming
/// (`<issue>-<logical_key>`), also made safe. Never a reserved name (D8b).
pub fn worktree_name(project_root: &Path, id: &str) -> Result<String> {
    let project = project_name(project_root)?;
    let id = safe_name(id).ok_or("worktree id has no usable characters")?;
    let name = format!("{project}-{id}");
    if reserved(&name) {
        return Err(format!("worktree name {name} is reserved"));
    }
    Ok(name)
}

/// The one place of new worktrees of the checkout `primary`: `<primary>/.claude/worktrees`.
pub fn place_root(primary: &Path) -> PathBuf {
    primary.join(".claude").join("worktrees")
}

/// The folder of a new worktree: `<project_root>/.claude/worktrees/<name>` — the one place
/// a new worktree is created (the worktree-place decision). The old places keep their names
/// in [`location_of`] and [`location_in`], and nothing here creates the folder: the callers
/// create it when they first need it.
pub fn worktree_dir(project_root: &Path, id: &str) -> Result<PathBuf> {
    Ok(place_root(project_root).join(worktree_name(project_root, id)?))
}

/// The ancestor of `folder` that is the primary checkout under another spelling, when `folder`
/// sits below that checkout's `.claude/worktrees`: the ancestors are compared by what they resolve
/// to, never by how the path was written, so a path spelled through a linked parent (on macOS
/// `/tmp` is a link to `/private/tmp`) still finds its owner. The `.claude` and
/// `.claude/worktrees` links themselves are not followed to reach the owner, because the walk
/// stops at the first ancestor that is the primary and has the place below it. The two place
/// parts are read ignoring case, because a disk that ignores case (APFS, NTFS) makes
/// `.CLAUDE/worktrees` the same folder; on a disk that does not, the name still only widens the
/// check, which refuses links and nothing else. `None` when `folder` is not inside the place of
/// that checkout.
pub fn place_owner(primary: &Path, folder: &Path) -> Option<PathBuf> {
    let want = crate::worktree::resolve_existing(primary);
    folder.ancestors().skip(1).find_map(|a| {
        let inside = folder.strip_prefix(a).ok().is_some_and(|rest| {
            let mut parts = rest.components().filter_map(|c| c.as_os_str().to_str());
            parts
                .next()
                .is_some_and(|p| p.eq_ignore_ascii_case(".claude"))
                && parts
                    .next()
                    .is_some_and(|p| p.eq_ignore_ascii_case("worktrees"))
        });
        (inside && crate::worktree::resolve_existing(a) == want).then(|| a.to_path_buf())
    })
}

/// Why a worktree path is refused: a short `reason` for the answer and a `detail` that names the
/// path.
#[derive(Debug, PartialEq, Eq)]
pub struct PlaceRefusal {
    pub reason: &'static str,
    pub detail: String,
}

/// The verdict on a worktree path against the place of the primary checkout `primary`
/// (REQ-13): the path is refused when it holds a `.` or `..` part, when it lies in the place and
/// runs through a link, or when it lies in the place by name and resolves outside it. A path
/// outside the place passes untouched.
pub fn place_verdict(primary: &Path, target: &Path) -> std::result::Result<(), PlaceRefusal> {
    // A `.` or `..` part is refused as text, plainly: `Path::components` drops an interior `.`
    // and a `..` is folded by the file system after a link was followed, so neither can be
    // judged by the parts the path is made of.
    let text = target.to_string_lossy();
    if text.split(['/', '\\']).any(|p| p == "." || p == "..") {
        return Err(PlaceRefusal {
            reason: "place_path_refused",
            detail: format!(
                "worktree path refused: {} holds a '.' or '..' part; give the path without it and nothing was changed",
                target.display()
            ),
        });
    }
    // Outside the place of that checkout the path is the caller's own business.
    let Some(owner) = place_owner(primary, target) else {
        return Ok(());
    };
    // Inside it: no link in any existing part from the owner down ...
    refuse_linked_place(&owner, target).map_err(|detail| PlaceRefusal {
        reason: "place_is_a_link",
        detail,
    })?;
    // ... and the real path of the target lies under the real place of the owner.
    let place = crate::worktree::resolve_existing(&owner)
        .join(".claude")
        .join("worktrees");
    if !crate::worktree::resolve_existing(target).starts_with(&place) {
        return Err(PlaceRefusal {
            reason: "place_path_refused",
            detail: format!(
                "worktree path refused: {} resolves outside {}; nothing was changed",
                target.display(),
                place.display()
            ),
        });
    }
    Ok(())
}

/// Refuses a worktree place that runs through a link: `<project>/.claude`, `<project>/.claude/
/// worktrees`, the `folder` of the new worktree and every part between them must not be symbolic
/// links (REQ-13). Nothing is followed or changed; the error names the linked path. `project` is
/// the primary checkout.
pub fn refuse_linked_place(project: &Path, folder: &Path) -> Result<()> {
    // Every part between the project and the folder is looked at as it is written, so a link
    // is found whatever the spelling (a disk that ignores case resolves `.CLAUDE` to the real
    // folder) and a link in a middle part is found as well. A folder that is not below the
    // project keeps the three named parts.
    let claude = project.join(".claude");
    let mut parts: Vec<PathBuf> = vec![claude.clone(), claude.join("worktrees")];
    if let Ok(rest) = folder.strip_prefix(project) {
        let mut at = project.to_path_buf();
        parts = rest
            .components()
            .map(|c| {
                at.push(c.as_os_str());
                at.clone()
            })
            .collect();
    } else {
        parts.push(folder.to_path_buf());
    }
    match parts
        .into_iter()
        .find(|path| std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()))
    {
        Some(path) => Err(format!(
            "worktree place refused: {} is a link; it is not followed and nothing was changed",
            path.display()
        )),
        None => Ok(()),
    }
}

// ---- observed refusals (a new check starts by reporting; nothing is refused by these) ----

/// The receipt log of the observed place checks: one line per call that creates or moves a
/// worktree and answers `would_refuse`.
pub(crate) const PLACE_LOG: &str = "worktree-place.jsonl";

/// The `would_refuse` entry for a new-worktree `path` that is not directly
/// `<primary>/.claude/worktrees/<name>` (REQ-2); `None` for a path directly in the place. The
/// owner of the place is compared by what it resolves to, so a linked spelling of the primary
/// checkout is the same checkout; the two place folders are compared as written.
pub(crate) fn outside_place_report(primary: &Path, path: &Path) -> Option<Value> {
    let direct = path.file_name().is_some()
        && path.parent().is_some_and(|dir| {
            dir.ends_with(".claude/worktrees")
                && dir.ancestors().nth(2).is_some_and(|owner| {
                    crate::worktree::resolve_existing(owner)
                        == crate::worktree::resolve_existing(primary)
                })
        });
    (!direct).then(|| {
        json!({
            "code": "path_outside_place",
            "why": format!(
                "{} is not directly inside {}, the place of new worktrees; the call goes on as \
                 given (observed only, nothing is refused yet)",
                path.display(),
                place_root(primary).display()
            ),
        })
    })
}

/// The `would_refuse` entry for a `.claude` or `.claude/worktrees` of `primary` that is a
/// symbolic link (REQ-23), judged by [`refuse_linked_place`]; `None` when neither is one.
pub(crate) fn linked_place_report(primary: &Path) -> Option<Value> {
    refuse_linked_place(primary, &place_root(primary)).err()?;
    let claude = primary.join(".claude");
    let link = if std::fs::symlink_metadata(&claude).is_ok_and(|m| m.file_type().is_symlink()) {
        claude
    } else {
        place_root(primary)
    };
    Some(json!({
        "code": "place_is_a_link",
        "why": format!(
            "{} is a link, so the worktree place lies behind it; the call goes on as before \
             (observed only, nothing is refused yet)",
            link.display()
        ),
    }))
}

/// The line of [`PLACE_LOG`] for the `report` of a `command` that created or moved.
pub(crate) fn place_receipt(command: &str, report: &Value) -> Value {
    let unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    json!({
        "schema_version": 1,
        "kind": "would_refuse",
        "command": command,
        "code": report["code"],
        "why": report["why"],
        "unix_ms": unix_ms,
    })
}

/// The line this module adds to a repository's local exclude file, anchored at the root.
const PLACE_EXCLUDE_LINE: &str = "/.claude/worktrees/";

/// One git call in `dir` with the inherited git variables removed; the exit code (when the
/// process ran and was not killed) and the trimmed stdout.
fn git_code(dir: &Path, args: &[&str]) -> Option<(i32, String)> {
    let mut cmd = std::process::Command::new(crate::program::resolve("git"));
    crate::identity::scrub_git_env(&mut cmd);
    let out = cmd.args(args).current_dir(dir).output().ok()?;
    Some((
        out.status.code()?,
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
    ))
}

/// The primary checkout of the repository `dir` belongs to: the first entry of
/// `git worktree list`, whatever linked worktree or subfolder `dir` is. `None` for a bare
/// repository or when git cannot say.
fn primary_checkout(dir: &Path) -> Option<PathBuf> {
    let (code, out) = git_code(dir, &["worktree", "list", "--porcelain"])?;
    if code != 0 {
        return None;
    }
    let mut lines = out.lines();
    let first = lines.next()?.strip_prefix("worktree ")?;
    if lines.take_while(|l| !l.is_empty()).any(|l| l == "bare") {
        return None;
    }
    Some(PathBuf::from(first))
}

/// Makes sure the repository's local exclude file lists the project's worktree folder, so a
/// worktree made there does not show in the main tree's status (REQ-10). `project` may be the
/// primary checkout, a linked worktree or a subfolder: the folder is checked and the line is
/// written for the primary checkout, where the line is anchored. Does nothing when git already
/// ignores the folder (a tracked ignore file, the user's own list or an earlier call). The line
/// goes to `<common git dir>/info/exclude`, which every linked worktree shares and which is
/// never committed; a link in the way is not followed and is an error that names the exclude
/// file (REQ-11). The folder itself is not created.
pub fn ensure_place_ignored(project: &Path) -> Result<()> {
    let primary = primary_checkout(project).ok_or_else(|| {
        "local exclude file not changed: the primary checkout is unknown".to_string()
    })?;
    match git_code(&primary, &["check-ignore", "-q", "--", ".claude/worktrees/"]) {
        Some((0, _)) => return Ok(()),
        Some((1, _)) => {}
        _ => return Err("local exclude file not changed: git could not say whether the worktree folder is ignored".into()),
    }
    let common = match git_code(
        &primary,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ) {
        Some((0, dir)) if !dir.is_empty() => PathBuf::from(dir),
        _ => return Err("local exclude file not changed: the git common folder is unknown".into()),
    };
    let info = common.join("info");
    match std::fs::symlink_metadata(&info) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return Err("local exclude file not written: info is a link or not a folder".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(&info)
            .map_err(|e| format!("local exclude file not written: info folder: {e}"))?,
        Err(e) => return Err(format!("local exclude file not written: info folder: {e}")),
    }
    let exclude = info.join("exclude");
    let mut existing = Vec::new();
    match std::fs::symlink_metadata(&exclude) {
        Ok(m) if m.is_file() => {
            existing = std::fs::read(&exclude)
                .map_err(|e| format!("local exclude file not written: read: {e}"))?;
        }
        Ok(_) => {
            return Err("local exclude file not written: exclude is a link or not a file".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("local exclude file not written: exclude: {e}")),
    }
    let mut line = Vec::new();
    if !existing.is_empty() && !existing.ends_with(b"\n") {
        line.push(b'\n');
    }
    line.extend_from_slice(PLACE_EXCLUDE_LINE.as_bytes());
    line.push(b'\n');
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options
        .open(&exclude)
        .map_err(|e| format!("local exclude file not written: open: {e}"))?;
    use std::io::Write;
    file.write_all(&line)
        .and_then(|()| file.sync_data())
        .map_err(|e| format!("local exclude file not written: write: {e}"))
}

/// Where a worktree path sits (D3, D8): `home` (`<HOME>/.moai/worktrees/<name>`), `go`
/// (`<HOME>/.moai/worktrees/projects/<project>/<name>`), `project` (`<primary>/.moai-cli/
/// worktrees/<name>`), `claude` (`<primary>/.claude/worktrees/<name>`) or `other`. Compares
/// path components as given; the caller passes canonical paths when links may be involved.
pub fn location_of(path: &Path, home: &Path, primary: &Path) -> &'static str {
    location_in(
        path,
        &[worktrees_root(home)],
        &[go_worktrees_root(home)],
        primary,
    )
}

/// [`location_of`] against given spellings of the work folders: each root may be listed both
/// as written and resolved (`fs::canonicalize`), so a `~/.moai` or `worktrees/projects` that
/// is a symbolic link still names its worktrees `home` or `go` (#2557 lesson).
pub fn location_in(
    path: &Path,
    worktrees_roots: &[PathBuf],
    go_roots: &[PathBuf],
    primary: &Path,
) -> &'static str {
    let under = |base: &Path, depth: usize| {
        path.strip_prefix(base)
            .is_ok_and(|rest| rest.components().count() == depth)
    };
    if go_roots.iter().any(|r| under(r, 2)) {
        "go"
    } else if worktrees_roots.iter().any(|r| under(r, 1))
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| !reserved(n))
    {
        "home"
    } else if under(&crate::state_root::path(primary, WORKTREES), 1) {
        // The project place is the worktrees folder of the primary checkout's state folder
        // (SPEC-20261205-plain-state-dir): the gc derives its scan root from the same
        // resolver, so the classifier and the scan name the same place whatever the state
        // folder is called.
        "project"
    } else if under(&primary.join(".claude").join("worktrees"), 1) {
        "claude"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(s: &str) -> Option<OsString> {
        Some(OsString::from(s))
    }

    #[test]
    fn home_is_home_on_unix_and_userprofile_on_windows() {
        // Linux and macOS read HOME and ignore USERPROFILE.
        assert_eq!(
            home_from(os("/home/u"), os("C:\\Users\\u"), false).unwrap(),
            PathBuf::from("/home/u")
        );
        assert_eq!(
            home_from(os("/Users/u"), None, false).unwrap(),
            PathBuf::from("/Users/u")
        );
        // Windows reads USERPROFILE and ignores HOME (D1).
        assert_eq!(
            home_from(os("/c/msys/home/u"), os("C:\\Users\\u"), true).unwrap(),
            PathBuf::from("C:\\Users\\u")
        );
        // Missing or empty is refused, naming the variable.
        assert_eq!(
            home_from(None, os("C:\\Users\\u"), false).unwrap_err(),
            "home directory missing: HOME is not set"
        );
        assert_eq!(
            home_from(os("/home/u"), os(""), true).unwrap_err(),
            "home directory missing: USERPROFILE is not set"
        );
        assert!(home_from(os(""), None, false).is_err());
    }

    #[test]
    fn work_folders_sit_under_the_home_state_folder_on_every_os() {
        for home in ["/home/u", "/Users/u", "C:\\Users\\u"] {
            let h = PathBuf::from(home);
            assert_eq!(root(&h), h.join(".moai"));
            assert_eq!(worktrees_root(&h), h.join(".moai").join("worktrees"));
            assert_eq!(projects_root(&h), h.join(".moai").join("projects"));
            assert_eq!(
                go_worktrees_root(&h),
                h.join(".moai").join("worktrees").join("projects")
            );
            assert_eq!(
                service_dir(&h, "moai-stock").unwrap(),
                h.join(".moai").join("moai-stock")
            );
        }
    }

    #[test]
    fn worktree_dir_is_in_the_project_place_with_the_kept_name() {
        assert_eq!(
            worktree_dir(Path::new("/src/moai-adk"), "2811-home-workdir").unwrap(),
            PathBuf::from("/src/moai-adk/.claude/worktrees/moai-adk-2811-home-workdir")
        );
        assert_eq!(
            worktree_dir(Path::new("/src/My Repo (copy)"), "12-a b").unwrap(),
            PathBuf::from("/src/My Repo (copy)/.claude/worktrees/My-Repo-copy-12-a-b")
        );
    }

    #[test]
    fn worktree_names_are_project_dash_id_and_safe() {
        assert_eq!(
            worktree_dir(Path::new("/src/moai-adk"), "2811-home-workdir").unwrap(),
            PathBuf::from("/src/moai-adk/.claude/worktrees/moai-adk-2811-home-workdir")
        );
        assert_eq!(
            worktree_name(Path::new("/src/My Repo (copy)"), "12-a b").unwrap(),
            "My-Repo-copy-12-a-b"
        );
        assert_eq!(
            worktree_name(Path::new("/src/한글repo"), "1-k").unwrap(),
            "repo-1-k"
        );
        assert!(worktree_name(Path::new("/src/한글"), "1-k").is_err());
        assert!(worktree_name(Path::new("/src/repo"), "..").is_err());
        assert!(worktree_name(Path::new("/"), "1-k").is_err());
        // A repository called `projects` still yields `projects-<id>`, never `projects`.
        assert_eq!(
            worktree_name(Path::new("/src/projects"), "1-k").unwrap(),
            "projects-1-k"
        );
    }

    #[test]
    fn reports_dir_is_home_reports_project_and_safe() {
        let h = Path::new("/home/u");
        assert_eq!(reports_root(h), PathBuf::from("/home/u/.moai/reports"));
        assert_eq!(
            reports_dir(h, Path::new("/src/moai-adk")).unwrap(),
            PathBuf::from("/home/u/.moai/reports/moai-adk")
        );
        assert_eq!(
            reports_dir(h, Path::new("/src/My Repo (copy)")).unwrap(),
            PathBuf::from("/home/u/.moai/reports/My-Repo-copy")
        );
        // The project part is the one `worktree_name` uses, so a project has one name.
        for root in ["/src/moai-adk", "/src/My Repo (copy)", "/src/한글repo"] {
            let root = Path::new(root);
            let project = project_name(root).unwrap();
            assert!(worktree_name(root, "1-k")
                .unwrap()
                .starts_with(&format!("{project}-")));
            assert_eq!(
                reports_dir(h, root).unwrap(),
                reports_root(h).join(&project)
            );
        }
        // No usable character in the folder name is refused with `worktree_name`'s message.
        assert_eq!(
            reports_dir(h, Path::new("/src/한글")).unwrap_err(),
            worktree_name(Path::new("/src/한글"), "1-k").unwrap_err()
        );
        assert!(reports_dir(h, Path::new("/")).is_err());
    }

    #[test]
    fn reports_dir_creates_nothing_and_a_service_cannot_take_the_name() {
        let tmp = tempfile::TempDir::new().unwrap();
        let before = std::fs::read_dir(tmp.path()).unwrap().count();
        assert!(reports_dir(tmp.path(), Path::new("/src/한글")).is_err());
        assert!(reports_dir(tmp.path(), Path::new("/src/repo")).is_ok());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), before);
        // The reports folder is a work folder name now: no service may be called `reports`.
        assert!(service_dir(tmp.path(), "reports").is_err());
        assert!(service_dir(tmp.path(), "Reports").is_err());
        assert!(service_dir(tmp.path(), "moai-stock").is_ok());
    }

    #[test]
    fn safe_name_edges() {
        assert_eq!(safe_name("a//b"), Some("a-b".into()));
        assert_eq!(safe_name("-.a.-"), Some("a".into()));
        assert_eq!(safe_name("a_b.c-d"), Some("a_b.c-d".into()));
        assert_eq!(safe_name("..."), None);
        assert_eq!(safe_name(""), None);
    }

    #[test]
    fn reserved_and_unsafe_service_names_are_refused() {
        let h = Path::new("/home/u");
        for bad in [
            "projects",
            "Projects",
            "worktrees",
            "",
            "a/b",
            "..",
            "-x",
            "a b",
        ] {
            assert!(service_dir(h, bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn locations_tell_new_old_go_and_claude_worktrees_apart() {
        let h = Path::new("/home/u");
        let p = Path::new("/src/repo");
        let loc = |s: &str| location_of(Path::new(s), h, p);
        assert_eq!(loc("/home/u/.moai/worktrees/repo-1-k"), "home");
        assert_eq!(loc("/home/u/.moai/worktrees/projects/repo/feat"), "go");
        // The reserved Go folder itself, and anything deeper or shallower, is not a worktree.
        assert_eq!(loc("/home/u/.moai/worktrees/projects"), "other");
        assert_eq!(loc("/home/u/.moai/worktrees/projects/repo"), "other");
        assert_eq!(loc("/home/u/.moai/worktrees/projects/repo/feat/x"), "other");
        assert_eq!(loc("/home/u/.moai/worktrees/repo-1-k/sub"), "other");
        assert_eq!(loc("/home/u/.moai/worktrees"), "other");
        assert_eq!(
            // The primary's state folder does not exist under /src/repo, so the resolver
            // answers the fresh `.moai` name (SPEC-20261205-plain-state-dir).
            loc(&format!(
                "{}/2811-x",
                crate::state_root::path(Path::new("/src/repo"), WORKTREES).display()
            )),
            "project"
        );
        assert_eq!(loc("/src/repo/.claude/worktrees/agent-1"), "claude");
        assert_eq!(loc("/elsewhere/wt"), "other");
        assert_eq!(loc("/home/u/moai/worktrees/repo-1-k"), "other");
    }
}
