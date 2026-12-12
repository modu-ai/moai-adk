//! First-launch project initialization for `cc|glm` (Issue #2481; user decisions
//! 6810797000 and 6810818827, 2026-11-12).
//!
//! A launch in a folder that is not a git repository runs `git init` there without asking,
//! then creates the MoAI project settings and `CLAUDE.md` through the existing code paths —
//! `profile::plan`/`apply` (`project-plan`/`project-apply`) and
//! `generation::generation_plan`/`generation_apply` (`generation-plan`/`generation-apply`,
//! the ordinary-project order of #2274). Nothing new is generated here: this module only
//! decides whether to run them and reports what it did on one line. Files that already exist
//! are never touched, user-level settings and keys are not read or written, and host programs
//! are not installed. HOME itself and the file-system root are never initialized. Without git
//! on PATH the launcher stops with the install guidance for this OS.
use crate::generation::{generation_apply, generation_plan, GenerationRequest};
use crate::{identity::identity_in_from, profile};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Prefix of the one stderr line a launch prints after it initialized something.
pub const INIT_LINE: &str = "moai: initialized";
/// Recorded in the apply receipts as the reason for the writes: the user chose that a first
/// launch sets the project up itself.
const PERMISSION: &str = "launcher-auto-init: the user chose first-launch setup";
/// The workflow id a first launch records in the generation manifest (`workflow_id`); no
/// workflow directory is generated (C-709, 2026-12-03).
const WORKFLOW_ID: &str = "moai";
/// Test-only: milliseconds a first launch holds `.init-lock` between writing the settings and
/// generating `CLAUDE.md` (at most 3000), so a test can show a concurrent launch waits.
pub const INIT_TEST_HOLD_VAR: &str = "MOAI_TEST_INIT_HOLD_MS";
/// Test-only: when set, a first launch stops with an error right after writing the settings,
/// the interrupted state that the next launch must finish (Issue #2504).
pub const INIT_TEST_FAIL_VAR: &str = "MOAI_TEST_INIT_FAIL_AFTER_PROFILE";
/// Marker of a first-launch initialization that has started and not finished, in the clone's
/// common dir beside `.init-lock` (never listed by git). Written before the settings, removed
/// after the CLAUDE.md step (Issue #2504).
const PENDING: &str = ".init-pending";

/// What [`prepare`] did or, under `--dry-run`, would do.
#[derive(Debug, Default)]
pub struct Prepared {
    /// One human line for stderr and the session notes; `None` when nothing applies.
    pub note: Option<String>,
    /// `--dry-run` in a folder that is not a repository yet: `git init` is still pending, so
    /// the agent-number store does not exist and the next number is 1.
    pub git_pending: bool,
}

/// Start of the one line [`state_write_stop`] answers.
pub const STATE_STOP: &str = "moai: no MoAI state is created here";

/// SPEC-20261126-no-state-folder-writes D-1: the one line a state writer answers for a project
/// it must not write into: no earlier state folder in any form, and the resolver does not answer
/// `.moai` (a `go`, `mixed`, `interrupted` or `refuse` verdict). Writing there would create the
/// earlier folder anew. `None` when writing is as before. Reads only.
pub fn state_write_stop(root: &Path) -> Option<String> {
    let earlier = crate::state_root::EARLIER_PROJECT_DIR;
    if fs::symlink_metadata(root.join(earlier)).is_ok()
        || crate::state_root::dir(root) == crate::state_root::MOAI_DIR
    {
        return None;
    }
    let state = crate::state_root::classify(root);
    let shown = root.display();
    let next = match state.generation {
        "go" => format!(
            "run the read-only preview `moai go-state-plan {shown}` and decide from what it \
             shows; with markers but no usable manifest, the preview offers the whole-folder \
             recovery route"
        ),
        "interrupted" => format!(
            "run the read-only preview `moai go-state-revert-plan {shown} --backup <UTC>` \
             (a folder name under .moai/backups/); with no such folder, you decide what happens \
             to {}",
            state.interrupted.join(", ")
        ),
        _ => "you decide what happens to .moai; MoAI moves nothing here".to_string(),
    };
    Some(format!(
        "{STATE_STOP}: this project has no {earlier} and its .moai state is `{}` ({}). Next: {next}",
        state.generation, state.reason
    ))
}

/// Initializes `cwd` for a launch on `host` (`claude` or `glm`). Refuses — before any
/// write — when git is missing from PATH, or when `cwd` is not a repository and is HOME itself
/// or the file-system root. Under `dry_run` it writes nothing and reports the plan. A project
/// [`state_write_stop`] names is not initialized at all; its line is the note. A missing skill
/// copy for the host ([`missing_skill`]) adds its warning as a second line of the note.
pub fn prepare(cwd: &Path, host: &str, dry_run: bool) -> Result<Prepared, String> {
    let mut prepared = prepare_project(cwd, host, dry_run)?;
    if let Some(warning) = missing_skill(host) {
        prepared.note = Some(match prepared.note.take() {
            Some(note) => format!("{note}\n{warning}"),
            None => warning,
        });
    }
    Ok(prepared)
}

/// SPEC-20261117-installer-skill-agents REQ-10: the warning for a launch whose host has no
/// `SKILL.md` in its copy of the MoAI skill — the folder is the update code's own projection root
/// (`crate::update::projection_root`), and the offer is the `moai update` preview that installs
/// it. Reads only; `None` when the copy is there or HOME is unknown.
pub fn missing_skill(host: &str) -> Option<String> {
    let (skill_host, name) = match host {
        "claude" | "glm" => ("claude", "Claude Code"),
        _ => return None,
    };
    let home = crate::key_vault::home().ok()?;
    skill_warning(name, crate::update::projection_root(&home, skill_host))
}

/// The warning for the skill folder `root` of host `name`. C-79: the host folder can be
/// relocated; a folder that cannot be named is said with its reason.
fn skill_warning(name: &str, root: Result<PathBuf, String>) -> Option<String> {
    let root = match root {
        Ok(root) => root,
        Err(why) => {
            return Some(format!(
                "moai: the MoAI skill folder for {name} cannot be found: {why}"
            ))
        }
    };
    if root.join("SKILL.md").is_file() {
        return None;
    }
    Some(format!(
        "moai: the MoAI skill is not installed for {name} ({} has no SKILL.md); preview what it installs (nothing is written until you confirm): moai update",
        root.display()
    ))
}

/// The answer for a project that gets nothing written: `line` as the note.
fn stopped(line: String) -> Prepared {
    Prepared {
        note: Some(line),
        git_pending: false,
    }
}

fn prepare_project(cwd: &Path, host: &str, dry_run: bool) -> Result<Prepared, String> {
    // An identity error (a git failure, a refused path) initializes nothing and leaves the
    // launch as it was before #2481: numbering reports its own error, other launches go on.
    // The HOME the vault uses, as it is returned (not canonicalized): `identity_in_from` compares
    // it with the process HOME, the environment HOME read here once and as written, not the
    // `USERPROFILE` fallback the vault may use (SPEC-20261124-identity-home-arg D-11, D-17, D-19).
    let raw_home = crate::key_vault::home().ok();
    let process_home = crate::layout::environment_home();
    let Ok(id) = identity_in_from(cwd, raw_home.as_deref(), process_home.as_deref()) else {
        return Ok(Prepared::default());
    };
    let home = raw_home.as_deref().and_then(|h| h.canonicalize().ok());
    let guard = |dir: &Path| home_or_root(dir, home.as_deref());
    match id["identity_status"].as_str() {
        Some("git_unavailable") => Err(install_guidance()),
        Some("no_git") => {
            let dir = cwd
                .canonicalize()
                .map_err(|_| "project check: the current directory is unreadable".to_string())?;
            if let Some(what) = guard(&dir) {
                return Err(format!(
                    "moai: {} is {what}; it is not turned into a git repository. Run the launcher in a project folder, or run `git init` here yourself first.",
                    dir.display()
                ));
            }
            // Before `git init`: such a project gets nothing at all (REQ-2).
            if let Some(line) = state_write_stop(&dir) {
                return Ok(stopped(line));
            }
            if dry_run {
                return Ok(Prepared {
                    note: Some(format!(
                        "would initialize {}: git init, {}/project.yaml, CLAUDE.md (--dry-run writes nothing)",
                        dir.display(),
                        // The path a first launch creates (#2696 C2b), not the one read now.
                        crate::state_root::create_dir(&dir)
                    )),
                    git_pending: true,
                });
            }
            // Settings already there get no new profile and so no receipt; without `.git` there is
            // no `.init-pending` marker either, so nothing goes under HOME.
            if !exists(&crate::state_root::path(&dir, "project.yaml")) {
                check_first_receipts(&dir.join(".git"), host)?;
            }
            git_init(&dir, raw_home.as_deref(), process_home.as_deref())?;
            let mut done = vec!["git init".to_string()];
            done.extend(settings(&dir, &dir.join(".git"), host)?);
            Ok(Prepared {
                note: Some(format!(
                    "{INIT_LINE} {}: {}",
                    dir.display(),
                    done.join(", ")
                )),
                git_pending: false,
            })
        }
        Some("ok") => {
            let Some(top) = id["work_tree"].as_str().map(PathBuf::from) else {
                return Ok(Prepared::default()); // bare repository or inside `.git`
            };
            if exists(&crate::state_root::path(&top, "project.yaml")) {
                let Some(common) = id["clone_anchor"].as_str().map(PathBuf::from) else {
                    return Ok(Prepared::default());
                };
                // A first launch that stopped between the settings and CLAUDE.md left its
                // `.init-pending` marker (Issue #2504): finish it. Settings without the marker
                // are the user's own (or a finished launch's) and stay exactly as they are.
                if exists(&init_lock_dir(&common).join(PENDING)) {
                    if dry_run {
                        return Ok(Prepared {
                            note: Some(format!(
                                "would finish the interrupted initialization of {}: CLAUDE.md (--dry-run writes nothing)",
                                top.display()
                            )),
                            git_pending: false,
                        });
                    }
                    let done = settings(&top, &common, host)?;
                    return Ok(Prepared {
                        note: (!done.is_empty())
                            .then(|| format!("{INIT_LINE} {}: {}", top.display(), done.join(", "))),
                        git_pending: false,
                    });
                }
                // A first launch that is still generating CLAUDE.md holds `.init-lock` (created
                // before the settings file): wait for it, so this host does not start before the
                // initialization it found has finished. No lock file, no wait and no write.
                wait_for_initializer(&init_lock_dir(&common).join(".init-lock"));
                return Ok(Prepared::default());
            }
            if let Some(what) = guard(&top) {
                return Ok(Prepared {
                    note: Some(format!(
                        "moai: {} is {what}; MoAI project settings are not created there",
                        top.display()
                    )),
                    git_pending: false,
                });
            }
            // Before `settings()`: no `.init-pending` marker, profile or CLAUDE.md (REQ-2).
            if let Some(line) = state_write_stop(&top) {
                return Ok(stopped(line));
            }
            if dry_run {
                let agents = if instruction_file(&top).is_some() {
                    ""
                } else {
                    ", CLAUDE.md"
                };
                return Ok(Prepared {
                    note: Some(format!(
                        "would initialize {}: {}/project.yaml{agents} (--dry-run writes nothing)",
                        top.display(),
                        // The path a first launch creates (#2696 C2b), not the one read now.
                        crate::state_root::create_dir(&top)
                    )),
                    git_pending: false,
                });
            }
            let anchor = id["clone_anchor"]
                .as_str()
                .map_or_else(|| top.join(".git"), PathBuf::from);
            check_first_receipts(&anchor, host)?;
            let done = settings(&top, &anchor, host)?;
            Ok(Prepared {
                note: (!done.is_empty())
                    .then(|| format!("{INIT_LINE} {}: {}", top.display(), done.join(", "))),
                git_pending: false,
            })
        }
        _ => Ok(Prepared::default()),
    }
}

/// SPEC-20261127-home-write-check REQ-32, REQ-33: the receipt of a first launch goes to the store
/// of the id its new profile takes. Where that store is switched into a refused HOME, nothing is
/// initialized: `profile::apply` would only refuse after `git init` and the markers of
/// [`settings`].
fn check_first_receipts(anchor: &Path, host: &str) -> Result<(), String> {
    let id = default_profile(&primary_name(anchor), host)?.project_id;
    crate::apply::check_switched_receipts_of_id(&id)
}

/// `Some(description)` when `dir` (canonical) is a file-system root or `home` (HOME, already
/// resolved, so a HOME given through a symlink is recognized).
pub fn home_or_root(dir: &Path, home: Option<&Path>) -> Option<&'static str> {
    if dir.parent().is_none() {
        return Some("the file-system root");
    }
    (home == Some(dir)).then_some("your HOME folder")
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// `<clone common dir>/.moai-cli/sessions`, the folder of the agent-number store
/// (`session::agent_seq_dir`), read from an identity already resolved.
fn init_lock_dir(common: &Path) -> PathBuf {
    crate::clone_root::path(common).join("sessions")
}

/// Waits until no first launch holds `lock` (a regular file only; never created here).
fn wait_for_initializer(lock: &Path) {
    if !fs::symlink_metadata(lock).is_ok_and(|m| m.file_type().is_file()) {
        return;
    }
    if let Ok(f) = OpenOptions::new().read(true).open(lock) {
        let _ = f.lock_shared();
    }
}

/// `git init -q` in `dir` with the same variable scrub as every other git subprocess. A
/// concurrent launch may have initialized the folder meanwhile: a failed `init` that leaves a
/// repository behind is accepted.
fn git_init(dir: &Path, home: Option<&Path>, process_home: Option<&Path>) -> Result<(), String> {
    // Concurrent first launches in one folder (Issue #2489): two `git init` runs race on
    // `.git/config`; the loser fails while the winner is still writing, so a re-check right
    // after the failure can still see "not a repository". Serialize the init on a lock that
    // exists before `.git` does — in the OS temporary directory, named after the folder, so
    // neither the folder nor HOME gets an extra file — and re-check under the lock: a launch
    // that waited finds the repository the first one made and runs no `git init` itself.
    let lock = init_lock(dir);
    if identity_in_from(dir, home, process_home).is_ok_and(|id| id["identity_status"] == "ok") {
        drop(lock);
        return Ok(());
    }
    let mut cmd = Command::new(crate::program::resolve("git"));
    cmd.arg("init").arg("-q").arg(dir);
    crate::identity::scrub_git_env(&mut cmd);
    let ok = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let ready = ok
        || identity_in_from(dir, home, process_home).is_ok_and(|id| id["identity_status"] == "ok");
    drop(lock);
    if ready {
        Ok(())
    } else {
        Err(format!(
            "moai: git init failed in {}; run `git init` there yourself or pass --name",
            dir.display()
        ))
    }
}

/// The `git init` lock of `dir` (canonical): `moai-git-init-<16 hex of sha256(path)>.lock`
/// in the OS temporary directory, held exclusively while the guard lives. On Linux that folder
/// can be the shared `/tmp`, where any account can predict the name (PR #2494 audit B1), so the
/// file is opened without following a symlink (`O_NOFOLLOW`, mode 0600) and locked only when
/// the opened handle is a regular file owned by the owner of HOME — the key vault's owner rule,
/// which needs no `unsafe` uid call. Anything else (a symlink, a file of another account, an
/// unopenable path) gives no lock: the init then runs as it did before #2489 rather than
/// failing the launch or waiting on a lock another account holds.
fn init_lock(dir: &Path) -> Option<fs::File> {
    let id = crate::digest(dir.as_os_str().as_encoded_bytes());
    let hex = id.strip_prefix("sha256:").unwrap_or(&id);
    let path = std::env::temp_dir().join(format!("moai-git-init-{}.lock", &hex[..16]));
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.file_type().is_file()) {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(&path).ok()?;
    if !lock_file_is_ours(&file.metadata().ok()?) {
        return None;
    }
    file.lock().ok()?;
    Some(file)
}

/// Whether an opened lock file may be waited on: a regular file whose owner is HOME's owner.
#[cfg(unix)]
fn lock_file_is_ours(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    let home_owner = crate::key_vault::home()
        .ok()
        .and_then(|h| fs::metadata(h).ok())
        .map(|m| m.uid());
    owned_regular_file(meta.file_type().is_file(), meta.uid(), home_owner)
}

#[cfg(not(unix))]
fn lock_file_is_ours(meta: &fs::Metadata) -> bool {
    meta.file_type().is_file()
}

/// The owner rule of [`lock_file_is_ours`] (pure, so it is tested without a second account).
#[cfg_attr(not(unix), allow(dead_code))]
fn owned_regular_file(is_file: bool, owner: u32, home_owner: Option<u32>) -> bool {
    is_file && home_owner == Some(owner)
}

/// Creates the project settings and, when no instruction file exists, the generated workflow and
/// `CLAUDE.md` in work tree `top`, under a lock in the clone's common dir so concurrent first
/// launches initialize once. Returns what it created.
fn settings(top: &Path, anchor: &Path, host: &str) -> Result<Vec<String>, String> {
    let lock_dir = crate::session::agent_seq_dir(top)?;
    for p in [&lock_dir, &lock_dir.join(".init-lock")] {
        if fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{} is a symlink; refused", p.display()));
        }
    }
    fs::create_dir_all(&lock_dir)
        .map_err(|_| format!("{} cannot be created", lock_dir.display()))?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_dir.join(".init-lock"))
        .and_then(|f| f.lock().map(|()| f))
        .map_err(|_| "the project initialization lock is unavailable".to_string())?;
    let mut done = Vec::new();
    let pending = lock_dir.join(PENDING);
    if fs::symlink_metadata(&pending).is_ok_and(|m| !m.file_type().is_file()) {
        return Err(format!(
            "{} is not a regular file; refused",
            pending.display()
        ));
    }
    if !exists(&crate::state_root::path(top, "project.yaml")) {
        fs::write(&pending, b"").map_err(|_| format!("{} cannot be written", pending.display()))?;
        let plan = profile::plan(top, default_profile(&primary_name(anchor), host)?)?;
        if plan.action != "create" {
            return Err(format!(
                "project settings plan is {}, not create; nothing written",
                plan.action
            ));
        }
        let digest = plan.plan_digest.clone();
        profile::apply(top, plan, &digest, PERMISSION)?;
        done.push(crate::state_root::rel(top, "project.yaml"));
        // The two test seams are read in debug builds only (SPEC-20261124-test-seams-release).
        #[cfg(debug_assertions)]
        if let Some(ms) = std::env::var(INIT_TEST_HOLD_VAR)
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            std::thread::sleep(std::time::Duration::from_millis(ms.min(3000)));
        }
        #[cfg(debug_assertions)]
        if std::env::var_os(INIT_TEST_FAIL_VAR).is_some() {
            return Err("moai: initialization stopped after the settings (test)".into());
        }
        if let Some(name) = instruction_file(top) {
            done.push(format!("{name} present, unchanged"));
        } else {
            done.extend(agents(top)?);
        }
        let _ = fs::remove_file(&pending);
        // SPEC-20261203-project-hooks-default: the MoAI hook set and the status line go into the
        // project settings with the rest of the initialization, without asking, each key on its
        // own; the .gitignore keeps the settings file tracked and the local one ignored.
        done.extend(install_keys(top)?);
        write_gitignore_rules(top)?;
    } else if exists(&pending) {
        // Resume an interrupted first launch (Issue #2504): only the CLAUDE.md step is left.
        if let Some(name) = instruction_file(top) {
            done.push(format!(
                "{name} present, unchanged (interrupted initialization finished)"
            ));
        } else {
            done.extend(
                agents(top)?
                    .into_iter()
                    .map(|d| format!("{d} (interrupted initialization finished)")),
            );
        }
        let _ = fs::remove_file(&pending);
    }
    drop(lock);
    Ok(done)
}

/// The instruction file a project already holds: a first launch leaves it as it is (the user's
/// `CLAUDE.md` gets no managed block, and an `AGENTS.md` needs the pick of `moai update`).
fn instruction_file(top: &Path) -> Option<&'static str> {
    ["CLAUDE.md", "AGENTS.md"]
        .into_iter()
        .find(|name| exists(&top.join(name)))
}

/// SPEC-20261203-project-hooks-default (REQ-1 to REQ-5): the MoAI hook set and the status line
/// go into the project's `.claude/settings.json` without asking, each key on its own — a key the
/// user already set stays exactly as it is (the ownership plan answers conflict) and the notice
/// names what was written and what was left. Returns the notice fragments of the one init line.
fn install_keys(top: &Path) -> Result<Vec<String>, String> {
    let mut done = Vec::new();
    // The status line: only when the project has none of its own (#2936 R8's rule, at first
    // launch too). The gate reads the running binary first on the path, so the command the
    // entry names resolves. The status line goes FIRST: the ownership plan removes a baseline
    // key the desired map lacks, so a hooks-first apply would see this plan drop the hooks it
    // had just written; the hooks apply below names only its own key and leaves the written
    // status line in place.
    let (_, current) = crate::claude::scope_view(top, crate::claude::SettingsScope::Project)
        .map_err(|e| e.to_string())?;
    if current.get("statusLine").is_none() {
        let mut desired = serde_json::Map::new();
        desired.insert("statusLine".into(), crate::status_line::current());
        let path_env = exe_path_env();
        let plan = crate::status_line::plan_in(
            top,
            &desired,
            crate::claude::SettingsScope::Project,
            None,
            &path_env,
        )?;
        match plan["action"].as_str() {
            Some("create" | "update") => {
                let digest = plan["plan_digest"]
                    .as_str()
                    .ok_or_else(|| "the status line plan carries no plan_digest".to_string())?;
                crate::status_line::apply_in(
                    top,
                    &desired,
                    digest,
                    PERMISSION,
                    crate::claude::SettingsScope::Project,
                    None,
                    None,
                    &path_env,
                )?;
                done.push(".claude/settings.json written (statusLine)".to_string());
            }
            _ => done.push(".claude/settings.json: statusLine left as the user set it".to_string()),
        }
    } else {
        done.push(".claude/settings.json: statusLine left as the user set it".to_string());
    }
    // The hook set: the ownership plan decides, and the apply needs the digest it binds.
    let plan = crate::hooks::plan(top, "claude", None)?;
    match plan["action"].as_str() {
        Some("create" | "update") => {
            let digest = plan["plan_digest"]
                .as_str()
                .ok_or_else(|| "the hooks plan carries no plan_digest".to_string())?;
            crate::hooks::apply(top, "claude", None, digest, PERMISSION)?;
            done.push(".claude/settings.json written (hooks)".to_string());
        }
        _ => done.push(".claude/settings.json: hooks left as the user set them".to_string()),
    }
    Ok(done)
}

/// The search path the status line gate reads: the folder of the running binary first, so the
/// `moai` the entry names is the one that wrote it.
fn exe_path_env() -> String {
    let own = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.display().to_string()));
    match (own, std::env::var("PATH")) {
        (Some(dir), Ok(rest)) => format!("{dir}:{rest}"),
        (Some(dir), Err(_)) => dir,
        (None, Ok(rest)) => rest,
        (None, Err(_)) => String::new(),
    }
}

/// REQ-8 and REQ-9: the initialization's `.gitignore` keeps `.claude/settings.json` tracked and
/// `.claude/settings.local.json` ignored. The folder form `.claude/` would make git skip the
/// directory and a negation inside it would never count, so the file-level `.claude/*` is what
/// these rules use; an existing rule is never written twice.
fn write_gitignore_rules(top: &Path) -> Result<(), String> {
    let path = top.join(".gitignore");
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    let mut changed = false;
    for rule in [
        ".claude/settings.local.json",
        ".claude/*",
        "!.claude/settings.json",
    ] {
        if !text.lines().any(|l| l.trim() == rule) {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(rule);
            text.push('\n');
            changed = true;
        }
    }
    if changed {
        fs::write(&path, text).map_err(|_| format!("{} cannot be written", path.display()))?;
    }
    Ok(())
}

/// `generation-plan`/`generation-apply` that writes the managed instruction file; the workflow
/// id and reference are recorded in the manifest and no workflow directory is generated
/// (C-709, 2026-12-03). A plan with any conflict (a user file already on a generated path) is
/// not applied.
fn agents(top: &Path) -> Result<Vec<String>, String> {
    // The first `CLAUDE.md` is written in the conversation language the install recorded when it
    // is a supported one, else in English (SPEC-20261128-instruction-file-languages REQ-5).
    let language = crate::key_vault::home()
        .ok()
        .and_then(|home| crate::language::home_conversation_supported(&home))
        .unwrap_or_else(|| "en".into());
    let request = GenerationRequest {
        protocol_version: 1,
        language,
        workflow_reference: format!("{}/workflows/{WORKFLOW_ID}/", crate::state_root::dir(top)),
        local_file: "none".into(),
        workflow_id: WORKFLOW_ID.into(),
        native_roles: Vec::new(),
        skill_projections: Vec::new(),
        project_skills: Vec::new(),
        // No pick on a first launch: a conflict still stops it (SPEC-20261119-agents-choices-step).
        picks: Vec::new(),
    };
    let plan = generation_plan(top, request)?;
    if plan.files.iter().any(|f| f.action == "conflict") {
        return Ok(vec![
            "CLAUDE.md not generated (a generated path is already in use)".into(),
        ]);
    }
    // This empty request is applied without a preview, so it never applies the removal of a file
    // the manifest owns (SPEC-20261125-generation-empty-request REQ-10): the next `moai update`
    // shows those removals as `remove` lines and applies them only on the user's word.
    if plan.files.iter().any(|f| f.action == "remove") {
        return Ok(vec![
            "CLAUDE.md not generated (generated files this launch would remove are left for the next moai update)".into(),
        ]);
    }
    let digest = plan.plan_digest.clone();
    generation_apply(top, plan, &digest, PERMISSION)?;
    Ok(vec!["CLAUDE.md".into()])
}

/// The primary folder name exactly as `key_vault::project_scope` derives it from the clone
/// common dir `anchor`: the folder holding `.git` (else `anchor` itself), with trailing `.git`
/// removed. Keeping both the same means writing the profile does not move the vault folder.
fn primary_name(anchor: &Path) -> String {
    let primary = if anchor.file_name().is_some_and(|n| n == ".git") {
        anchor.parent().unwrap_or(anchor)
    } else {
        anchor
    };
    primary
        .file_name()
        .map(|n| n.to_string_lossy().trim_end_matches(".git").to_string())
        .unwrap_or_default()
}

/// The profile a first launch writes: `project_id` from the primary folder name with the key
/// vault's folder-name mapping (so the vault folder name does not change), `hosts` of
/// `claude` (both launchers start Claude Code, and a host word this version does not know falls
/// back to it), and placeholder values marked `source: default` that the project interview
/// replaces.
fn default_profile(folder: &str, _host: &str) -> Result<profile::Profile, String> {
    let named = crate::key_vault::folder_name(None, folder, "");
    let project_id = named.strip_suffix('-').unwrap_or(&named).to_string();
    let host = "claude";
    let value: Value = json!({
        "schema_version": 2,
        "project_id": project_id,
        "purpose": "Created by moai on first launch; refine it in the project interview",
        "tools": ["unspecified"],
        "development_methods": ["unspecified"],
        "hosts": [host],
        "decisions": [
            {"id": "auto-init-tools", "topic": "tools", "value": "unspecified", "source": "default", "scope": "project"},
            {"id": "auto-init-methods", "topic": "development_methods", "value": "unspecified", "source": "default", "scope": "project"},
            {"id": "auto-init-hosts", "topic": "hosts", "value": host, "source": "default", "scope": "project"},
            {"id": "auto-init-purpose", "topic": "purpose", "value": "Created by moai on first launch; refine it in the project interview", "source": "default", "scope": "project"}
        ]
    });
    serde_json::from_value(value).map_err(|_| "default project profile is invalid".into())
}

/// The git install guidance for this OS, from git-scm.com (read 2026-11-12, Issue #2481).
pub fn install_guidance() -> String {
    let body = if cfg!(target_os = "macos") {
        "  xcode-select --install     (Apple Command Line Tools)\n  brew install git           (Homebrew)\n  sudo port install git      (MacPorts)\nSource: https://git-scm.com/install/mac"
    } else if cfg!(windows) {
        "  winget install --id Git.Git -e --source winget\n  or the Git for Windows installer\nSource: https://git-scm.com/install/windows"
    } else if cfg!(target_os = "linux") {
        "  Debian/Ubuntu: sudo apt-get install git\n  Fedora:        sudo dnf install git\n  Arch Linux:    sudo pacman -S git\n  openSUSE:      sudo zypper install git\n  Alpine:        sudo apk add git\n  other distributions: see the source page\nSource: https://git-scm.com/install/linux"
    } else {
        "Source: https://git-scm.com/install"
    };
    format!("moai: git is not installed (not found on PATH). Install it, then run the launcher again:\n{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C-79 audit N1 (M8): a skill folder that cannot be named is warned about with the reason;
    /// a folder without `SKILL.md` gets the install offer, and one with it gets no warning.
    #[test]
    fn the_skill_warning_names_an_unusable_folder_and_a_missing_copy() {
        let why = "CLAUDE_CONFIG_DIR must be an absolute path".to_string();
        let w = skill_warning("Claude Code", Err(why.clone())).expect("a warning");
        assert!(w.contains("Claude Code") && w.contains(&why), "{w}");
        let dir = tempfile::tempdir().unwrap();
        let w = skill_warning("Claude Code", Ok(dir.path().to_path_buf())).expect("a warning");
        assert!(
            w.contains("has no SKILL.md") && w.contains("moai update"),
            "{w}"
        );
        std::fs::write(dir.path().join("SKILL.md"), "x").unwrap();
        assert_eq!(
            skill_warning("Claude Code", Ok(dir.path().to_path_buf())),
            None
        );
    }

    #[test]
    fn the_file_system_root_is_never_a_project_folder() {
        let root = if cfg!(windows) {
            PathBuf::from(r"C:\")
        } else {
            PathBuf::from("/")
        };
        let home = root.join("home-x");
        assert_eq!(home_or_root(&root, None), Some("the file-system root"));
        assert_eq!(
            home_or_root(&root, Some(&home)),
            Some("the file-system root")
        );
        assert_eq!(home_or_root(&home, Some(&home)), Some("your HOME folder"));
        assert!(home_or_root(&home.join("project"), Some(&home)).is_none());
        assert!(home_or_root(&home, None).is_none());
    }

    #[test]
    fn the_first_launch_profile_passes_the_profile_rules() {
        let p = default_profile("My Project", "glm").unwrap();
        assert_eq!(p.project_id, "my-project");
        assert_eq!(p.hosts, ["claude"]);
        let p = default_profile("___", "omp").unwrap();
        assert_eq!(p.project_id, "project");
        assert_eq!(p.hosts, ["claude"]);
        // A host word this version does not know falls back to Claude Code, never to Codex.
        let p = default_profile("___", "codex").unwrap();
        assert_eq!(p.hosts, ["claude"]);
    }

    #[test]
    fn writing_the_first_launch_profile_keeps_the_key_vault_folder_name() {
        // #2504 AC-2: the key vault names a project folder from the profile's project_id when
        // there is one, else from the primary folder name. The first-launch project_id must make
        // both give the same folder, so writing the profile never moves the vault folder.
        let hex = "0123456789abcdef";
        for folder in [
            "My Project",
            "example.git",
            "a__b",
            "---",
            "Ünïcode Dir",
            "x".repeat(60).as_str(),
            "Mixed.Case-Name_1",
        ] {
            let anchor = PathBuf::from("/x").join(folder).join(".git");
            let name = primary_name(&anchor);
            let p = default_profile(&name, "claude").unwrap();
            assert_eq!(
                crate::key_vault::folder_name(Some(&p.project_id), &name, hex),
                crate::key_vault::folder_name(None, &name, hex),
                "{folder}"
            );
        }
    }

    #[test]
    fn a_git_init_lock_is_waited_on_only_when_it_is_a_file_of_the_home_owner() {
        // PR #2494 audit B1: a lock of another account in a shared /tmp is never waited on.
        assert!(owned_regular_file(true, 501, Some(501)));
        assert!(!owned_regular_file(true, 502, Some(501)));
        assert!(!owned_regular_file(false, 501, Some(501)));
        assert!(!owned_regular_file(true, 501, None));
    }

    #[test]
    fn the_primary_name_matches_the_key_vault_derivation() {
        assert_eq!(primary_name(Path::new("/x/example.git/.git")), "example");
        assert_eq!(primary_name(Path::new("/x/plain/.git")), "plain");
        assert_eq!(primary_name(Path::new("/x/bare.git")), "bare");
    }

    /// SPEC-20261124-identity-home-arg AC-15 (REQ-13, REQ-14): the environment HOME holds a
    /// symlinked home state root, so the identity of a folder that is no repository is refused and
    /// the first launch runs no `git init` and creates no project file.
    #[cfg(unix)]
    #[test]
    fn home_arg_rest_a_linked_home_initializes_nothing() {
        crate::identity::linked_home_test::run(
            module_path!(),
            "home_arg_rest_a_linked_home_initializes_nothing",
            |folders| {
                let prepared = prepare_project(&folders.scratch, "claude", false).unwrap();
                assert_eq!(prepared.note, None);
                assert!(!prepared.git_pending);
                assert_eq!(
                    fs::read_dir(&folders.scratch).unwrap().count(),
                    0,
                    "the folder was initialized"
                );
            },
        );
    }
}
