//! Host projection UPDATE (Issue #1999, 04-B).
//!
//! `update-plan` inventories every host projection (Claude `~/.claude/skills/moai/` — the
//! design-verified path; project-level projections are a P04 HOLD and are not included),
//! compares each file
//! three-way (baseline = the
//! ownership manifest of the latest host receipt, current = bytes on disk, new = the
//! staged package) and writes nothing. `update-apply` recomputes the plan and refuses
//! any other digest, then walks the host transaction (REQ-04B-04): pending receipt
//! (fsynced publish) → per-file unique temp + fsync + rename through the 01-B engine
//! (`apply::publish_replace` / `apply::publish_exclusive`, each re-verifying the target
//! and fsyncing the parent directory) → full re-verification → committed receipt. A
//! failed host keeps its `pending` receipt with the PRE-apply ownership manifest
//! (recovery is 04-C) and never touches a host that already committed. A crashed
//! apply therefore reads back as per-file `conflict` where the stage differs and
//! `unchanged` where the bytes already match — never as a silent overwrite.
//!
//! Host receipts live beside the 04-A install receipt:
//! `~/.moai/installations/<install_id>/hosts/moai/<host>.json`. The `install_id` is the
//! 04-A derivation, obtained through the public `install::plan_receipt` so this module
//! does not modify 04-A. Host config keys (Claude `settings.json`)
//! are out of scope (P04 HOLD — the REQs name projections only). Projections are
//! independent copies; a symlinked projection is `blocked`, never followed (REQ-04B-08),
//! and user files are never deleted or overwritten (REQ-04B-09).

use crate::apply::{decide, publish_exclusive, publish_replace, read_opt, relative_ok, Decision};
use crate::contract::PROTOCOL_VERSION;
use crate::install::{plan_receipt, InstallerOwner};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// The record one confirmed `moai update` leaves, with the written skill files read back (C-513).
pub mod run_receipt;
/// The name-switch script part of `moai update` (card C-33 S3, SPEC-20261119-update-switch-layer).
pub mod switch;

/// The Go `moai` first on PATH, stopped if it runs and moved aside
/// (SPEC-20261207-v3-stop-and-update-aside).
pub mod go_aside;

type Result<T> = std::result::Result<T, String>;

const UPDATE_SCHEMA_VERSION: u32 = 1;
/// Host projection roots under the home, in fixed plan order. 02-B/02-C expose explicit
/// target paths rather than constants, so the design-verified values stand in here
/// (Issue impl plan step 1).
pub(crate) const HOSTS: [&str; 1] = ["claude"];
/// Same bounded-file rule as every other state file.
pub(crate) const FILE_LIMIT: u64 = 262_144;
const WALK_DEPTH: usize = 32;
const WALK_ENTRIES: usize = 8192;
const WALK_FILES: usize = 4096;
const WALK_BYTES: usize = 16 * 1024 * 1024;

fn skills_dir(host: &str) -> &'static str {
    match host {
        "claude" => ".claude/skills",
        other => unreachable!("unknown host {other}"),
    }
}

/// The installed skill's projection directory name (#2286): `moai`, the skill
/// package name; the executable, product and state root stay `moai-cli`. The name
/// is shared with the earlier-generation (Go-era) MoAI `moai` skill, so the two no
/// longer coexist by name: a pre-existing `skills/moai` whose files the install
/// receipt does not own is blocked with guidance and never replaced automatically
/// (decision row 22). The host receipt namespace `hosts/<SKILL_DIR>/` follows this
/// name, so receipts written for the earlier `skills/moai-cli` root never supply a
/// baseline for this one.
pub(crate) const SKILL_DIR: &str = "moai";

/// Guidance appended wherever a `moai` skill folder this tool did not write is found
/// (decision row 22, #2286): block and guide, never replace automatically. The
/// backup-then-replace path is a separate, user-confirmed procedure (#2483): the plan
/// previews it and `update-apply --confirm-backup-replace <token>` runs it.
pub(crate) const GO_ERA_GUIDANCE: &str = "this can be an earlier-generation (Go-era) \
     MoAI `moai` skill at that path; moai will not replace it — move it aside \
     yourself, or wait for a confirmed backup-then-replace procedure";

/// The folder that holds the host's `skills/` folder: Claude's host folder
/// ([`crate::host_home`]: `~/.claude` or `CLAUDE_CONFIG_DIR`, card C-79).
/// A relocated `skills` link to the default `~/.claude/skills` is followed there (user decision
/// 2026-11-17, "기본 폴더 링크만 허용"), so preview and apply name the same folder; `base` is where
/// the link checks start.
fn skills_place(home: &Path, host: &str) -> Result<crate::host_home::Place> {
    let rel = skills_dir(host);
    crate::host_home::place(
        crate::host_home::Host::Claude,
        home,
        &format!(
            "{}/{SKILL_DIR}",
            rel.strip_prefix(".claude/").unwrap_or(rel)
        ),
    )
}

fn skills_parent(home: &Path, host: &str) -> Result<PathBuf> {
    let root = projection_root(home, host)?;
    Ok(root
        .parent()
        .map_or_else(|| root.clone(), Path::to_path_buf))
}

pub(crate) fn projection_root(home: &Path, host: &str) -> Result<PathBuf> {
    Ok(skills_place(home, host)?.path())
}

/// UTC RFC3339 second precision; local copy of install.rs's private formatter.
pub(crate) fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

// --- staged package -----------------------------------------------------------------

/// The staged new package: `moai-package-tree-v1` digest plus every file's bytes.
pub struct StagedPackage {
    pub digest: String,
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Stages the package directory. `package_digest` is the single source of the digest
/// (and of the SKILL.md/symlink/size rules); the walk below mirrors its limits to also
/// carry the bytes.
pub fn stage_package(src: &Path) -> Result<StagedPackage> {
    let digest = crate::package_digest(src)?;
    let mut files = BTreeMap::new();
    let mut entries = 0usize;
    let mut total = 0usize;
    walk_files(src, src, &mut files, &mut entries, &mut total, 0)?;
    Ok(StagedPackage { digest, files })
}

fn walk_files(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
    entries: &mut usize,
    total: &mut usize,
    depth: usize,
) -> Result<()> {
    if depth > WALK_DEPTH {
        return Err("package nesting limit exceeded".into());
    }
    for entry in fs::read_dir(dir).map_err(|_| "package directory unavailable")? {
        *entries += 1;
        if *entries > WALK_ENTRIES {
            return Err("package entry limit exceeded".into());
        }
        let path = entry.map_err(|_| "package entry unavailable")?.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| "package metadata unavailable")?;
        if meta.file_type().is_symlink() {
            return Err("package symlink refused".into());
        }
        if meta.is_dir() {
            walk_files(root, &path, files, entries, total, depth + 1)?;
        } else if meta.is_file() {
            if meta.len() > FILE_LIMIT {
                return Err("package file exceeds the size limit".into());
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|_| "package path invalid")?
                .to_str()
                .ok_or("non UTF-8 package path")?
                .replace('\\', "/");
            if !relative_ok(&rel) {
                return Err("nonportable package path".into());
            }
            let bytes = fs::read(&path).map_err(|_| "package read failed")?;
            *total += bytes.len();
            if *total > WALK_BYTES {
                return Err("package too large".into());
            }
            files.insert(rel, bytes);
        } else {
            return Err("package special file refused".into());
        }
        if files.len() > WALK_FILES {
            return Err("package file limit exceeded".into());
        }
    }
    Ok(())
}

// --- plan types ---------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FilePlan {
    pub host: String,
    pub path: String,
    /// create | update | unchanged | conflict | preserved | remove | remove_blocked
    ///
    /// `remove` (SPEC-20261207-update-output D-4) is a file we installed that the new package
    /// dropped and whose bytes still equal the install record: a confirmed apply moves it into
    /// the backup folder. `remove_blocked` is one we installed that was edited since.
    pub action: String,
    pub baseline_sha256: Option<String>,
    pub current_sha256: Option<String>,
    pub new_sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HostPlan {
    pub host: String,
    pub projection_root: String,
    /// ok | blocked (REQ-04B-02: one blocked host never stops the others)
    pub preflight: String,
    pub blocked_reason: Option<String>,
    pub files: Vec<FilePlan>,
    /// #2483: offered only for a host blocked by an unmanaged existing package (a
    /// clean scan, nothing owned). Left out otherwise, so other plans keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_then_replace: Option<BackupThenReplace>,
    /// SPEC-20261123-update-adopt-unowned: the files of an unmanaged skill folder that the
    /// confirmed update takes over (their bytes equal the package or an earlier generation).
    /// Left out when nothing is adopted, so other plans keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adopt: Option<AdoptPreview>,
    /// SPEC-20261125-update-conflict-baseline revision 2: the opt-in replacement of the files in
    /// conflict (a backup first). Left out when no file is in conflict, so other plans keep
    /// their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_replace: Option<ConflictReplace>,
    /// SPEC-20261125-update-conflict-baseline revision 3 (REQ-19): the steps that need a backup
    /// and are left undone because the HOME's `.moai` cannot take one. Left out when empty, so
    /// other plans keep their bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backup_blocked: Vec<BackupBlocked>,
    /// #2521: the `install_id` of the earlier version folder whose host receipt supplies
    /// this host's baseline (see [`resolve_host_receipt`]). Left out when the baseline is
    /// this installation's own receipt or there is none, so other plans keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt_from: Option<String>,
    /// Card C-67 (audit N1): the warning line when `--allow-older` plans this build over a
    /// newer installed version (going back, #2521 A → B → A). Left out otherwise, so other
    /// plans keep their bytes; being part of the plan, it is bound by `plan_digest`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub going_back: Option<String>,
}

/// One file an update adopts (SPEC-20261123-update-adopt-unowned): the receipt does not own it,
/// its bytes equal a file the tool wrote.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AdoptFile {
    pub path: String,
    /// The sha256 on disk at plan time, which the receipt then owns.
    pub sha256: String,
    /// `package` (the file of this build's package) or `generation:<where it was found>`.
    pub matched: String,
}

/// The adoption preview of one host. A confirmed update copies every file below and a manifest
/// into a new folder under `backup_root`, then writes the receipt that owns them. No skill byte
/// is rewritten by the adoption itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AdoptPreview {
    pub files: Vec<AdoptFile>,
    pub backup_root: String,
    pub backup_layout: String,
}

/// One conflicting file a confirmed replacement would overwrite (SPEC-20261125-update-conflict-
/// baseline revision 2, REQ-10): the bytes on disk at plan time and the package's.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ConflictFile {
    pub path: String,
    pub current_sha256: String,
    pub new_sha256: String,
}

/// The replacement offer of a host with files in conflict. Only `--confirm-conflict-replace
/// <confirm_token>` together with `--confirm` copies each file below into a new folder under
/// `backup_root` and then writes the package bytes over it; without the flag every conflict keeps
/// the user's bytes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ConflictReplace {
    pub files: Vec<ConflictFile>,
    pub backup_root: String,
    pub backup_layout: String,
    pub confirm_token: String,
    pub apply_flag: String,
}

/// A step of the update that needs a backup and was left undone because the HOME has no usable
/// backup folder (SPEC-20261125-update-conflict-baseline revision 3, REQ-19, REQ-20).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BackupBlocked {
    /// `conflict-replace`, `adopt`, `backup-replace`, `flow-rule-removal` or `remove-dropped`.
    pub step: String,
    /// Why the backup folder is unusable.
    pub reason: String,
}

/// The files of a host that are in conflict with a package file to write.
fn conflict_files(files: &[FilePlan]) -> Vec<ConflictFile> {
    files
        .iter()
        .filter(|f| f.action == "conflict")
        .filter_map(|f| {
            Some(ConflictFile {
                path: f.path.clone(),
                current_sha256: f.current_sha256.clone()?,
                new_sha256: f.new_sha256.clone()?,
            })
        })
        .collect()
}

/// The offer of the agents layer or the rules layer for the conflicting files of one host
/// (SPEC-20261207-update-conflict-replace REQ-1, REQ-2, REQ-8, REQ-10): the token binds the layer,
/// the host and each file's path and both sha256 values. `offered` holds the files the layer found
/// in conflict, as plain paths below the folder the backup reads them from. With no file nothing
/// is offered; with a HOME that cannot take a backup the step is named instead of the offer.
pub(crate) fn layer_conflict_offer(
    layer: &str,
    host: &str,
    offered: Vec<ConflictFile>,
    backup_root: &std::result::Result<PathBuf, String>,
) -> (Option<ConflictReplace>, Option<BackupBlocked>) {
    if offered.is_empty() {
        return (None, None);
    }
    let root = match backup_root {
        Ok(root) => root,
        Err(why) => {
            return (
                None,
                Some(BackupBlocked {
                    step: "conflict-replace".into(),
                    reason: why.clone(),
                }),
            )
        }
    };
    let listing: String = offered
        .iter()
        .map(|f| format!("{}\t{}\t{}\n", f.path, f.current_sha256, f.new_sha256))
        .collect();
    let digest = sha256_hex(format!("{layer}\n{host}\n{listing}").as_bytes());
    let hex = digest.strip_prefix("sha256:").unwrap_or(&digest);
    let token = format!("conflict-replace:{layer}:{host}:{}", &hex[..16]);
    let offer = ConflictReplace {
        files: offered,
        backup_root: root.to_string_lossy().into_owned(),
        backup_layout: format!(
            "<apply UTC>-{host}-{layer}-conflict/{ADOPT_MANIFEST} and <apply UTC>-{host}-{layer}-\
             conflict/{ADOPT_FILES}/<path> (a copy of every replaced file, taken before any file \
             is written; a second run in the same second uses <apply UTC>.2-{host}-{layer}-\
             conflict)"
        ),
        apply_flag: format!("--confirm-conflict-replace {token}"),
        confirm_token: token,
    };
    (Some(offer), None)
}

/// The conflict offers of the agents and the rules layer of a layer plan, in plan order.
fn layer_offers<'a>(
    agents: &'a crate::agent_install::Plan,
    routing: &'a crate::home_routing::Plan,
) -> Vec<&'a ConflictReplace> {
    agents
        .hosts
        .iter()
        .filter_map(|h| h.conflict_replace.as_ref())
        .chain(
            routing
                .hosts
                .iter()
                .filter_map(|h| h.conflict_replace.as_ref()),
        )
        .collect()
}

/// The offer for the conflicting files of one host; `None` when no file is in conflict with a
/// package file to write.
fn conflict_offer(host: &str, files: &[FilePlan], backup_root: &Path) -> Option<ConflictReplace> {
    let offered = conflict_files(files);
    if offered.is_empty() {
        return None;
    }
    let listing: String = offered
        .iter()
        .map(|f| format!("{}\t{}\t{}\n", f.path, f.current_sha256, f.new_sha256))
        .collect();
    let digest = sha256_hex(format!("{host}\n{listing}").as_bytes());
    let hex = digest.strip_prefix("sha256:").unwrap_or(&digest);
    let token = format!("conflict-replace:{host}:{}", &hex[..16]);
    Some(ConflictReplace {
        files: offered,
        backup_root: backup_root.to_string_lossy().into_owned(),
        backup_layout: format!(
            "<apply UTC>-{host}-conflict/{ADOPT_MANIFEST} and <apply UTC>-{host}-conflict/\
             {ADOPT_FILES}/<path> (a copy of every replaced file, taken before any file is \
             written; a second run in the same second uses <apply UTC>.2-{host}-conflict)"
        ),
        apply_flag: format!("--confirm-conflict-replace {token}"),
        confirm_token: token,
    })
}

/// How many sibling version folders adoption reads, bounded like the projection scan.
const GENERATION_FOLDERS: usize = 64;

/// path -> sha256 -> where that file was found.
type Generations = BTreeMap<String, BTreeMap<String, String>>;

/// This build's `versions` folder and its own folder name, when the running binary sits in the
/// version folder layout (either state folder name); `None` for any other location.
fn current_layout(canonical_home: &Path) -> Option<(PathBuf, PathBuf)> {
    let exe = fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    layout_folder(canonical_home, &crate::install::identity_exe(exe))
}

/// A folder that is itself a folder, not a link to one (the link is not followed).
fn is_plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// The files earlier generations of this tool put into a skill folder: the package of every
/// other version folder next to this build's own, `<versions>/<v>/skills/moai`. Like the
/// receipts of such a folder (#2521), they are read only for a build inside the layout; a link
/// in place of a version folder lends nothing, and neither does a package that cannot be read.
/// Reads only.
fn earlier_generations(canonical_home: &Path) -> Generations {
    let mut out: Generations = BTreeMap::new();
    let Some((versions, own)) = current_layout(canonical_home) else {
        return out;
    };
    let Ok(entries) = fs::read_dir(&versions) else {
        return out;
    };
    let mut names: Vec<_> = entries.flatten().map(|e| e.file_name()).collect();
    names.sort();
    for name in names
        .into_iter()
        .filter(|n| n.as_os_str() != own.as_os_str())
        .take(GENERATION_FOLDERS)
    {
        // Every step down to the package is a plain folder, never a link: `source_files` refuses a
        // link at the package folder and inside it, so the two folders above it are checked here.
        // A link in any of them would hand over bytes that live outside the version folder.
        let folder = versions.join(&name);
        let skills = folder.join("skills");
        if !is_plain_dir(&folder) || !is_plain_dir(&skills) {
            continue;
        }
        let Ok(files) = source_files(&skills.join(SKILL_DIR)) else {
            continue;
        };
        for f in files {
            out.entry(f.path)
                .or_default()
                .entry(f.sha256)
                .or_insert_with(|| format!("generation:version folder {}", name.to_string_lossy()));
        }
    }
    out
}

/// One file of the folder a backup-then-replace moves (#2483).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BackupFile {
    pub path: String,
    pub sha256: String,
    /// Permission bits (`mode & 0o7777`); 0 where the platform has none.
    pub mode: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReplaceWith {
    pub package_digest: String,
    pub file_count: usize,
}

/// The backup-then-replace preview of one host (#2483, decision row 22). The original
/// folder is moved whole into `<backup_root>/<apply UTC>-<host>/moai` (a same-filesystem
/// rename: no byte is rewritten, nothing is deleted) beside a `MANIFEST.json` of
/// `source_files`, and the package is created in its place. It runs only when
/// `update-apply` carries `confirm_token`, which is bound to `source_tree_sha256`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BackupThenReplace {
    pub source_root: String,
    pub source_files: Vec<BackupFile>,
    pub source_file_count: usize,
    pub source_tree_sha256: String,
    pub backup_root: String,
    pub backup_layout: String,
    pub replace_with: ReplaceWith,
    pub confirm_token: String,
    pub apply_flag: String,
}

/// The backup a backup-then-replace receipt points at (#2483).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReplaceBackup {
    pub dir: String,
    pub manifest_sha256: String,
    pub source_tree_sha256: String,
    pub file_count: usize,
}

const BACKUP_MANIFEST: &str = "MANIFEST.json";
/// The manifest and the copied files of an adoption backup (same manifest name as a replace).
const ADOPT_MANIFEST: &str = BACKUP_MANIFEST;
const ADOPT_FILES: &str = "files";
/// The moved original folder inside a backup directory.
pub(crate) const BACKUP_TREE: &str = "moai";
/// #2505: the package is staged and verified here before the original folder moves.
pub(crate) const BACKUP_INCOMING: &str = "incoming";

fn file_mode(meta: &fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o7777
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        0
    }
}

/// Every regular file under `root` with its sha256 and mode, sorted by path. Refuses
/// symlinks and special files; bounded like the projection scan.
pub(crate) fn source_files(root: &Path) -> Result<Vec<BackupFile>> {
    fn walk(
        root: &Path,
        dir: &Path,
        out: &mut Vec<BackupFile>,
        total: &mut usize,
        depth: usize,
    ) -> Result<()> {
        if depth > WALK_DEPTH {
            return Err("backup source nesting limit exceeded".into());
        }
        for entry in fs::read_dir(dir).map_err(|_| "backup source directory unavailable")? {
            let path = entry.map_err(|_| "backup source entry unavailable")?.path();
            let meta =
                fs::symlink_metadata(&path).map_err(|_| "backup source metadata unavailable")?;
            if meta.file_type().is_symlink() {
                return Err("backup source contains a symlink; refused".into());
            }
            if meta.is_dir() {
                walk(root, &path, out, total, depth + 1)?;
            } else if meta.is_file() {
                if meta.len() > FILE_LIMIT {
                    return Err("backup source file exceeds the size limit".into());
                }
                let rel = path
                    .strip_prefix(root)
                    .map_err(|_| "backup source path invalid")?
                    .to_str()
                    .ok_or("non UTF-8 backup source path")?
                    .replace('\\', "/");
                let bytes = fs::read(&path).map_err(|_| "backup source read failed")?;
                *total += bytes.len();
                if *total > WALK_BYTES || out.len() >= WALK_FILES {
                    return Err("backup source too large".into());
                }
                out.push(BackupFile {
                    path: rel,
                    sha256: sha256_hex(&bytes),
                    mode: file_mode(&meta),
                });
            } else {
                return Err("backup source special file refused".into());
            }
        }
        Ok(())
    }
    let meta = fs::symlink_metadata(root).map_err(|_| "backup source unavailable")?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("backup source is not a plain directory".into());
    }
    let mut out = Vec::new();
    walk(root, root, &mut out, &mut 0, 0)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// One digest over the sorted (path, sha256, mode) list.
pub(crate) fn source_tree_sha256(files: &[BackupFile]) -> String {
    let mut text = String::new();
    for f in files {
        text.push_str(&format!("{}\0{}\0{:o}\n", f.path, f.sha256, f.mode));
    }
    sha256_hex(text.as_bytes())
}

/// Test seam (#2544): `MOAI_TEST_FAULT=<point>` makes one rename report a failure as if
/// the OS refused it, without performing it, so the recovery after it runs for real. Debug
/// builds only; a release build never consults it.
fn injected_rename_error(point: &str) -> Option<std::io::Error> {
    #[cfg(debug_assertions)]
    if std::env::var("MOAI_TEST_FAULT").as_deref() == Ok(point) {
        return Some(std::io::Error::other(format!(
            "injected test fault at {point}"
        )));
    }
    let _ = point;
    None
}

/// Test seam (#2483 AC-4): `MOAI_TEST_FAULT=<point>` fails the backup-then-replace
/// at that point. Read only in debug builds; a release build never consults it.
pub(crate) fn test_fault(point: &str) -> Result<()> {
    #[cfg(debug_assertions)]
    if std::env::var("MOAI_TEST_FAULT").as_deref() == Ok(point) {
        return Err(format!("injected test fault at {point}"));
    }
    let _ = point;
    Ok(())
}

/// Test seam (#2483 AC-5, #2505 X6): `MOAI_TEST_FAULT=<point>` appends one byte to the
/// first file of `files` under `dir`, standing in for a writer that changes a folder between
/// a move and its manifest check (`corrupt_after_move` in the replace, `corrupt_after_restore`
/// in recovery). Debug builds only.
pub(crate) fn test_corrupt_first_file(point: &str, dir: &Path, files: &[BackupFile]) {
    #[cfg(debug_assertions)]
    if std::env::var("MOAI_TEST_FAULT").as_deref() == Ok(point) {
        if let Some(first) = files.first() {
            if let Ok(mut f) = fs::OpenOptions::new()
                .append(true)
                .open(dir.join(&first.path))
            {
                use std::io::Write as _;
                let _ = f.write_all(b"x");
            }
        }
    }
    let _ = (point, dir, files);
}

/// Refuses a symlink in any existing component from `dir` up to the first folder with a state
/// folder name ([`crate::home_root::is_state_dir_name`]), that folder included.
pub(crate) fn refuse_state_symlinks(dir: &Path, what: &str) -> Result<()> {
    let mut cursor = dir;
    loop {
        if let Ok(m) = fs::symlink_metadata(cursor) {
            if m.file_type().is_symlink() {
                return Err(format!("{what} path is a symlink; refused"));
            }
        }
        if cursor
            .file_name()
            .is_some_and(crate::home_root::is_state_dir_name)
        {
            return Ok(());
        }
        cursor = match cursor.parent() {
            Some(p) => p,
            None => return Ok(()),
        };
    }
}

/// The guard before an update writes a backup: no link on the way to the backup folder, and none
/// on the way to the HOME's state folder either. The state folder holds the receipts the same
/// update writes next; the backup used to sit under it, so its guard covered both, and a link at
/// `~/.moai` now needs its own check (the audit of the symlink refusal, B1).
pub(crate) fn refuse_backup_roots(home: &Path, backups: &Path) -> Result<()> {
    refuse_state_symlinks(backups, "backup")?;
    refuse_state_symlinks(&crate::home_root::path(home), "state")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ProtocolRange {
    pub min: u32,
    pub max: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FileHash {
    pub host: String,
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UpdatePlan {
    pub schema_version: u32,
    pub protocol_version: u32,
    pub protocol_range: ProtocolRange,
    /// Canonical home; binds the plan so a replay under another HOME is refused.
    pub home: String,
    pub scope: Vec<String>,
    pub source_version: Option<String>,
    pub target_version: String,
    pub package_digest: String,
    pub hosts: Vec<HostPlan>,
    pub expected_file_hashes: Vec<FileHash>,
    pub rollback_manifest: Vec<FileHash>,
    pub plan_digest: String,
}

// --- host receipt -------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostReceiptEntry {
    pub path: String,
    pub action: String,
    pub before_sha256: Option<String>,
    pub after_sha256: Option<String>,
    pub published: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostReceipt {
    pub schema_version: u32,
    pub install_id: String,
    pub host: String,
    pub operation: String,
    pub plan_digest: String,
    pub package_digest: String,
    pub package_version: String,
    /// The commit this build came from (SPEC-20261203-build-commit-metadata REQ-5): the
    /// same string `--version` shows. `None` for a build that could not name one. `default`
    /// keeps receipts written before the field readable.
    #[serde(default)]
    pub build_commit: Option<String>,
    /// The previous receipt's `package_version` — the version this apply replaces
    /// (REQ-04C-06 recovery input, #2089). Absent on a first apply. `default` keeps
    /// pre-#2089 receipts readable.
    #[serde(default)]
    pub version_before: Option<String>,
    /// pending | committed (REQ-04B-04/05: a failed apply stays pending) | recovered
    /// (04-C #2000: a pending host whose changes were all reverted; read like committed)
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    /// This apply's file actions (before/after per file). When a committed ordinary apply keeps
    /// a `backup`, its writes come first, in write order, followed by one `unchanged` entry at
    /// the owned digest for every other owned path (SPEC-20261126-keep-restore-backup REQ-2).
    pub entries: Vec<HostReceiptEntry>,
    /// Ownership manifest: every file this host owns and its sha at this receipt's
    /// commit point. The plan's baseline comes from here (REQ-04B-01). A pending
    /// receipt keeps the PRE-apply manifest, so a crashed apply surfaces as per-file
    /// conflict instead of a silent overwrite (04-C recovers).
    pub owned: Vec<FileHash>,
    /// #2268 additive (REQ-3): whether the projection root already existed before this
    /// apply. On a first apply (`version_before` none) into a pre-existing root, the
    /// created entries landed inside a previously unmanaged folder — recovery lists
    /// them. serde-default keeps pre-#2268 receipts readable.
    #[serde(default)]
    pub top_skills_existed_before: bool,
    /// #2483: set by a backup-then-replace apply; recovery restores from it. A later ordinary
    /// apply of the same installation that commits keeps it from that installation's committed
    /// receipt; a failed one does not (SPEC-20261126-keep-restore-backup REQ-1, REQ-6, REQ-7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<ReplaceBackup>,
}

/// Receipt path; `create` also creates the directory chain (apply only — the plan must
/// not write anything, so it passes `false`).
/// The skill namespace keeps pre-rename receipts from owning the new projection.
pub(crate) fn host_receipt_path(
    home: &Path,
    install_id: &str,
    host: &str,
    create: bool,
) -> Result<PathBuf> {
    let dir = crate::home_root::path(home)
        .join("installations")
        .join(install_id)
        .join("hosts")
        .join(SKILL_DIR);
    if create {
        // Refuse a symlink in any component below ~/.moai before creating.
        let mut cursor = dir.as_path();
        let mut parts: Vec<PathBuf> = Vec::new();
        while let Some(parent) = cursor.parent() {
            parts.push(cursor.to_path_buf());
            cursor = parent;
            if cursor
                .file_name()
                .is_some_and(crate::home_root::is_state_dir_name)
            {
                break;
            }
        }
        for part in parts.iter().rev() {
            if let Ok(m) = fs::symlink_metadata(part) {
                if m.file_type().is_symlink() {
                    return Err("installations receipt path is a symlink; refused".into());
                }
            }
        }
        fs::create_dir_all(&dir).map_err(|_| "host receipt directory unavailable")?;
    }
    Ok(dir.join(format!("{host}.json")))
}

pub(crate) fn load_host_receipt(path: &Path) -> Result<Option<HostReceipt>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => Err("host receipt is a symlink; refused".into()),
        Ok(_) => {
            let meta = fs::metadata(path).map_err(|_| "host receipt metadata unavailable")?;
            if !meta.is_file() || meta.len() > FILE_LIMIT {
                return Err("host receipt is not a bounded regular file".into());
            }
            let bytes = fs::read(path).map_err(|_| "host receipt read failed")?;
            let receipt: HostReceipt = serde_json::from_slice(&bytes)
                .map_err(|_| "invalid host receipt; no values were logged".to_string())?;
            Ok(Some(receipt))
        }
        Err(_) => Ok(None),
    }
}

/// Writes the receipt through the 01-B publish engine (temp + fsync + rename + parent
/// directory fsync), REQ-04B-04(a).
pub(crate) fn save_host_receipt(
    home: &Path,
    install_id: &str,
    receipt: &HostReceipt,
) -> Result<()> {
    let path = host_receipt_path(home, install_id, &receipt.host, true)?;
    let bytes =
        serde_json::to_vec_pretty(receipt).map_err(|_| "receipt encode failed".to_string())?;
    let before = read_opt(&path)?;
    publish_replace(&path, before.as_deref(), &bytes)
}

/// REQ-04C-03 (#2089): preserve every file this host will overwrite as a known-good
/// copy BEFORE the apply transaction starts (the pending receipt included) — a copy
/// failure starts nothing for the host. Copies live at
/// `~/.moai/installations/<id>/hosts/moai/<host>/known-good/<hex>`, where `<hex>` is the
/// bare-hex sha256 of the exact before bytes — a filename-valid form like `install_id`;
/// the receipt's `before_sha256` carries the same digest with its `sha256:` prefix, so
/// recovery derives the path by stripping that prefix. `create` actions have no before
/// bytes and get no copy. Exclusive create: an existing regular file under the same
/// digest name is reused only after verifying it holds that digest's bytes — a
/// mismatched copy (a partial write from a failed save) is replaced with the true
/// bytes, and every fresh copy is read back and verified. No retention or GC: copies
/// accumulate for the life of the installation.
// @MX:DEBT: known-good copies accumulate with no retention or GC
// @MX:CEILING: RC1 fixture scale — a handful of hosts and files per installation
// @MX:UPGRADE: the real installer ships (P12 release matrix) — add retention/GC then
fn known_good_copies(
    home: &Path,
    install_id: &str,
    host: &str,
    root: &Path,
    writes: &[&FilePlan],
) -> Result<()> {
    for w in writes {
        if w.action != "update" {
            continue;
        }
        let target = root.join(&w.path);
        let bytes = read_opt(&target)?.ok_or("known-good: update target missing")?;
        let hex = format!("{:x}", Sha256::digest(&bytes));
        let dir = crate::home_root::path(home)
            .join("installations")
            .join(install_id)
            .join("hosts")
            .join(SKILL_DIR)
            .join(host)
            .join("known-good");
        // Refuse a symlink in any component below ~/.moai before creating (same
        // hygiene as the receipt path).
        let mut cursor = dir.as_path();
        let mut parts: Vec<PathBuf> = Vec::new();
        while let Some(parent) = cursor.parent() {
            parts.push(cursor.to_path_buf());
            cursor = parent;
            if cursor
                .file_name()
                .is_some_and(crate::home_root::is_state_dir_name)
            {
                break;
            }
        }
        for part in parts.iter().rev() {
            if let Ok(m) = fs::symlink_metadata(part) {
                if m.file_type().is_symlink() {
                    return Err("installations known-good path is a symlink; refused".into());
                }
            }
        }
        fs::create_dir_all(&dir).map_err(|_| "known-good directory unavailable")?;
        let path = dir.join(&hex);
        if fs::symlink_metadata(&path).is_ok() {
            // A file under this digest name already exists: reuse only a regular
            // file that actually holds its digest's bytes — a partial write from a
            // failed earlier save must not survive as a "known-good" copy. A
            // directory or symlink planted at the path is a refusal, not a reuse;
            // a mismatched regular file is replaced with the true bytes.
            let m = fs::symlink_metadata(&path).map_err(|_| "known-good copy state unavailable")?;
            if !m.is_file() {
                return Err("known-good digest path is not a regular file".into());
            }
            let existing = fs::read(&path).map_err(|_| "known-good copy read failed")?;
            if format!("{:x}", Sha256::digest(&existing)) == hex {
                continue;
            }
            // 01-B temp+rename (REQ-01B-03): stage() re-verifies the on-disk bytes
            // right before the rename, and the rename swaps the inode, so a hard
            // link sharing the corrupt copy keeps its own bytes — an in-place
            // truncate would corrupt every link (#2103).
            publish_replace(&path, Some(&existing), &bytes)?;
        } else {
            // Exclusive create through the same engine (REQ-01B-04): the temp file
            // is hard-linked into place and the publish fails explicitly if the
            // path appeared meanwhile.
            publish_exclusive(&path, &bytes)?;
        }
        // Read-back verification: what is on disk must be the digest the name
        // promises (save-time digest re-verification).
        let stored = fs::read(&path).map_err(|_| "known-good copy read failed")?;
        if format!("{:x}", Sha256::digest(&stored)) != hex {
            return Err("known-good copy does not hold its digest's bytes".into());
        }
    }
    Ok(())
}

/// SPEC-20261125-update-installed-from-link REQ-4 to REQ-8 and REQ-10 to REQ-12: an apply that
/// writes no file for a host leaves this build's version in the host's receipt, so the receipt no
/// longer names a build that is gone. Whether anything is recorded is decided on the baseline
/// receipt the plan used: only one that is committed or recovered and names another version counts;
/// an absent or pending one, or one that already names this build, writes nothing.
///
/// When this installation has its own receipt, it is updated in place and only its version, finish
/// time and owned list (the baseline's) change: `recovery-plan` reads this installation's receipt,
/// its `backup` and `entries` included, and a receipt built anew would drop the way back to the
/// folder a backup-then-replace moved aside. An own receipt that is neither committed nor
/// recovered is left as it is. Without an own receipt a new one is written, with the baseline's
/// owned list, no entries and no backup.
///
/// Every write goes through [`save_host_receipt`] (under this installation's id, like every
/// apply); a failing save is an error. A blocked or pending host never gets here: the apply skips
/// it before. Returns the saved receipt's status, or `None` when nothing was written.
fn record_version_only(
    home: &Path,
    canonical_home: &Path,
    install_id: &str,
    host: &str,
    target_version: &str,
    plan_digest: &str,
    package_digest: &str,
) -> Result<Option<String>> {
    let Some(previous) = resolve_host_receipt(canonical_home, install_id, host)?.receipt else {
        return Ok(None);
    };
    if !matches!(previous.status.as_str(), "committed" | "recovered")
        || previous.package_version == target_version
    {
        return Ok(None);
    }
    let now = now_rfc3339();
    let owned = owned_vec(host, &owned_map(Some(&previous)));
    let own = load_host_receipt(&host_receipt_path(canonical_home, install_id, host, false)?)?;
    let receipt = match own {
        Some(own) if !matches!(own.status.as_str(), "committed" | "recovered") => return Ok(None),
        Some(mut own) => {
            own.package_version = target_version.to_string();
            own.finished_at = Some(now);
            own.owned = owned;
            own
        }
        None => HostReceipt {
            schema_version: crate::install::RECEIPT_SCHEMA_VERSION,
            install_id: install_id.to_string(),
            host: host.to_string(),
            operation: "update.apply".into(),
            plan_digest: plan_digest.to_string(),
            package_digest: package_digest.to_string(),
            package_version: target_version.to_string(),
            build_commit: crate::build_commit::BUILD_COMMIT.map(str::to_string),
            version_before: Some(previous.package_version.clone()),
            top_skills_existed_before: fs::symlink_metadata(skills_parent(home, host)?).is_ok(),
            status: "committed".into(),
            started_at: now.clone(),
            finished_at: Some(now),
            entries: Vec::new(),
            owned,
            backup: None,
        },
    };
    save_host_receipt(canonical_home, install_id, &receipt)?;
    Ok(Some(receipt.status))
}

pub(crate) fn owned_map(receipt: Option<&HostReceipt>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(r) = receipt {
        for f in &r.owned {
            map.insert(f.path.clone(), f.sha256.clone());
        }
    }
    map
}

fn owned_vec(host: &str, map: &BTreeMap<String, String>) -> Vec<FileHash> {
    map.iter()
        .map(|(p, s)| FileHash {
            host: host.to_string(),
            path: p.clone(),
            sha256: s.clone(),
        })
        .collect()
}

// --- inventory / preflight ----------------------------------------------------------

struct ProjectionScan {
    files: BTreeMap<String, String>, // rel -> sha256
}

/// Reads the projection tree (shas only). Only called on an existing root: any
/// structural hazard (symlink, special file, oversized/unreadable file) becomes an
/// `Err` that the caller turns into the host's `blocked` reason (REQ-04B-02).
fn scan_projection(root: &Path) -> std::result::Result<ProjectionScan, String> {
    let meta =
        fs::symlink_metadata(root).map_err(|_| "projection directory unavailable".to_string())?;
    if meta.file_type().is_symlink() {
        return Err("projection path is a symlink; refused".into());
    }
    if !meta.is_dir() {
        return Err("projection path is not a directory".into());
    }
    let mut files = BTreeMap::new();
    let mut entries = 0usize;
    let mut total = 0usize;
    scan_walk(root, root, &mut files, &mut entries, &mut total, 0)?;
    Ok(ProjectionScan { files })
}

fn scan_walk(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, String>,
    entries: &mut usize,
    total: &mut usize,
    depth: usize,
) -> std::result::Result<(), String> {
    if depth > WALK_DEPTH {
        return Err("projection nesting limit exceeded".into());
    }
    for entry in fs::read_dir(dir).map_err(|_| "projection directory unavailable")? {
        *entries += 1;
        if *entries > WALK_ENTRIES {
            return Err("projection entry limit exceeded".into());
        }
        let path = entry.map_err(|_| "projection entry unavailable")?.path();
        let meta = fs::symlink_metadata(&path).map_err(|_| "projection metadata unavailable")?;
        if meta.file_type().is_symlink() {
            return Err("projection contains a symlink; refused".into());
        }
        if meta.is_dir() {
            scan_walk(root, &path, files, entries, total, depth + 1)?;
        } else if meta.is_file() {
            if meta.len() > FILE_LIMIT {
                return Err("projection file exceeds the size limit".into());
            }
            let rel = path
                .strip_prefix(root)
                .map_err(|_| "projection path invalid")?
                .to_str()
                .ok_or("non UTF-8 projection path")?
                .replace('\\', "/");
            let bytes = fs::read(&path).map_err(|_| "projection read failed")?;
            *total += bytes.len();
            if *total > WALK_BYTES {
                return Err("projection too large".into());
            }
            files.insert(rel, sha256_hex(&bytes));
        } else {
            return Err("projection special file refused".into());
        }
        if files.len() > WALK_FILES {
            return Err("projection file limit exceeded".into());
        }
    }
    Ok(())
}

/// Refuses a symlink in any existing component between the home and the projection root.
fn ancestor_symlinks(home: &Path, root: &Path) -> Result<()> {
    let mut cursor = root.to_path_buf();
    while cursor.starts_with(home) && cursor != home {
        match fs::symlink_metadata(&cursor) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err("projection path is a symlink; refused".into())
            }
            Ok(_) => (),
            Err(_) => (), // missing components are created at apply time
        }
        cursor = cursor
            .parent()
            .ok_or("projection path invalid")?
            .to_path_buf();
    }
    Ok(())
}

/// Cross-filesystem projection (unix device ids): receipt and files would live on
/// different filesystems, weakening the crash ordering. Non-unix platforms skip the
/// check and make no claim.
#[cfg(unix)]
fn cross_filesystem(home: &Path, root: &Path) -> Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let state = crate::home_root::path(home);
    match (fs::metadata(&state), fs::metadata(root)) {
        (Ok(a), Ok(b)) => Ok(a.dev() != b.dev()),
        _ => Ok(false),
    }
}

#[cfg(not(unix))]
fn cross_filesystem(_home: &Path, _root: &Path) -> Result<bool> {
    Ok(false)
}

fn writable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o200 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        fs::metadata(path).is_ok()
    }
}

/// Runs the host preflight (REQ-04B-02) and, when safe, the projection scan in one
/// pass. Returns the `blocked` reason (if any) and the scan (an absent projection is
/// an empty scan, not a block). Every hazard becomes a reason; nothing escapes as a
/// global error.
fn preflight(home: &Path, host: &str) -> (Option<String>, Option<ProjectionScan>) {
    let root = match projection_root(home, host) {
        Ok(r) => r,
        Err(e) => return (Some(e), None),
    };
    // Links are checked from the host folder down: below HOME for `~/.claude`, below the
    // relocated folder's parent for `CLAUDE_CONFIG_DIR` (that folder itself included).
    let base = skills_place(home, host).map_or_else(|_| home.to_path_buf(), |p| p.base);
    let top = if base == home {
        home.to_path_buf()
    } else {
        base.parent()
            .map_or_else(|| base.clone(), Path::to_path_buf)
    };
    if let Err(e) = ancestor_symlinks(&top, &root) {
        return (Some(e), None);
    }
    let meta = match fs::symlink_metadata(&root) {
        Err(_) => {
            // Absent projection: apply may create it, so the nearest existing ancestor
            // must be writable.
            let mut cursor = match root.parent() {
                Some(p) => p.to_path_buf(),
                None => return (Some("projection path invalid".into()), None),
            };
            loop {
                if fs::symlink_metadata(&cursor).is_ok() {
                    if !writable(&cursor) {
                        return (
                            Some("skills parent directory is not writable; refused".into()),
                            None,
                        );
                    }
                    break;
                }
                match cursor.parent() {
                    Some(p) => cursor = p.to_path_buf(),
                    None => break,
                }
            }
            return (
                None,
                Some(ProjectionScan {
                    files: BTreeMap::new(),
                }),
            );
        }
        Ok(m) => m,
    };
    if meta.file_type().is_symlink() {
        return (Some("projection path is a symlink; refused".into()), None);
    }
    let scan = match scan_projection(&root) {
        Ok(s) => s,
        Err(e) => return (Some(e), None),
    };
    if !writable(&root) {
        return (
            Some("projection directory is not writable; refused".into()),
            None,
        );
    }
    if cross_filesystem(home, &root).unwrap_or(false) {
        return (
            Some("cross-filesystem projection; receipt and files must share one filesystem".into()),
            None,
        );
    }
    (None, Some(scan))
}

// --- plan ---------------------------------------------------------------------------

/// Computes the current installation id through 04-A's public API (no 04-A changes).
pub(crate) fn current_install_id(home: &Path) -> Result<String> {
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    Ok(plan_receipt(&exe, home, InstallerOwner::Unknown)?.install_id)
}

/// Where a host's baseline receipt comes from (#2521).
pub(crate) struct ReceiptSource {
    pub receipt: Option<HostReceipt>,
    /// The earlier installation's id when its receipt was adopted.
    pub from: Option<String>,
    /// Set when no baseline can be chosen safely; the host is blocked with this reason.
    pub blocked: Option<String>,
}

/// The decided layout installs every build in its own folder,
/// `<home>/.moai/versions/<version>/bin/<exe>` (decisions L165), and `install_id` is
/// derived from that path, so each upgrade starts a new installation id. Returns the
/// `versions` directory and this build's folder name when the canonical executable sits
/// exactly there (compared by path components); `None` for any other location. The state folder
/// is either name (`~/.moai` or `~/.moai-cli`, [`crate::bin_names::versions_dir_of`]); the
/// receipts stay under the one the HOME resolves to.
fn layout_folder(canonical_home: &Path, canonical_exe: &Path) -> Option<(PathBuf, PathBuf)> {
    let bin = canonical_exe.parent()?;
    let versions = crate::bin_names::versions_dir_of(canonical_home, bin)?;
    let folder = bin.parent()?;
    Some((versions, PathBuf::from(folder.file_name()?)))
}

/// The version the execution link under `home` points to: the name of the version folder
/// (`<state>/versions/<v>`) that the link's target sits in. Reads only under the `home` argument;
/// it never reads the process HOME or PATH and never runs a `--version`.
///
/// The candidates are read in a fixed order, `<state>/path/moai`, `<state>/path/moai-cli`,
/// `<state>/bin/moai`, and the first that counts wins. A candidate counts only when it is a
/// symlink, its canonical target is a regular file, that file sits exactly in the layout
/// ([`layout_folder`]) and the folder name is UTF-8 and version-shaped. A missing or dangling
/// link, a plain file, a target outside `versions/` and a name such as `a` all give `None`
/// for that candidate, and an unreadable one is skipped the same way.
pub(crate) fn execution_link_version(home: &Path) -> Option<String> {
    let canonical_home = fs::canonicalize(home).ok()?;
    let state = crate::home_root::path(&canonical_home);
    [("path", "moai"), ("path", "moai-cli"), ("bin", "moai")]
        .iter()
        .find_map(|(folder, name)| {
            let link = state.join(folder).join(name);
            if !fs::symlink_metadata(&link).ok()?.file_type().is_symlink() {
                return None;
            }
            let target = fs::canonicalize(&link).ok()?;
            if !fs::metadata(&target).ok()?.is_file() {
                return None;
            }
            let (_, folder) = layout_folder(&canonical_home, &target)?;
            let version = folder.to_str()?;
            crate::headver::compare(version, version)?;
            Some(version.to_string())
        })
}

/// The install ids the builds in the earlier version folders `folders` (names under
/// `versions`) have, each derived from the same path shape as this build's own id. A folder
/// whose path cannot form an id (a name that is not UTF-8) lends nothing and is skipped, so
/// one such folder never fails the whole plan (#2543).
fn earlier_install_ids(
    versions: &Path,
    folders: &[PathBuf],
    exe_name: &std::ffi::OsStr,
) -> Result<Vec<(PathBuf, String)>> {
    Ok(folders
        .iter()
        .filter_map(|name| {
            crate::install::install_id(&versions.join(name).join("bin").join(exe_name))
                .ok()
                .map(|id| (name.clone(), id))
        })
        .collect())
}

/// The ids a receipt of the earlier version folder `folder` may sit under (SPEC-20261124-
/// installed-version-by-name): the folder's own `folder_id` (the running build's executable name),
/// the id under the other name of the build (`moai` and `moai-cli` are one build under two names,
/// and a receipt written before the link was made sits under the name that ran then), and the ids
/// the committed install journal says each of them had before the folder moved. The folder's own
/// id comes first.
fn folder_receipt_ids(
    canonical_home: &Path,
    versions: &Path,
    folder: &Path,
    folder_id: &str,
    exe_name: &std::ffi::OsStr,
) -> Vec<String> {
    let other_name = Path::new(exe_name).file_stem().and_then(|stem| {
        let ext = Path::new(exe_name).extension();
        let other = match stem.to_str()? {
            "moai-cli" => "moai",
            "moai" => "moai-cli",
            _ => return None,
        };
        let mut name = std::ffi::OsString::from(other);
        if let Some(ext) = ext {
            name.push(".");
            name.push(ext);
        }
        Some(name)
    });
    let mut own = vec![folder_id.to_string()];
    if let Some(name) = other_name {
        let path = versions.join(folder).join("bin").join(name);
        own.extend(crate::install::install_id(&path).ok());
    }
    let mut ids = own.clone();
    for id in &own {
        ids.extend(crate::home_install::earlier_ids_of(canonical_home, id));
    }
    ids
}

/// The ids a receipt of the same folder's `moai-cli` may sit under, for a build that runs as
/// `moai` (SPEC-20261129-retire-moai-cli-name REQ-11): the id of that path, which need not
/// exist any more, and the ids the install journal says it had before. Empty for another name.
fn earlier_name_ids(canonical_home: &Path, exe: &Path) -> Vec<String> {
    let ext = exe.extension().and_then(|e| e.to_str());
    if exe.file_stem().and_then(|s| s.to_str()) != Some("moai")
        || !matches!(ext, None | Some("exe"))
    {
        return Vec::new();
    }
    let suffix = ext.map(|e| format!(".{e}")).unwrap_or_default();
    let earlier = exe.with_file_name(format!("{}{suffix}", crate::install::PRODUCT));
    let Ok(id) = crate::install::install_id(&earlier) else {
        return Vec::new();
    };
    let mut ids = vec![id.clone()];
    ids.extend(crate::home_install::earlier_ids_of(canonical_home, &id));
    ids
}

/// Picks the host receipt that supplies the baseline (#2521).
///
/// Beyond its own receipt a build reads two kinds of other installation. A build that runs as
/// `moai` reads the one recorded under the `moai-cli` path of its own folder, wherever it sits.
/// A build inside the layout also reads the host receipts of the other folders under
/// `versions/`, each id derived from the same path shape this build has. The one that finished
/// last is taken, its own included (so going back A → B → A reads B's newer state, not A's
/// stale receipt). Card C-67 (audit N1): when that receipt names a version newer than this
/// build, [`plan_update_in`] blocks the host unless the user asked for the older build with
/// `moai update --allow-older`. A folder or receipt directory that is a symlink lends nothing;
/// a build outside the layout adopts from no other folder and lends to none. The adopted
/// receipt is only read: apply writes the new receipt under this installation's id. Own
/// pending → returned as is (the existing pending block applies); another installation's
/// pending receipt that is newer than every finished one, an unreadable one, or two of them
/// finishing in the same second → blocked, never guessed.
pub(crate) fn resolve_host_receipt(
    canonical_home: &Path,
    install_id: &str,
    host: &str,
) -> Result<ReceiptSource> {
    let mut own = load_host_receipt(&host_receipt_path(canonical_home, install_id, host, false)?)?;
    if own.is_none() {
        // R5 (#2871 U3b): this folder moved with `~/.moai-cli`, so its receipt may still sit under
        // the id it was written under. Only a receipt that names that id and this host counts;
        // the newest of them (by its finish time) stands in for the missing own one.
        for old in crate::home_install::earlier_ids_of(canonical_home, install_id) {
            let path = host_receipt_path(canonical_home, &old, host, false)?;
            if let Ok(Some(r)) = load_host_receipt(&path) {
                let newer = own.as_ref().is_none_or(|o| {
                    r.finished_at.clone().unwrap_or(r.started_at.clone())
                        > o.finished_at.clone().unwrap_or(o.started_at.clone())
                });
                if r.install_id == old && r.host == host && newer {
                    own = Some(r);
                }
            }
        }
    }
    let plain = |receipt| ReceiptSource {
        receipt,
        from: None,
        blocked: None,
    };
    if own.as_ref().is_some_and(|r| r.status == "pending") {
        return Ok(plain(own));
    }
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    let exe = fs::canonicalize(exe).map_err(|_| "binary path unavailable".to_string())?;
    // `moai` beside the same build's `moai-cli` reads the receipts under the canonical name.
    let exe = crate::install::identity_exe(exe);
    // The other installations, each as the ids its receipt may sit under.
    let mut others: Vec<Vec<String>> = Vec::new();
    let beside = earlier_name_ids(canonical_home, &exe);
    if !beside.is_empty() {
        others.push(beside);
    }
    if let Some((versions, own_folder)) = layout_folder(canonical_home, &exe) {
        let exe_name = exe.file_name().ok_or("binary path unavailable")?.to_owned();
        if let Ok(entries) = fs::read_dir(&versions) {
            let mut folders: Vec<PathBuf> = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|_| "versions directory unreadable".to_string())?;
                let name = PathBuf::from(entry.file_name());
                if name == own_folder {
                    continue;
                }
                match fs::symlink_metadata(entry.path()) {
                    Ok(m) if m.is_dir() => folders.push(name),
                    _ => continue, // a link or a file lends nothing
                }
            }
            folders.sort();
            for (folder, folder_id) in earlier_install_ids(&versions, &folders, &exe_name)? {
                if folder_id == install_id {
                    continue;
                }
                // R5 (#2871 U3b): a folder that moved with `~/.moai-cli` may hold its receipts
                // under the id it had before (the committed install journal says which), and a
                // receipt may sit under either executable name of the build. The folder's own id
                // comes first; of the finished receipts it holds, the newest stands for the
                // folder, so one folder never ties with itself. With no journal and one name this
                // is the folder's own id alone.
                others.push(folder_receipt_ids(
                    canonical_home,
                    &versions,
                    &folder,
                    &folder_id,
                    &exe_name,
                ));
            }
        }
    }
    let installations = crate::home_root::path(canonical_home).join("installations");
    let blocked = |reason: String| ReceiptSource {
        receipt: None,
        from: None,
        blocked: Some(reason),
    };

    let finished_key = |r: &HostReceipt| r.finished_at.clone().unwrap_or(r.started_at.clone());
    // (key, id, receipt); own first so it wins a tie with an earlier folder.
    let mut best: Option<(String, Option<String>, HostReceipt)> =
        own.map(|r| (finished_key(&r), None, r));
    let mut newest_pending: Option<(String, String)> = None;
    let mut tie = false;

    for ids in others {
        let mut chosen: Option<(String, HostReceipt)> = None;
        for id in ids {
            if id == install_id {
                continue;
            }
            match fs::symlink_metadata(installations.join(&id)) {
                Ok(m) if m.is_dir() => {}
                _ => continue, // never installed anything, or a linked receipt directory
            }
            let path = host_receipt_path(canonical_home, &id, host, false)?;
            let receipt = match load_host_receipt(&path) {
                Ok(Some(r)) => r,
                Ok(None) => continue,
                Err(e) => {
                    return Ok(blocked(format!(
                        "the host receipt of the earlier installation {id} is unreadable ({e}); \
                         nothing was adopted"
                    )))
                }
            };
            if receipt.install_id != id || receipt.host != host {
                return Ok(blocked(format!(
                    "the host receipt of the earlier installation {id} names another \
                     installation or host; nothing was adopted"
                )));
            }
            if receipt.status == "pending" {
                if newest_pending
                    .as_ref()
                    .is_none_or(|(k, _)| receipt.started_at > *k)
                {
                    newest_pending = Some((receipt.started_at.clone(), id));
                }
                continue;
            }
            if chosen
                .as_ref()
                .is_none_or(|(_, c)| finished_key(&receipt) > finished_key(c))
            {
                chosen = Some((id, receipt));
            }
        }
        let Some((id, receipt)) = chosen else {
            continue;
        };
        let key = finished_key(&receipt);
        match &best {
            Some((k, _, _)) if key < *k => {}
            Some((k, from, _)) if key == *k => tie |= from.is_some(),
            _ => {
                tie = false;
                best = Some((key, Some(id), receipt));
            }
        }
    }
    if let Some((started, id)) = newest_pending {
        if best.as_ref().is_none_or(|(k, _, _)| started >= *k) {
            return Ok(blocked(format!(
                "the host receipt of the earlier installation {id} is pending; run \
                 recovery-plan with that version's binary first"
            )));
        }
    }
    if tie {
        return Ok(blocked(
            "two earlier installations finished in the same second; the baseline is \
             ambiguous and nothing was adopted"
                .into(),
        ));
    }
    Ok(match best {
        Some((_, from, r)) => ReceiptSource {
            receipt: Some(r),
            from,
            blocked: None,
        },
        None => plain(None),
    })
}

/// Read-only three-way plan over every host (REQ-04B-01/02/03). Writes nothing. A host whose
/// installed version is newer than this build is blocked (see [`plan_update_in`]).
pub fn plan_update(home: &Path, staged: &StagedPackage) -> Result<UpdatePlan> {
    plan_update_in(home, staged, false)
}

/// [`plan_update`] with the user's explicit way back (card C-67, audit N1): with
/// `allow_older`, a host whose installed version is newer than this build is planned instead
/// of blocked, and carries the `going_back` warning line.
pub fn plan_update_in(
    home: &Path,
    staged: &StagedPackage,
    allow_older: bool,
) -> Result<UpdatePlan> {
    let canonical_home = fs::canonicalize(home).map_err(|_| "home directory unavailable")?;
    let install_id = current_install_id(&canonical_home)?;
    // The one folder this plan's backups go to; a HOME that cannot take one leaves those steps out.
    let backup_root = crate::home_root::backup_root(&canonical_home);
    let mut hosts = Vec::new();
    let mut expected = Vec::new();
    let mut rollback = Vec::new();
    let mut latest_version: Option<String> = None;

    for host in HOSTS {
        // An unnamed host folder (C-79) shows the root under HOME; `preflight` blocks it.
        let root = projection_root(&canonical_home, host)
            .unwrap_or_else(|_| canonical_home.join(skills_dir(host)).join(SKILL_DIR));
        // A relocated host folder can name a path that is not UTF-8 (C-79 audit N3): that host
        // is left out with the reason; the others plan as usual.
        let root_text = root.to_string_lossy().into_owned();
        let (blocked, scan) = if root.to_str().is_some() {
            preflight(&canonical_home, host)
        } else {
            (
                Some(
                    "the skill folder path is not UTF-8 (check CLAUDE_CONFIG_DIR); this host is \
                     left out"
                        .to_string(),
                ),
                None,
            )
        };
        // #2521: the baseline may come from an earlier version folder's receipt.
        let source = if blocked.is_some() {
            ReceiptSource {
                receipt: None,
                from: None,
                blocked: None,
            }
        } else {
            resolve_host_receipt(&canonical_home, &install_id, host)?
        };
        let receipt_from = source.from;
        let receipt = source.receipt;
        // REQ-04C-04 (04-C #2000): a pending host takes no new apply until recovered; the
        // other hosts plan as usual. A baseline that cannot be chosen safely blocks the
        // same way.
        let mut going_back = None;
        let (blocked, scan) = match (&receipt, source.blocked) {
            (_, Some(reason)) => (Some(reason), None),
            (Some(r), None) if r.status == "pending" => (
                Some("host receipt is pending; run recovery-plan first".to_string()),
                None,
            ),
            // Card C-67 S1: a build never updates back over a newer installed version, unless
            // the user asks for it with `--allow-older` (audit N1).
            (Some(r), None)
                if crate::headver::is_newer(&r.package_version, crate::BUILD_VERSION) =>
            {
                if allow_older {
                    going_back = Some(format!(
                        "going back: the installed package version {} is newer than this \
                         build's {}; --allow-older plans this older build over it",
                        r.package_version,
                        crate::BUILD_VERSION
                    ));
                    (blocked, scan)
                } else {
                    (
                        Some(format!(
                            "the installed package version {} is newer than this build's {}; \
                             this build never updates back unless asked: preview again with \
                             `moai update --allow-older`",
                            r.package_version,
                            crate::BUILD_VERSION
                        )),
                        None,
                    )
                }
            }
            _ => (blocked, scan),
        };
        if receipt.is_some() && latest_version.is_none() {
            latest_version = receipt.as_ref().map(|r| r.package_version.clone());
        }
        let owned = owned_map(receipt.as_ref());
        let mut files = Vec::new();

        // SPEC-20261123-update-adopt-unowned: a file the receipt does not own whose bytes equal
        // the package's or an earlier generation's is ours, not the user's. All or nothing per
        // host: one file that matches nothing keeps the host blocked below, and nothing is
        // adopted. Only a host with no other block gets here with a scan.
        let mut adopt_files: Vec<AdoptFile> = Vec::new();
        let mut adopt_foreign = 0usize;
        let mut generations: Option<Generations> = None;
        if blocked.is_none() {
            if let Some(scan) = &scan {
                for (rel, new_bytes) in &staged.files {
                    let Some(current) = scan.files.get(rel) else {
                        continue;
                    };
                    if owned.contains_key(rel) {
                        continue;
                    }
                    let matched = if *current == sha256_hex(new_bytes) {
                        Some("package".to_string())
                    } else {
                        generations
                            .get_or_insert_with(|| earlier_generations(&canonical_home))
                            .get(rel)
                            .and_then(|by_sha| by_sha.get(current))
                            .cloned()
                    };
                    match matched {
                        Some(matched) => adopt_files.push(AdoptFile {
                            path: rel.clone(),
                            sha256: current.clone(),
                            matched,
                        }),
                        None => adopt_foreign += 1,
                    }
                }
            }
        }
        let adopt_note = if !adopt_files.is_empty() && adopt_foreign > 0 {
            let note = format!(
                "{} of {} unowned file(s) match this package or an earlier generation, but {} do \
                 not; nothing is adopted",
                adopt_files.len(),
                adopt_files.len() + adopt_foreign,
                adopt_foreign
            );
            adopt_files.clear();
            Some(note)
        } else {
            None
        };
        // REQ-19: an adoption copies the files first; with no usable backup folder nothing is
        // adopted and the host stays as it is.
        let mut backup_blocked: Vec<BackupBlocked> = Vec::new();
        let adopt_note = match (&backup_root, adopt_note) {
            (Err(why), note) if !adopt_files.is_empty() => {
                adopt_files.clear();
                backup_blocked.push(BackupBlocked {
                    step: "adopt".into(),
                    reason: why.clone(),
                });
                note.or_else(|| Some(format!("adoption left undone: {why}")))
            }
            (_, note) => note,
        };
        // The baseline of an adopted file is what is on disk: the receipt will own it.
        let mut baselines = owned.clone();
        for a in &adopt_files {
            baselines.insert(a.path.clone(), a.sha256.clone());
        }
        // SPEC-20261125-update-conflict-baseline REQ-3: an owned file whose bytes are an earlier
        // generation's copy of the same file is a file this tool wrote, not the user's edit, so it
        // is planned against its own bytes. A byte no generation has stays a conflict (REQ-4).
        if blocked.is_none() {
            if let Some(scan) = &scan {
                for (rel, new_bytes) in &staged.files {
                    let (Some(base), Some(current)) = (owned.get(rel), scan.files.get(rel)) else {
                        continue;
                    };
                    if base == current || *current == sha256_hex(new_bytes) {
                        continue;
                    }
                    let ours = generations
                        .get_or_insert_with(|| earlier_generations(&canonical_home))
                        .get(rel)
                        .is_some_and(|by_sha| by_sha.contains_key(current));
                    if ours {
                        baselines.insert(rel.clone(), current.clone());
                    }
                }
            }
        }

        // Package files vs disk, three-way per file (REQ-04B-01).
        for (rel, new_bytes) in &staged.files {
            let new_sha = sha256_hex(new_bytes);
            let baseline = baselines.get(rel).cloned();
            let current = scan.as_ref().and_then(|s| s.files.get(rel).cloned());
            let action = match decide(
                baseline.as_deref(),
                current.as_deref(),
                Some(new_sha.as_str()),
            ) {
                Decision::KeepCurrent => {
                    if current.as_deref() == Some(new_sha.as_str()) {
                        "unchanged"
                    } else {
                        // desired == baseline: the template did not change; keep the
                        // user's edit (AC-04B-03).
                        "preserved"
                    }
                }
                Decision::Apply => {
                    if current.is_none() {
                        "create"
                    } else {
                        "update"
                    }
                }
                Decision::Conflict => "conflict",
            };
            if action == "create" || action == "update" {
                expected.push(FileHash {
                    host: (*host).to_string(),
                    path: rel.clone(),
                    sha256: new_sha.clone(),
                });
                if let Some(before) = &current {
                    rollback.push(FileHash {
                        host: (*host).to_string(),
                        path: rel.clone(),
                        sha256: before.clone(),
                    });
                }
            }
            files.push(FilePlan {
                host: (*host).to_string(),
                path: rel.clone(),
                action: action.to_string(),
                baseline_sha256: baseline,
                current_sha256: current,
                new_sha256: Some(new_sha),
            });
        }

        // Disk files the package does not carry (REQ-04B-09): never deleted, reported.
        if let Some(scan) = &scan {
            for (rel, current_sha) in &scan.files {
                if staged.files.contains_key(rel) {
                    continue;
                }
                let owned_here = owned.contains_key(rel);
                // SPEC-20261207-update-output D-4: a file we applied that the new package
                // dropped and that still has the bytes the install record owns is planned as
                // `remove`: a confirmed apply moves it into the backup folder. An edited one
                // stays `remove_blocked`; a HOME without a usable backup folder blocks them all.
                let untouched = owned.get(rel) == Some(current_sha);
                if owned_here && untouched {
                    if let Err(why) = &backup_root {
                        if !backup_blocked.iter().any(|b| b.step == "remove-dropped") {
                            backup_blocked.push(BackupBlocked {
                                step: "remove-dropped".into(),
                                reason: why.clone(),
                            });
                        }
                    }
                }
                files.push(FilePlan {
                    host: (*host).to_string(),
                    path: rel.clone(),
                    action: if owned_here && untouched && backup_root.is_ok() {
                        "remove"
                    } else if owned_here {
                        "remove_blocked"
                    } else {
                        "preserved"
                    }
                    .to_string(),
                    baseline_sha256: owned.get(rel).cloned(),
                    current_sha256: Some(current_sha.clone()),
                    new_sha256: None,
                });
            }
        }

        files.sort_by(|a, b| a.path.cmp(&b.path));

        // REQ-1 (#2268, fail-closed): pre-existing content the install receipt does not
        // own means the projection root holds a foreign or previous-generation package
        // (the agent-9 repro: an old-generation SKILL.md with 12 pending RC1 creates
        // around it). The host is blocked — apply writes nothing for it. A managed
        // root (every staged file owned) keeps the normal three-way path (AC-2).
        // REQ-2: the reason names the condition ('unmanaged existing package') and the
        // safe alternatives — never an automatic overwrite.
        let unmanaged: Vec<&str> = files
            .iter()
            .filter(|f| {
                f.baseline_sha256.is_none()
                    && f.current_sha256.is_some()
                    && staged.files.contains_key(&f.path)
            })
            .map(|f| f.path.as_str())
            .collect();
        // #2483: a host blocked ONLY by the unmanaged package (clean scan, no other
        // reason, nothing owned) gets the backup-then-replace preview.
        let replace_candidate = !unmanaged.is_empty() && blocked.is_none() && owned.is_empty();
        if let (true, Err(why)) = (replace_candidate, &backup_root) {
            backup_blocked.push(BackupBlocked {
                step: "backup-replace".into(),
                reason: why.clone(),
            });
        }
        let backup_then_replace = if replace_candidate && backup_root.is_ok() {
            source_files(&root).ok().map(|source| {
                let tree = source_tree_sha256(&source);
                let hex = tree.strip_prefix("sha256:").unwrap_or(&tree);
                let token = format!("backup-replace:{host}:{}", &hex[..16]);
                BackupThenReplace {
                    source_root: root_text.clone(),
                    source_file_count: source.len(),
                    source_files: source,
                    source_tree_sha256: tree.clone(),
                    backup_root: backup_root
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    backup_layout: format!(
                        "<apply UTC>-{host}/{BACKUP_TREE} (the folder, moved as is) and \
                         <apply UTC>-{host}/{BACKUP_MANIFEST}; a second run in the same \
                         second uses <apply UTC>.2-{host} (up to .{BACKUP_NAME_TRIES}); the \
                         package is staged in <apply UTC>-{host}/{BACKUP_INCOMING} first"
                    ),
                    replace_with: ReplaceWith {
                        package_digest: staged.digest.clone(),
                        file_count: staged.files.len(),
                    },
                    apply_flag: format!("--confirm-backup-replace {token}"),
                    confirm_token: token,
                }
            })
        } else {
            None
        };
        let (preflight, blocked) = if !unmanaged.is_empty() {
            (
                "blocked".to_string(),
                Some(format!(
                    "unmanaged existing package: {} file(s) present in the projection root \
                     that install receipt {install_id} does not own ({}); \
                     safe alternatives: install to a separate location, or a \
                     user-confirmed backup-then-replace — never automatic; \
                     per-file actions below are informational only; {GO_ERA_GUIDANCE}{}",
                    unmanaged.len(),
                    unmanaged.join(", "),
                    adopt_note
                        .as_ref()
                        .map(|n| format!("; {n}"))
                        .unwrap_or_default(),
                )),
            )
        } else {
            let reason = blocked.clone();
            (
                if reason.is_some() { "blocked" } else { "ok" }.into(),
                reason,
            )
        };
        let conflict_replace = if preflight == "ok" {
            match &backup_root {
                Ok(root) => conflict_offer(host, &files, root),
                Err(why) => {
                    if !conflict_files(&files).is_empty() {
                        backup_blocked.push(BackupBlocked {
                            step: "conflict-replace".into(),
                            reason: why.clone(),
                        });
                    }
                    None
                }
            }
        } else {
            None
        };
        hosts.push(HostPlan {
            host: (*host).to_string(),
            projection_root: root_text,
            preflight,
            blocked_reason: match (&backup_then_replace, blocked) {
                (Some(b), Some(reason)) => Some(format!(
                    "{reason}; this host offers a backup-then-replace preview \
                     (backup_then_replace): confirm with {}",
                    b.apply_flag
                )),
                (_, reason) => reason,
            },
            files,
            backup_then_replace,
            adopt: (!adopt_files.is_empty()).then(|| AdoptPreview {
                files: adopt_files,
                backup_root: backup_root
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                backup_layout: format!(
                    "<apply UTC>-{host}-adopt/{ADOPT_MANIFEST} and <apply UTC>-{host}-adopt/\
                     {ADOPT_FILES}/<path> (a copy of every adopted file, taken before any \
                     receipt is written; a second run in the same second uses \
                     <apply UTC>.2-{host}-adopt)"
                ),
            }),
            conflict_replace,
            backup_blocked,
            receipt_from,
            going_back,
        });
    }

    let plan = UpdatePlan {
        schema_version: UPDATE_SCHEMA_VERSION,
        protocol_version: PROTOCOL_VERSION,
        protocol_range: ProtocolRange {
            min: PROTOCOL_VERSION,
            max: PROTOCOL_VERSION,
        },
        home: canonical_home
            .to_str()
            .ok_or("non UTF-8 home path")?
            .to_string(),
        scope: HOSTS.iter().map(|h| (*h).to_string()).collect(),
        source_version: latest_version,
        // Card C-67 S1: the HeadVer build version, the one `headver::compare` orders.
        target_version: crate::BUILD_VERSION.to_string(),
        package_digest: staged.digest.clone(),
        hosts,
        expected_file_hashes: expected,
        rollback_manifest: rollback,
        plan_digest: String::new(),
    };
    let mut core = plan.clone();
    core.plan_digest = String::new();
    let mut plan = plan;
    plan.plan_digest = crate::digest(&serde_json::to_vec(&core).map_err(|_| "encode failed")?);
    Ok(plan)
}

// --- apply --------------------------------------------------------------------------

fn validate_permission(permission: &str) -> Result<()> {
    if !crate::contract::permission_reference_ok(permission) {
        return Err("permission reference required".into());
    }
    Ok(())
}

/// One host's apply outcome.
struct HostOutcome {
    host: String,
    status: String, // applied | unchanged | conflict | blocked | failed
    files: Vec<serde_json::Value>,
    receipt_status: Option<String>,
    reload_required: String, // no | yes | unknown
    reload_basis: String,
    blocked_reason: Option<String>,
    /// #2483: the backup directory of a backup-then-replace.
    backup_dir: Option<String>,
}

/// #2522: the skill package installed with this binary. The release layout puts it beside
/// the binary's folder, `<version folder>/skills/moai` next to `<version folder>/bin/moai-cli`
/// (decisions L165), so it is found from the canonical executable path. The folder itself
/// must be a real directory; `stage_package` then applies the usual package rules.
pub fn installed_package_dir() -> Result<PathBuf> {
    let dir = installed_root()?.join("skills").join(SKILL_DIR);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => Ok(dir),
        Ok(m) if m.file_type().is_symlink() => {
            Err("the installed skill package folder is a symlink; refused".into())
        }
        _ => Err(format!(
            "no skill package installed with this binary (expected {}); install a whole version \
             with `{}`, or use update-plan and update-apply with a package folder instead",
            dir.display(),
            crate::self_package::INSTALL_COMMAND
        )),
    }
}

/// The version folder that holds `bin/moai-cli`, found from the canonical executable path.
fn installed_root() -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    let exe = fs::canonicalize(exe).map_err(|_| "binary path unavailable".to_string())?;
    exe.parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| "binary path has no parent folder".to_string())
}

/// #2721: the agent sources installed with this binary, outside the skill tree:
/// `<version folder>/agents` beside `<version folder>/skills/moai`. A real folder or nothing:
/// a symlink or a file is refused, and a release without the folder has no agents to install.
pub fn installed_agents_dir() -> Result<PathBuf> {
    let dir = installed_root()?.join(crate::agent_defs::SOURCE_DIR);
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => Ok(dir),
        Ok(m) if m.file_type().is_symlink() => {
            Err("the installed agent source folder is a symlink; refused".into())
        }
        Ok(_) => Err("the installed agent source path is not a folder; refused".into()),
        Err(_) => Err(format!(
            "no agent sources installed with this binary (expected {})",
            dir.display()
        )),
    }
}

/// The user layer `moai-cli update` installs (#2638): the skill copies, the base agents, the
/// routing section of the global instruction files and the MoAI-Style output style (#2875), all
/// from one package snapshot.
pub struct UserLayerPlan {
    pub skills: UpdatePlan,
    pub agents: crate::agent_install::Plan,
    pub routing: crate::home_routing::Plan,
    /// The MoAI-Style output style (#2875): Claude's style file and `outputStyle`.
    pub style: crate::home_style::Plan,
    /// The `moai` hard link in this build's version folder (#2791 AC-1).
    pub bin_names: crate::bin_names::Plan,
    /// The MoAI hook set installed in the project the command runs from (#2853).
    pub hooks: crate::update_hooks::Layer,
    /// #2871 I2 S3: legacy `.env.<provider>` key files under HOME and the vault import of `glm`.
    pub keys: crate::update_keys::Layer,
    /// #2871 I2 U2b: the Go generation's `~/.moai` items a `--confirm-home <token>` run retires.
    /// Not part of `plan_digest`: only its own token applies it.
    pub home: crate::update_home::Layer,
    /// The name-switch script `path/moai` that only `--confirm-switch <token>` replaces by a
    /// link to the Rust launcher beside it (SPEC-20261121-go-path-removal). Not part of
    /// `plan_digest`, like `home`.
    pub switch: switch::Layer,
    /// The git-hook retire and install (SPEC-20261121-go-path-removal), confirmed apart like
    /// the switch part.
    pub git_hooks: crate::git_hooks::update::Layer,
    /// Agent, routing and style hosts left out because their skill copy is blocked.
    pub skipped: Vec<serde_json::Value>,
    /// Things the user should know that are no skipped write: a project setting that hides the
    /// style, and the `/status` pointer after a style write
    /// (SPEC-20261122-output-style-install-checks D-6). Read only and outside every digest.
    pub notices: Vec<serde_json::Value>,
    /// One digest over the seven plan digests; the only value `--confirm` accepts.
    pub plan_digest: String,
    /// #2872 stage 2: the cleanup preview (`update_cleanup::plan`) from the same staged
    /// package, only when it archives something. Not part of `plan_digest`: only
    /// `--confirm-cleanup <confirm_token>` applies it.
    pub cleanup: Option<serde_json::Value>,
}

/// [`user_layer_plan_in`] without `--allow-older` (the unit tests' entry).
#[cfg(test)]
fn user_layer_plan(
    home: &Path,
    package: &Path,
    agents: &Path,
    staged: &StagedPackage,
) -> Result<UserLayerPlan> {
    user_layer_plan_in(home, package, agents, staged, false, None)
}

/// [`user_layer_plan`] with `allow_older` passed to [`plan_update_in`] (audit N1).
fn user_layer_plan_in(
    home: &Path,
    package: &Path,
    agents: &Path,
    staged: &StagedPackage,
    allow_older: bool,
    process_home: Option<&Path>,
) -> Result<UserLayerPlan> {
    let skills = plan_update_in(home, staged, allow_older)?;
    let skill_ok = |h: &str| {
        skills
            .hosts
            .iter()
            .any(|p| p.host == h && p.preflight != "blocked")
    };
    let mut skipped = Vec::new();
    let mut agent_hosts = Vec::new();
    for h in crate::agent_defs::HOSTS {
        if skill_ok(h) {
            agent_hosts.push(h);
        } else {
            skipped.push(json!({"part": "agents", "host": h, "reason": format!("the {h} skill copy is blocked")}));
        }
    }
    let mut routing_hosts = Vec::new();
    // A package from before #2638 carries no section source: the section is left out, named.
    let has_section = staged.files.contains_key(crate::home_routing::SOURCE);
    // A package from before C-1064 carries no language source: the language rule is left out,
    // named, and the routing plan carries no language file.
    let has_language = staged
        .files
        .contains_key(crate::home_routing::LANGUAGE_SOURCE);
    for (h, _, _) in crate::home_routing::HOSTS {
        if !has_section {
            skipped.push(json!({"part": "routing", "host": h, "reason": format!("the package has no {}", crate::home_routing::SOURCE)}));
        } else if skill_ok(h) {
            routing_hosts.push(h);
            if !has_language {
                skipped.push(json!({"part": "language", "host": h, "reason": format!("the package has no {}", crate::home_routing::LANGUAGE_SOURCE)}));
            }
        } else {
            skipped.push(json!({"part": "routing", "host": h, "reason": format!("the {h} skill copy is blocked")}));
        }
    }
    let mut style_hosts = Vec::new();
    // A package from before #2875 carries no style source: the style is left out, named.
    let has_style = staged.files.contains_key(crate::home_style::SOURCE);
    for h in crate::home_style::HOSTS {
        if !has_style {
            skipped.push(json!({"part": "style", "host": h, "reason": format!("the package has no {}", crate::home_style::SOURCE)}));
        } else if skill_ok(h) {
            style_hosts.push(h);
        } else {
            skipped.push(json!({"part": "style", "host": h, "reason": format!("the {h} skill copy is blocked")}));
        }
    }
    let agents = crate::agent_install::plan_for(home, package, agents, &agent_hosts)?;
    let routing = crate::home_routing::plan_for(home, package, &routing_hosts)?;
    let style = crate::home_style::plan_for(home, package, &style_hosts)?;
    let exe = std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
    let bin_names = crate::bin_names::plan_for(home, &exe)?;
    let cwd = std::env::current_dir().map_err(|_| "current directory unavailable".to_string())?;
    // A project value of `outputStyle` that hides ours, and the `/status` pointer after a style
    // write: notices only, read-only and outside every digest (install-checks SPEC).
    let mut notices = crate::home_style::notices(&style, &cwd);
    notices.extend(claude_folders_notice(home, &style));
    let hooks = {
        crate::progress::note_msg(crate::ui_text::Msg::UpdateHooks, &[]);
        crate::update_hooks::plan(home, &cwd, process_home)?
    };
    let keys = crate::update_keys::plan(home)?;
    let home_layer = crate::update_home::plan(home)?;
    let switch_layer = switch::plan(home)?;
    let git_hooks_layer = {
        crate::progress::note_msg(crate::ui_text::Msg::UpdateGitHooks, &[]);
        crate::git_hooks::update::plan_with_guard(home, &cwd, guard_answer(&cwd))?
    };
    // SPEC-20261126-guard-record-repoint REQ-9: one notice while the guard record is stale,
    // read-only and built after every digest, so it changes no digest and no token.
    notices.extend(repoint_notice(&cwd));
    notices.extend(guard_mode_notice(&cwd));
    // One snapshot: what the agents and the section were rendered from is the staged package.
    if agents.package_digest != staged.digest
        || routing.package_digest != staged.digest
        || style.package_digest != staged.digest
    {
        return Err("the package changed while it was read; nothing applied, preview again".into());
    }
    let plan_digest = crate::digest(
        &serde_json::to_vec(&json!([
            skills.plan_digest,
            agents.plan_digest,
            routing.plan_digest,
            bin_names.plan_digest,
            hooks.plan_digest,
            style.plan_digest,
            keys.plan_digest
        ]))
        .map_err(|_| "encode failed")?,
    );
    // A plan without archive items carries no token: no section, the preview stays as it was.
    let cleanup = crate::update_cleanup::plan(home, staged)
        .ok()
        .filter(|c| c["confirm_token"].is_string());
    Ok(UserLayerPlan {
        skills,
        agents,
        routing,
        style,
        bin_names,
        hooks,
        keys,
        home: home_layer,
        switch: switch_layer,
        git_hooks: git_hooks_layer,
        skipped,
        notices,
        plan_digest,
        cleanup,
    })
}

/// The `claude_folders` notice (SPEC-20261124-desktop-install-agents REQ-5 to REQ-9): the Claude
/// folder each part writes (the skill copy, the base agents and the output style follow
/// `CLAUDE_CONFIG_DIR` when it counts for this account; the routing rules are always the one copy
/// in `~/.claude`), and, when the variable names another folder, that Desktop reads it only after
/// a login shell export and a restart and otherwise reads `~/.claude`, with the run that targets
/// `~/.claude`. Text only: it reads the environment and writes nothing, and it is no part of any
/// digest. `None` when a folder cannot be resolved; the part plans name that problem themselves.
///
/// SPEC-20261127-update-linked-profile-display REQ-7, REQ-8: the warning is for a write that lands
/// in the folder the variable names. When every entry this update writes there (the skills,
/// agents and output-styles bases, and the `settings.json` the style plan writes) is a link into
/// the default folder, nothing lands in it and there is no warning; one entry that is a real file
/// or folder in it keeps the warning and its path.
fn claude_folders_notice(
    home: &Path,
    style_plan: &crate::home_style::Plan,
) -> Option<serde_json::Value> {
    use crate::host_home::{place, resolve, Host};
    let home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let default = home.join(Host::Claude.default_dir());
    let base = |rel: &str| place(Host::Claude, &home, rel).ok().map(|p| p.base);
    let (skills, agents, style) = (base("skills")?, base("agents")?, base("output-styles")?);
    let configured = resolve(Host::Claude, &home).ok()?;
    let same_folder = |a: &Path, b: &Path| {
        a == b
            || matches!(
                (std::fs::canonicalize(a), std::fs::canonicalize(b)),
                (Ok(x), Ok(y)) if x == y
            )
    };
    // A part writes into the named folder when its base is not the default folder, or when the
    // style plan writes a file (`settings.json`) that is not behind a link into the default one.
    let writes_in_default_only = [&skills, &agents, &style]
        .iter()
        .all(|b| same_folder(b, &default))
        && !style_plan.targets.iter().any(|t| {
            !["unchanged", "skipped", "blocked"].contains(&t.action.as_str())
                && Path::new(&t.path).starts_with(&configured)
        });
    let warning = !same_folder(&configured, &default) && !writes_in_default_only;
    let shown = |p: &Path| p.display().to_string();
    let parts = format!(
        "skills {}, agents {}, output style {} and rules {}",
        shown(&skills),
        shown(&agents),
        shown(&style),
        shown(&default)
    );
    let reason = if warning {
        format!(
            "CLAUDE_CONFIG_DIR names {c}: this update writes {parts}. Desktop reads {c} only after a login shell export of CLAUDE_CONFIG_DIR and a Desktop restart, and otherwise reads {d}. To write into {d} instead, run: env -u CLAUDE_CONFIG_DIR moai update",
            c = shown(&configured),
            d = shown(&default),
        )
    } else {
        format!(
            "this update writes {parts}; Desktop reads {}",
            shown(&default)
        )
    };
    Some(json!({
        "kind": "claude_folders",
        "part": "folders",
        "host": "claude",
        "reason": reason,
        "folders": {
            "skills": shown(&skills),
            "agents": shown(&agents),
            "style": shown(&style),
            "rules": shown(&default),
        },
        "warning": warning,
    }))
}

/// The guard answer the git-hook plan and both apply sites of `moai update` share, so the preview's
/// token is the one the apply accepts (SPEC-20261126-guard-record-repoint REQ-7, REQ-8, D-2): the
/// guard hook is offered when the guard can act in `cwd` and withheld while the record is stale,
/// in a linked worktree as in the primary one (SPEC-20261127-guard-repoint-followups REQ-5; the
/// notice of [`repoint_notice`] stays primary-only).
fn guard_answer(cwd: &Path) -> bool {
    crate::card::guard::can_act(cwd) && crate::card::guard::repoint::disagrees(cwd).is_none()
}

/// The confirmed git-hook apply of `moai update`, given the preview's guard answer, followed by
/// the guard record when it is absent: the answer carries `guard: {record, ..}` the way
/// `git-hooks-apply` does (D-9). An existing record, stale or not, is never rewritten.
fn apply_git_hooks(cwd: &Path, token: &str, now: &str) -> Result<serde_json::Value> {
    let mut answer = crate::git_hooks::update::apply_guarded(cwd, token, now, guard_answer(cwd))?;
    answer["guard"] = crate::card::guard::seed_record(cwd);
    Ok(answer)
}

/// The notice of a stale guard record in the preview (REQ-9, REQ-10): it names the record, the
/// profile branch and the command that re-points it. Text only, no part of any digest; `None`
/// when the record is current or the state cannot be read.
fn repoint_notice(cwd: &Path) -> Option<serde_json::Value> {
    let stale = crate::card::guard::repoint::stale(cwd)?;
    Some(json!({
        "kind": "guard_record_stale",
        "part": "guard",
        "host": "git",
        "reason": format!(
            "the guard record names {} but the profile's integration branch is {}: the guard hook is withheld while the record names another branch than the profile. Preview the fix with: moai card guard-repoint",
            stale.record, stale.profile_branch
        ),
    }))
}

/// The notice of a declared guard mode that is not the active one in the preview
/// (SPEC-20261213-integration-guard-modes REQ-17): it names the difference and the command that
/// applies the declaration. Text only, no part of any digest, and nothing is written.
fn guard_mode_notice(cwd: &Path) -> Option<serde_json::Value> {
    let differs = crate::card::guard::mode::pending(cwd)?;
    Some(json!({
        "kind": "guard_mode_pending",
        "part": "guard",
        "host": "git",
        "reason": format!("{differs}. Preview the change with: moai card guard-mode"),
    }))
}

/// The cleanup block of the terminal summary; empty when nothing would be archived.
fn cleanup_summary(cleanup: Option<&serde_json::Value>) -> String {
    let Some(c) = cleanup else {
        return String::new();
    };
    format!(
        "cleanup\n  archive {} · keep {} · confirm with: moai update --confirm-cleanup {}\n",
        c["counts"]["archive"],
        c["counts"]["keep"],
        c["confirm_token"].as_str().unwrap_or("")
    )
}

/// #2872 stage 2: refuse a `--confirm-cleanup` token that is not the preview's before anything
/// is written.
fn cleanup_token<'a>(layer: &UserLayerPlan, given: Option<&'a str>) -> Result<Option<&'a str>> {
    let Some(t) = given else {
        return Ok(None);
    };
    let offered = layer
        .cleanup
        .as_ref()
        .and_then(|c| c["confirm_token"].as_str());
    if offered != Some(t) {
        return Err(
            "the cleanup token differs from the preview's; nothing applied, preview again".into(),
        );
    }
    Ok(Some(t))
}

/// Whether the terminal is asked to apply the layer: only for a plan that writes and only
/// without `--confirm-cleanup` — a cleanup run without `--confirm` leaves the layer a preview,
/// so a yes there never applies it (#2872 stage 2). The same holds for `--confirm-home`
/// (#2871 U2b): a part with its own token is never applied by the terminal yes.
fn asks(cleanup: Option<&str>, home: Option<&str>, writes: bool) -> bool {
    cleanup.is_none() && home.is_none() && writes
}

/// [`asks`] for the layer question with every part's own token: a home token or a switch token
/// (C-33 S3) alone leaves the layer a preview, so the terminal yes never applies either part.
fn layer_asks(
    cleanup: Option<&str>,
    home: Option<&str>,
    switch: Option<&str>,
    git_hooks: Option<&str>,
    writes: bool,
) -> bool {
    asks(cleanup, home.or(switch).or(git_hooks), writes)
}

/// Whether a run without `--confirm` reports a confirmed part it could not do beside the parts
/// it did: the command prints that answer as it is and exits 1. A run with picked tidy items
/// keeps exit 0 for a later part's error (SPEC-20261128-home-tidy-update-step), and so does a run
/// with `--confirm`, whose answer is not a preview.
pub fn part_left_undone(out: &serde_json::Value) -> bool {
    out["mode"] == json!("preview")
        && out["tidy_result"].is_null()
        && ["switch_result", "git_hooks_result"]
            .iter()
            .any(|k| matches!(out[*k]["state"].as_str(), Some("refused" | "error")))
}

/// The `switch_result` of a switch the write check refused after the home part had run: the
/// refusal without its "nothing was written" opening, which would be false by then.
fn switch_not_made(refusal: &str) -> serde_json::Value {
    let way = refusal
        .strip_prefix("Nothing was written. ")
        .unwrap_or(refusal);
    json!({
        "state": "refused",
        "reason": format!("The switch was not made; the home part above was applied. {way}"),
    })
}

/// Archive the cleanup items (`update_cleanup::apply` re-plans and checks the token again).
fn run_cleanup(
    home: &Path,
    staged: &StagedPackage,
    token: &str,
    permission: &str,
) -> Result<serde_json::Value> {
    crate::update_cleanup::apply(home, staged, token, permission, &crate::audit::utc_now())
}

/// The keys of a result's `revert` object, in the one order the commands are safe to run: last
/// applied first (#2936 E1). The apply order is agents, routing, style, command names, hooks,
/// keys, then the confirmed cleanup, then the confirmed home part, then the confirmed switch
/// script (C-33 S3: `path/moai`, which no other part touches). The picked tidy items stand first:
/// their archive is put back before anything else. A file two layers changed
/// (such as `~/.claude/settings.json`) is only given back in this order: reverting an earlier
/// layer first is skipped as `user_changed_since_apply`. Only the commands that exist are listed. The terminal screen and
/// the JSON result both take the order from here.
pub const REVERT_ORDER: [&str; 10] = [
    "tidy",
    "git_hooks",
    "switch",
    "home",
    "cleanup",
    "keys",
    "hooks",
    "style",
    "routing",
    "agents",
];

pub fn revert_order(revert: &serde_json::Value) -> Vec<&'static str> {
    REVERT_ORDER
        .into_iter()
        .filter(|k| revert[*k].is_string())
        .collect()
}

fn cleanup_revert(r: &serde_json::Value) -> Option<String> {
    r["stamp"]
        .as_str()
        .map(|s| format!("moai cleanup-revert-plan <HOME> --stamp {s}"))
}

/// Which hosts get agents and the section after the skill apply, and which are skipped.
struct SkillGate {
    agents: Vec<String>,
    routing: Vec<String>,
    style: Vec<String>,
    skipped: Vec<serde_json::Value>,
}

/// A host whose skill copy did not land — its outcome is `failed` or `blocked`, or it is
/// missing from the skills result — gets no agents and no section: both point into that copy
/// (#2638; audit 6847256437 B1).
fn gate_on_skills(skills: &serde_json::Value, layer: &UserLayerPlan) -> SkillGate {
    let landed = |h: &str| {
        skills["hosts"].as_array().into_iter().flatten().any(|o| {
            o["host"] == json!(h) && !matches!(o["status"].as_str(), Some("failed" | "blocked"))
        })
    };
    let mut gate = SkillGate {
        agents: Vec::new(),
        routing: Vec::new(),
        style: Vec::new(),
        skipped: Vec::new(),
    };
    let reason = run_receipt::GATE_REASON;
    for h in &layer.agents.hosts {
        if landed(&h.host) {
            gate.agents.push(h.host.clone());
        } else {
            gate.skipped
                .push(json!({"part": "agents", "host": h.host, "reason": reason}));
        }
    }
    for h in &layer.routing.hosts {
        if landed(&h.host) {
            gate.routing.push(h.host.clone());
        } else {
            gate.skipped
                .push(json!({"part": "routing", "host": h.host, "reason": reason}));
        }
    }
    let mut style_hosts: Vec<&str> = layer
        .style
        .targets
        .iter()
        .map(|t| t.host.as_str())
        .collect();
    style_hosts.dedup();
    for h in style_hosts {
        if landed(h) {
            gate.style.push(h.to_string());
        } else {
            gate.skipped
                .push(json!({"part": "style", "host": h, "reason": reason}));
        }
    }
    gate
}

/// How many hosts a style plan covers (Claude has two targets).
fn count_hosts(p: &crate::home_style::Plan) -> usize {
    let mut hosts: Vec<&str> = p.targets.iter().map(|t| t.host.as_str()).collect();
    hosts.dedup();
    hosts.len()
}

/// Whether the routing plan computed at apply time differs from the confirmed one. The digests
/// are compared only when the same hosts are applied as were previewed. Both sides have one
/// name per config folder row (the previewed plan has a row per folder, and `gate_on_skills`
/// copies one name per row), so each side is counted by distinct name, never by row.
fn routing_recheck_moved(
    confirmed: &[&str],
    previewed: &crate::home_routing::Plan,
    now: &crate::home_routing::Plan,
) -> bool {
    let confirmed_hosts = confirmed
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let previewed_hosts = previewed
        .hosts
        .iter()
        .map(|h| h.host.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    confirmed_hosts == previewed_hosts && now.plan_digest != previewed.plan_digest
}

/// The routing part of a confirmed apply: plan the confirmed hosts again, refuse when the plan
/// moved since the preview, otherwise apply it. A function of its own so a test can run the
/// whole step, the re-check included, against a home that changed after the preview.
fn routing_part(
    home: &Path,
    package: &Path,
    hosts: &[&str],
    previewed: &crate::home_routing::Plan,
    permission: &str,
    replace: &[String],
) -> Result<serde_json::Value> {
    let p = crate::home_routing::plan_for(home, package, hosts)?;
    if routing_recheck_moved(hosts, previewed, &p) {
        return Ok(
            json!({"state": "refused", "reason": "the routing plan changed after the confirmed preview; nothing written"}),
        );
    }
    crate::home_routing::apply_with_replace(
        home,
        package,
        hosts,
        &crate::home_routing::Options::default(),
        &p.plan_digest,
        permission,
        replace,
    )
}

/// Whether the agents part has something to confirm: a write, or a flat-file conflict the person
/// can choose for (SPEC-20261124-update-flat-agent-ownership REQ-11).
fn agents_write_anything(p: &crate::agent_install::Plan) -> bool {
    crate::agent_install::asks_anything(p)
}

/// Whether a confirmed routing host has a rules file in conflict that no confirmed token
/// replaces: the apply leaves that file as it is.
fn routing_conflict_left(p: &crate::home_routing::Plan, hosts: &[&str], tokens: &[String]) -> bool {
    p.hosts
        .iter()
        .filter(|h| hosts.contains(&h.host.as_str()))
        .any(|h| {
            let conflicting = [&h.section, &h.flow]
                .into_iter()
                .flatten()
                .any(|f| f.action == "conflict");
            let replaced = h
                .conflict_replace
                .as_ref()
                .is_some_and(|c| tokens.contains(&c.confirm_token));
            conflicting && !replaced
        })
}

fn routing_writes_anything(p: &crate::home_routing::Plan) -> bool {
    p.hosts.iter().any(|h| {
        h.preflight == "ok"
            && (h.legacy_flow.is_some()
                || h.section
                    .as_ref()
                    .is_some_and(|s| ["create", "append", "merge"].contains(&s.action.as_str())))
    })
}

/// The file a routing row of the terminal summary names (SPEC-20261127-update-linked-profile-
/// display REQ-7). A `linked` row is the default folder's file reached through the profile's
/// link: it names that file, the one place the update writes (`section.path`); every other row,
/// with or without a section, names its own file.
fn routing_summary_file(h: &crate::home_routing::HostPlan) -> &str {
    h.section
        .as_ref()
        .filter(|s| s.action == "linked")
        .map_or(h.file.as_str(), |s| s.path.as_str())
}

/// The terminal question's text: every skill host, every agent file action and each global
/// instruction file (#2638).
pub fn layer_summary(p: &UserLayerPlan) -> String {
    let mut out = String::from("skills\n");
    out.push_str(&plan_summary(&p.skills));
    out.push_str("agents\n");
    for h in &p.agents.hosts {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &h.files {
            *counts.entry(f.action.as_str()).or_default() += 1;
        }
        let counts: Vec<String> = counts.iter().map(|(a, n)| format!("{a} {n}")).collect();
        out.push_str(&format!(
            "  {}: {} — {}\n",
            h.host,
            h.preflight,
            counts.join(", ")
        ));
    }
    out.push_str("routing section\n");
    // One line per distinct routing file (SPEC-20261205-update-conflict-visibility REQ-3, D-2):
    // a row read through a link names the default row's file (`routing_summary_file`), the rows
    // come with the default rows first, and only the first row per file speaks — a linked
    // duplicate adds no line, a linked row whose default row is absent keeps its own.
    let mut named: Vec<&str> = Vec::new();
    for h in &p.routing.hosts {
        let file = routing_summary_file(h);
        if named.contains(&file) {
            continue;
        }
        named.push(file);
        let action = h.section.as_ref().map_or("—", |s| s.action.as_str());
        out.push_str(&format!(
            "  {}: {} — {action} {file}\n",
            h.host, h.preflight
        ));
    }
    out.push_str("output style\n");
    for t in &p.style.targets {
        out.push_str(&format!(
            "  {} {}: {} {}\n",
            t.host, t.kind, t.action, t.path
        ));
    }
    out.push_str(&format!("command names\n  moai: {}\n", p.bin_names.state));
    for left in &p.bin_names.left_in_place {
        out.push_str(&format!("  left in place: {}\n", left.display()));
    }
    if let Some(earlier) = &p.bin_names.earlier_link {
        out.push_str(&earlier.summary());
    }
    out.push_str(&p.hooks.summary());
    out.push_str(&p.keys.summary());
    out.push_str(&p.home.summary());
    out.push_str(&p.switch.summary());
    out.push_str(&p.git_hooks.summary());
    // A skipped write, then a notice (no write at all), each with its own word.
    for (word, list) in [("skipped", &p.skipped), ("notice", &p.notices)] {
        for s in list {
            out.push_str(&format!(
                "  {word} {} {}: {}\n",
                s["part"].as_str().unwrap_or(""),
                s["host"].as_str().unwrap_or(""),
                s["reason"].as_str().unwrap_or("")
            ));
        }
    }
    out.push_str(&cleanup_summary(p.cleanup.as_ref()));
    out
}

/// #2522, #2638: one-line `moai-cli update` over the package installed with this binary — the
/// user layer: the skill copies, the base agents (`agent_install`), the routing section of
/// the global instruction files (`home_routing`) and the MoAI-Style output style (`home_style`,
/// #2875).
///
/// Always computes every preview from one package snapshot. Without a confirmation it
/// writes nothing and returns them with the exact confirming command. `confirm` is the
/// combined `plan_digest` (`--confirm`) — a single part's digest is refused; `ask` is the
/// terminal question, called only when no digest was given, with the summary it shows and the
/// preview value the person is asked about (#2894: the human screen draws it). A
/// confirmed run recomputes them all and compares the combined digest before any write, then
/// applies the skills, and the agents, the section and the style only for hosts whose skill
/// copy applied.
/// A backup-then-replace is never confirmed here: it keeps its explicit
/// `update-apply --confirm-backup-replace` token.
///
/// #2853: the hook layer (`update_hooks`) — the MoAI hook set already installed in the git work
/// tree the command runs from — is planned with the rest and bound into the same digest; a
/// confirmed run applies it with a revert receipt (`hooks-revert`). A hook entry the user
/// changed is a conflict and is left as it is.
///
/// #2872 stage 2: the preview carries `cleanup` (an `update_cleanup::plan`) when Go leftovers
/// can be archived. Neither `confirm` nor the terminal yes applies it; only `confirm_cleanup`
/// (`--confirm-cleanup`, the preview's `confirm_token`) does, after the layer — or alone, with
/// the layer left a preview. A token that is not the preview's is refused before any write.
///
/// #2871 I2 U2b: the preview carries `home` (an `update_home::Layer`) when the HOME holds
/// Go-generation items. Like the cleanup it has its own token: only `confirm_home`
/// (`--confirm-home`, the preview's `home.confirm_token`) moves them to the dated backup,
/// after the layer or alone. It is refused together with `confirm_cleanup`: both move items of
/// `~/.moai`, so each would leave the other's preview stale.
///
/// Card C-67 (audit N1): `allow_older` (`--allow-older`) plans this build over a newer
/// installed version instead of blocking it; each such host carries a `going_back` warning,
/// and the digest binds the choice, so the confirm needs the flag again.
///
/// SPEC-20261128-home-tidy-update-step: the preview carries `tidy` (`update_tidy::preview`) when
/// the tidy plan can archive or delete something. Only `confirm_tidy` (`--confirm-tidy`, the
/// preview's `tidy.digest`) with `tidy_pick` runs the picked items, after the layer or alone; a
/// refused pick stops the update before any write.
#[allow(clippy::too_many_arguments)]
fn update_command_core(
    home: &Path,
    confirm: Option<&str>,
    confirm_cleanup: Option<&str>,
    confirm_home: Option<&str>,
    confirm_switch: Option<&str>,
    confirm_git_hooks: Option<&str>,
    confirm_conflict_replace: &[String],
    confirm_backup_replace: &[String],
    confirm_tidy: Option<&str>,
    tidy_pick: &[String],
    allow_older: bool,
    process_home: Option<&Path>,
    ask: impl FnOnce(&str, &serde_json::Value) -> Result<bool>,
) -> Result<serde_json::Value> {
    if !confirm_conflict_replace.is_empty() && confirm.is_none() {
        return Err(
            "--confirm-conflict-replace is applied together with --confirm <plan digest>; nothing applied".into(),
        );
    }
    if !confirm_backup_replace.is_empty() && confirm.is_none() {
        return Err(
            "--confirm-backup-replace is applied together with --confirm <plan digest>; nothing applied".into(),
        );
    }
    // SPEC-20261204-update-progress-tidy REQ-1: the first progress line, before the preview
    // computation begins; one line follows per stage as it begins.
    crate::progress::note_msg(crate::ui_text::Msg::UpdateChecking, &[]);
    let tidy_pick = crate::update_tidy::pick(
        confirm_tidy,
        tidy_pick,
        confirm_cleanup.is_some() || confirm_home.is_some(),
    )?;
    const PERMISSION: &str = "moai-cli update confirmation";
    crate::progress::note_msg(crate::ui_text::Msg::UpdatePackage, &[]);
    // A binary that landed alone in its version folder lays out the package it carries first
    // (SPEC-20261207-upgrade-path-v3 REQ-2); a link at a target is refused (REQ-3).
    crate::self_package::ensure(home)?;
    let package = installed_package_dir()?;
    let agents_dir = installed_agents_dir()?;
    let staged = stage_package(&package)?;
    crate::progress::note_msg(crate::ui_text::Msg::UpdateLayer, &[]);
    let layer = user_layer_plan_in(
        home,
        &package,
        &agents_dir,
        &staged,
        allow_older,
        process_home,
    )?;
    let package_text = package
        .to_str()
        .ok_or("non UTF-8 package path")?
        .to_string();
    // The installed agents source dir, beside the package in the preview envelope so the screen
    // can name an agents conflict's new file without cutting the package string
    // (SPEC-20261205-update-conflict-visibility REQ-5, D-3).
    let agents_dir_text = agents_dir.to_string_lossy().into_owned();
    // #2540: a plan that would write nothing (every host blocked or unchanged) is shown, never
    // asked about.
    let writes = plan_writes_anything(&layer.skills)
        || agents_write_anything(&layer.agents)
        || routing_writes_anything(&layer.routing)
        || crate::home_style::writes_anything(&layer.style)
        || layer.bin_names.writes()
        || layer.hooks.writes()
        || layer.keys.writes()
        // A pending git-hooks install is work too (SPEC-20261204-git-hooks-common-folder
        // REQ-3): without it the preview said `nothing_to_apply` while the hook step waited.
        || layer.git_hooks.writes();
    // The cleanup moves files and the switch writes under the state folder: a refused HOME stops
    // here, before either token is compared and before any other part writes. A refused HOME may
    // offer no switch token at all, and the way out is the answer it needs. Beside the home token,
    // the way out, this check is left out: the cleanup then stops below with its one-at-a-time
    // message, and the switch is checked again after the home part.
    if (confirm_cleanup.is_some() || confirm_switch.is_some()) && confirm_home.is_none() {
        crate::home_write::check(home)?;
    }
    let cleanup = cleanup_token(&layer, confirm_cleanup)?;
    let home_token = crate::update_home::check_token(&layer.home, confirm_home)?;
    // The switch part: its own token, like the home part; the file it writes (`path/moai`) is no
    // item of `~/.moai`, so it combines with the cleanup and the home token.
    let switch_token = switch::check_token(&layer.switch, confirm_switch)?;
    let git_hooks_token =
        crate::git_hooks::update::check_token(&layer.git_hooks, confirm_git_hooks)?;
    if home_token.is_some() && cleanup.is_some() {
        return Err(
            "the home token and the cleanup token both move items of ~/.moai and would make each other's preview stale; confirm one at a time, nothing applied".into(),
        );
    }
    // The tidy pick is checked against a fresh plan before the first write of any part.
    if let Some(pick) = tidy_pick {
        crate::update_tidy::check(home, pick)?;
    }
    // Only a run that can still end as a preview walks the home state folder for the tidy plan.
    crate::progress::note_msg(crate::ui_text::Msg::UpdateTidyScan, &[]);
    let tidy = confirm
        .is_none()
        .then(|| crate::update_tidy::preview(home))
        .flatten();
    // The preview value: what a pipe gets as the envelope result and what the terminal question
    // shows (#2894).
    let preview = || {
        let mut out = json!({
            "mode": "preview",
            "applied": false,
            "nothing_to_apply": !writes,
            "package": package_text,
            "agents_dir": agents_dir_text,
            "plan_digest": layer.plan_digest,
            "plan": layer.skills,
            "agents": layer.agents,
            "routing": layer.routing,
            "style": layer.style,
            "bin_names": layer.bin_names.to_json(),
            "hooks": layer.hooks.to_json(),
            "skipped": layer.skipped,
            "notices": layer.notices,
        });
        // SPEC-20261204-update-progress-tidy REQ-6: a preview with nothing to apply asks for
        // no confirmation, so it carries no `confirm_with`.
        if writes {
            out["confirm_with"] = json!(format!(
                "moai update {}--confirm {}",
                if allow_older { "--allow-older " } else { "" },
                layer.plan_digest
            ));
        }
        // SPEC-20261125-update-installed-from-link: only a HOME whose execution link names a
        // version folder shows `installed_version`; it sits outside the plan and its digest.
        if let Some(v) = execution_link_version(home) {
            out["installed_version"] = json!(v);
        }
        // SPEC-20261213-fresh-home-marker REQ-7: only a HOME whose ledger registration is
        // refused over entries this version does not write shows `home_not_ready`, for the
        // installers to print; it sits outside the plan and its digest.
        let foreign = !crate::home_install::foreign_names(home).0.is_empty();
        if let Some(why) = crate::home_install::registration_blocked(home).filter(|_| foreign) {
            out["home_not_ready"] = json!(why);
        }
        // #2871 I2 S3: only a HOME with legacy key files has a `keys` part.
        if !layer.keys.rows.is_empty() {
            out["keys"] = layer.keys.to_json();
        }
        if let Some(c) = &layer.cleanup {
            out["cleanup"] = c.clone();
        }
        // #2871 I2 U2b: only a HOME with Go-generation items has a `home` part.
        if let Some(h) = layer.home.to_json() {
            out["home"] = h.clone();
        }
        // Only a HOME whose `path/moai` is a script this update knows shows a `switch` part.
        if let Some(s) = layer.switch.to_json() {
            out["switch"] = s.clone();
        }
        // SPEC-20261121-go-path-removal: only a repository with Go-generation or drifted hooks
        // shows a `git_hooks` part.
        if let Some(g) = layer.git_hooks.to_json() {
            out["git_hooks"] = g.clone();
        }
        // SPEC-20261210-v3-mcp-entries D-3: only a HOME whose `.claude.json` names a `moai`
        // server shows a read-only `go_mcp` part; it sits outside the plan and its digest.
        if let Some(g) = crate::go_mcp::update_part(home) {
            out["go_mcp"] = g;
        }
        if let Some(t) = &tidy {
            out["tidy"] = summarize_tidy_keeps(t);
        }
        out
    };
    // After a part has written, a later part's error is reported beside its result instead of
    // hiding it (audit 6847256437 note 3).
    let part = |r: Result<serde_json::Value>| {
        r.unwrap_or_else(|e| json!({"state": "error", "message": e}))
    };
    let digest = match confirm {
        Some(d) => d.to_string(),
        // A cleanup or home run without `--confirm` leaves the layer a preview: a yes at the
        // question never applies a part with its own token.
        None if layer_asks(
            cleanup.or(confirm_tidy),
            home_token,
            switch_token,
            git_hooks_token,
            writes,
        ) && ask(
            &(layer_summary(&layer) + &crate::update_tidy::summary(tidy.as_ref())),
            &preview(),
        )? =>
        {
            layer.plan_digest.clone()
        }
        None => {
            let mut out = preview();
            if let Some(t) = cleanup {
                let r = run_cleanup(home, &staged, t, PERMISSION)?;
                out["revert"] = json!({"cleanup": cleanup_revert(&r)});
                out["revert_order"] = json!(revert_order(&out["revert"]));
                out["cleanup_result"] = r;
            }
            if let Some(t) = home_token {
                let r = crate::update_home::apply(home, t, PERMISSION)?;
                out["revert"] = json!({"home": r["revert"]});
                out["revert_order"] = json!(revert_order(&out["revert"]));
                out["home_result"] = r;
            }
            // The picked tidy items run before the switch and the git hooks.
            if let Some(pick) = tidy_pick {
                let r = crate::update_tidy::apply(home, pick, PERMISSION)?;
                if let Some(command) = crate::update_tidy::revert(&r) {
                    out["revert"]["tidy"] = json!(command);
                    out["revert_order"] = json!(revert_order(&out["revert"]));
                }
                out["tidy_result"] = r;
            }
            // Once a part has run, a later part's error is reported in its own result, so the way
            // back is not lost; `part_left_undone` says which of these runs still exit 1.
            let ran = cleanup.is_some() || home_token.is_some() || tidy_pick.is_some();
            if let Some(t) = switch_token {
                match crate::home_write::check(home) {
                    // The home part is the way out of a refused HOME, so it runs unchecked. When
                    // it leaves the HOME refused, an error here would drop its result and its
                    // undo command and say that nothing was written.
                    Err(refused) if home_token.is_some() => {
                        out["switch_result"] = switch_not_made(&refused.to_string());
                    }
                    _ => {
                        let r = switch::apply(home, t, &crate::audit::utc_now());
                        let r = if ran { part(r) } else { r? };
                        out["revert"]["switch"] = r["revert"].clone();
                        out["revert_order"] = json!(revert_order(&out["revert"]));
                        out["switch_result"] = r;
                    }
                }
            }
            if let Some(t) = git_hooks_token {
                let r = std::env::current_dir()
                    .map_err(|_| "current directory unavailable".to_string())
                    .and_then(|cwd| apply_git_hooks(&cwd, t, &crate::audit::utc_now()));
                let r = if ran || switch_token.is_some() {
                    part(r)
                } else {
                    r?
                };
                out["revert"]["git_hooks"] = r["revert"].clone();
                out["revert_order"] = json!(revert_order(&out["revert"]));
                out["git_hooks_result"] = r;
            }
            return Ok(out);
        }
    };
    // The one write check of HOME before the first write of the apply: a refused HOME stops the
    // whole update here, also when `--confirm-home` comes beside `--confirm` (the clean-up step is
    // run on its own first).
    crate::home_write::check(home)?;
    // Verify the whole layer before any write.
    let fresh = user_layer_plan_in(
        home,
        &package,
        &agents_dir,
        &staged,
        allow_older,
        process_home,
    )?;
    if fresh.plan_digest != digest {
        return Err("stale or altered plan; re-preview required".into());
    }
    // Every conflict replacement token must name an offer of this plan, in any layer, before the
    // first write (SPEC-20261207-update-conflict-replace REQ-6). The skills apply takes the
    // tokens of the skill hosts; the agents and the rules part take the ones of their layers.
    let skill_offered = |t: &String| {
        fresh.skills.hosts.iter().any(|h| {
            h.conflict_replace
                .as_ref()
                .is_some_and(|c| &c.confirm_token == t)
        })
    };
    let layer_tokens: Vec<String> = confirm_conflict_replace
        .iter()
        .filter(|t| {
            layer_offers(&fresh.agents, &fresh.routing)
                .iter()
                .any(|c| &c.confirm_token == *t)
        })
        .cloned()
        .collect();
    let skill_tokens: Vec<String> = confirm_conflict_replace
        .iter()
        .filter(|t| skill_offered(t))
        .cloned()
        .collect();
    if confirm_conflict_replace
        .iter()
        .any(|t| !skill_tokens.contains(t) && !layer_tokens.contains(t))
    {
        return Err(
            "confirmation token does not match any conflict replacement in the plan; nothing written"
                .into(),
        );
    }
    // C-948: a backup-then-replace token must name an offer of this plan before the first
    // write; the skills apply does the backup and the replace for its hosts.
    let backup_tokens: Vec<String> = confirm_backup_replace
        .iter()
        .filter(|t| {
            fresh.skills.hosts.iter().any(|h| {
                h.backup_then_replace
                    .as_ref()
                    .is_some_and(|b| &b.confirm_token == *t)
            })
        })
        .cloned()
        .collect();
    if confirm_backup_replace
        .iter()
        .any(|t| !backup_tokens.contains(t))
    {
        return Err(
            "confirmation token does not match any backup-then-replace in the plan; nothing written"
                .into(),
        );
    }
    let skills = apply_update_in(
        home,
        &staged,
        &fresh.skills,
        &fresh.skills.plan_digest,
        PERMISSION,
        &backup_tokens,
        &skill_tokens,
        allow_older,
    )?;
    let gate = gate_on_skills(&skills, &fresh);
    let mut skipped = fresh.skipped.clone();
    skipped.extend(gate.skipped);
    let agent_hosts: Vec<&str> = gate.agents.iter().map(String::as_str).collect();
    let routing_hosts: Vec<&str> = gate.routing.iter().map(String::as_str).collect();
    // SPEC-20261208-star-notice REQ-4: a rules file in conflict that no confirmed token replaces
    // stays as it is and the applied result does not name it; the screen is told so it shows no
    // closing notice.
    crate::update_tux::set_left_in_place(routing_conflict_left(
        &fresh.routing,
        &routing_hosts,
        &layer_tokens,
    ));
    let style_hosts: Vec<&str> = gate.style.iter().map(String::as_str).collect();
    // From here the skills are written: every later part goes through `part`.
    let agents = part((|| {
        // Test seam: `MOAI_TEST_FAULT=update_part_agents` fails this part after the skills
        // landed (the run receipt names it as remaining). Debug builds only.
        test_fault("update_part_agents")?;
        let p = crate::agent_install::plan_for(home, &package, &agents_dir, &agent_hosts)?;
        // Same hosts as confirmed: the plan must be the confirmed one (note 2).
        if agent_hosts.len() == fresh.agents.hosts.len()
            && p.plan_digest != fresh.agents.plan_digest
        {
            return Ok(
                json!({"state": "refused", "reason": "the agents plan changed after the confirmed preview; nothing written"}),
            );
        }
        // REQ-3/7: at a terminal the person chooses for each flat agent file that is not ours;
        // anywhere else every one of them is kept.
        let chosen = if crate::update_tux::human() && crate::update_tux::can_ask() {
            let painter = crate::update_tux::view_for(crate::ui::Stream::Stderr).painter;
            crate::agent_install::choose_flat_conflicts(
                &p,
                &package,
                &agents_dir,
                &mut std::io::stdin().lock(),
                &mut std::io::stderr(),
                crate::screen_text::screen_lang(painter.lang),
            )?
        } else {
            // No terminal to ask the per-file choice on: every flat conflict is kept, and a
            // Claude Code session learns what it was not asked (a scripted `--confirm` apply
            // answers the apply itself, not this per-file question, so the hint is right here).
            if !crate::update_tux::can_ask() && !crate::agent_install::flat_conflicts(&p).is_empty()
            {
                crate::progress::declined_question_hint(
                    "the per-file keep-or-replace choice for your agent files",
                );
            }
            Vec::new()
        };
        crate::agent_install::apply_with_replace(
            home,
            &package,
            &agents_dir,
            &agent_hosts,
            &p.plan_digest,
            PERMISSION,
            &chosen,
            &layer_tokens,
        )
    })());
    let routing = part(test_fault("update_part_routing").and_then(|()| {
        routing_part(
            home,
            &package,
            &routing_hosts,
            &fresh.routing,
            PERMISSION,
            &layer_tokens,
        )
    }));
    // #2875: the style, for the same confirmed hosts whose skill copy applied.
    let style = part((|| {
        test_fault("update_part_style")?;
        let p = crate::home_style::plan_for(home, &package, &style_hosts)?;
        // The apply of an earlier part may have just changed a file: compare what is written.
        if style_hosts.len() == count_hosts(&fresh.style)
            && !crate::home_style::same_writes(&p, &fresh.style)
        {
            return Ok(
                json!({"state": "refused", "reason": "the style plan changed after the confirmed preview; nothing written"}),
            );
        }
        crate::home_style::apply_for(home, &package, &style_hosts, &p.plan_digest, PERMISSION)
    })());
    // #2791: the `moai` link is independent of the skill copies; its own plan was confirmed.
    let bin_names = part((|| {
        let exe =
            std::env::current_exe().map_err(|_| "current executable unavailable".to_string())?;
        crate::bin_names::apply_for(
            home,
            &exe,
            &fresh.bin_names.plan_digest,
            PERMISSION,
            &crate::audit::utc_now(),
        )
    })());
    // #2853: the project's hook set, independent of the skill copies; its plan was confirmed.
    let hooks = part(crate::update_hooks::apply(
        home,
        &fresh.hooks,
        &digest,
        PERMISSION,
    ));
    // #2871 I2 S3: the vault import of a legacy key file; its plan was confirmed.
    let keys = part(crate::update_keys::apply(home, &fresh.keys, PERMISSION));
    // #2540: `applied` says whether files were written, not only that the apply steps ran.
    let applied = keys["state"] == json!("applied")
        || matches!(skills["status"].as_str(), Some("applied" | "partial"))
        || agents["state"] == json!("applied")
        // A `partial` agents result wrote files only when its `written` list is not empty.
        || (agents["state"] == json!("partial")
            && agents["written"].as_array().is_some_and(|w| !w.is_empty()))
        || routing["state"] == json!("applied")
        || style["state"] == json!("applied")
        || bin_names["state"] == json!("applied")
        // The earlier command link is repointed in the same step (SPEC-20261214-install-old-bin-link).
        || bin_names["earlier_link"]["state"] == json!("repointed")
        || matches!(hooks["state"].as_str(), Some("applied" | "partial"));
    // #2872 stage 2: the confirmed cleanup, after the layer; an error is reported beside it.
    let cleanup = cleanup.map(|t| part(run_cleanup(home, &staged, t, PERMISSION)));
    // #2871 I2 U2b: the confirmed home part, after the layer; an error is reported beside it.
    let home_part = home_token.map(|t| part(crate::update_home::apply(home, t, PERMISSION)));
    // C-33 S3: the confirmed switch part, last; an error is reported beside the rest.
    let switch_part = switch_token.map(|t| part(switch::apply(home, t, &crate::audit::utc_now())));
    // SPEC-20261121-go-path-removal: the confirmed git-hook part; an error is reported beside
    // the rest, and the hooks of the project the update runs in are the ones that change.
    let git_hooks_part = git_hooks_token.map(|t| {
        part((|| {
            let cwd =
                std::env::current_dir().map_err(|_| "current directory unavailable".to_string())?;
            apply_git_hooks(&cwd, t, &crate::audit::utc_now())
        })())
    });
    // SPEC-20261128-home-tidy-update-step: the picked tidy items, after the layer parts; an
    // error is reported beside the rest.
    let tidy_part = tidy_pick.map(|p| part(crate::update_tidy::apply(home, p, PERMISSION)));
    let revert = |op: &str, r: &serde_json::Value| {
        r["receipt"]
            .as_str()
            .map(|id| format!("moai {op} <HOME> --receipt {id} --permission-reference <reference>"))
    };
    let mut out = json!({
        "mode": "applied",
        "applied": applied,
        "package": package_text,
        "plan_digest": digest,
        "result": skills,
        "agents_result": agents,
        "routing_result": routing,
        "style_result": style,
        "bin_names_result": bin_names,
        "hooks_result": hooks,
        "skipped": skipped,
        "notices": fresh.notices,
        "revert": {
            "agents": revert("agents-home-revert", &agents),
            "routing": revert("home-routing-revert", &routing),
            "style": revert("home-style-revert", &style),
            "hooks": hooks["receipt"].as_str().map(|id| format!(
                "moai hooks-revert <PROJECT> --receipt {id} --permission-reference <reference>"
            )),
            "skills": "recovery-plan / recovery-apply for a moai skill host left pending",
        },
    });
    if !fresh.keys.rows.is_empty() {
        out["revert"]["keys"] = json!(revert("keys-revert", &keys));
        out["keys_result"] = keys;
    }
    if let Some(c) = cleanup {
        out["revert"]["cleanup"] = json!(cleanup_revert(&c));
        out["cleanup_result"] = c;
    }
    if let Some(h) = home_part {
        out["revert"]["home"] = h["revert"].clone();
        out["home_result"] = h;
    }
    // SPEC-20261125-update-conflict-baseline REQ-8: a switch this run did not confirm keeps its
    // part in the result, so the screen can show the command that confirms it.
    if switch_part.is_none() {
        if let Some(s) = layer
            .switch
            .to_json()
            .filter(|s| s["apply_flag"].is_string())
        {
            out["switch"] = s.clone();
        }
    }
    if let Some(s) = switch_part {
        out["revert"]["switch"] = s["revert"].clone();
        out["switch_result"] = s;
    }
    if let Some(g) = git_hooks_part {
        out["revert"]["git_hooks"] = g["revert"].clone();
        out["git_hooks_result"] = g;
    }
    if let Some(t) = tidy_part {
        if let Some(command) = crate::update_tidy::revert(&t) {
            out["revert"]["tidy"] = json!(command);
        }
        out["tidy_result"] = t;
    }
    out["revert_order"] = json!(revert_order(&out["revert"]));
    // C-513 S7: one record of the whole run, built from the parts above, with the written skill
    // files read back; the end screen is drawn from it.
    out["run"] = run_receipt::finish(home, &out);
    Ok(out)
}

/// The preview's tidy key (SPEC-20261204-update-progress-tidy REQ-5): the archive and delete
/// candidates stay whole, the kept items are summarized per folder (their first path segment,
/// with the count and the bytes), so a big reports folder no longer lists every kept file one
/// by one.
fn summarize_tidy_keeps(t: &serde_json::Value) -> serde_json::Value {
    let mut out = t.clone();
    let Some(items) = t["items"].as_array() else {
        return out;
    };
    let mut rows: Vec<serde_json::Value> = items
        .iter()
        .filter(|i| i["action"].as_str() != Some("keep"))
        .cloned()
        .collect();
    let mut keeps: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
    for i in items
        .iter()
        .filter(|i| i["action"].as_str() == Some("keep"))
    {
        let path = i["path"].as_str().unwrap_or("");
        let folder = match path.split_once('/') {
            Some((folder, rest)) if !folder.is_empty() && !rest.is_empty() => folder,
            _ => "",
        };
        let e = keeps.entry(folder).or_default();
        e.0 += 1;
        e.1 += i["bytes"].as_u64().unwrap_or(0);
    }
    for (folder, (count, bytes)) in keeps {
        rows.push(json!({
            "action": "keep",
            "folder": folder,
            "count": count,
            "bytes": bytes,
        }));
    }
    out["items"] = json!(rows);
    out
}

/// The update command with the model stage of card C-47 (SPEC-20261118-update-model-pick): the
/// update part is `update_command_core` as it was, then an applied result gets a `models` key. On the
/// person's screen (a terminal on stdin and stderr, screens on, no confirm flag) after an
/// update that wrote files, the stage asks the tool pick and the model and
/// effort questions and saves them after a yes; in every other run `models` reports the values
/// each tool and role would use and nothing is asked. A stage problem is reported inside
/// `models` and never turns an update result into an error. `process_home` is the process's own
/// HOME as the command edge read it, or `None` (SPEC-20261124-identity-home-arg REQ-36).
pub fn update_command(
    home: &Path,
    confirm: Option<&str>,
    confirm_cleanup: Option<&str>,
    confirm_home: Option<&str>,
    allow_older: bool,
    process_home: Option<&Path>,
    ask: impl FnOnce(&str, &serde_json::Value) -> Result<bool>,
) -> Result<serde_json::Value> {
    update_command_full(
        home,
        confirm,
        confirm_cleanup,
        confirm_home,
        None,
        None,
        &[],
        &[],
        None,
        &[],
        None,
        allow_older,
        process_home,
        ask,
    )
}

/// Decides the screen language of a run that draws screens, once and before anything is written
/// (SPEC-20261225-update-screen-language REQ-1), and answers the language of its closing notice:
/// the same one. A run that prints the envelope has neither.
fn run_language(home: &Path) -> Option<&'static str> {
    if crate::update_tux::human() {
        Some(crate::update_tux::set_run_language(home))
    } else {
        crate::screen_text::clear_run_lang();
        None
    }
}

/// `moai update --confirm-go-aside <token>` (SPEC-20261207-v3-stop-and-update-aside REQ-11 to
/// REQ-13): stops the processes that run the Go `moai` first on PATH (SIGTERM once, never
/// anything else) and moves the file aside as `moai.v3-backup-<UTC>`. It runs alone: beside any
/// other confirming flag it is refused before anything is read or written (`others` says one
/// was given), and a token that is not the fresh preview's applies nothing. A plain yes at the
/// terminal question never reaches this function.
pub fn update_command_go_aside(token: &str, others: bool) -> Result<serde_json::Value> {
    if others {
        return Err(
            "--confirm-go-aside runs alone and cannot be combined with another confirming flag; nothing changed"
                .into(),
        );
    }
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    run_language(&home);
    let cwd = std::env::current_dir().map_err(|_| "current directory unavailable")?;
    let env = std::env::var("PATH").unwrap_or_default();
    let layer = go_aside::plan_for(&env, &cwd);
    go_aside::check_token(&layer, Some(token))?;
    let r = go_aside::apply(&env, &cwd, token, &crate::audit::utc_now())?;
    Ok(json!({
        "mode": "go_aside",
        "applied": r["state"] == json!("applied"),
        "go_aside_result": r,
    }))
}

/// [`update_command`] with the switch part (SPEC-20261119-update-switch-layer, ended by
/// SPEC-20261121-go-path-removal): `confirm_switch` (`--confirm-switch`, the preview's
/// `switch.confirm_token`) replaces the name-switch script `path/moai` by a link to the Rust
/// launcher after the layer or alone, and `revert_switch` (`--revert-switch <stamp>`) puts the
/// saved copy back without staging the package; it is refused beside any confirming flag,
/// before anything is read or written.
#[allow(clippy::too_many_arguments)]
pub fn update_command_switch(
    home: &Path,
    confirm: Option<&str>,
    confirm_cleanup: Option<&str>,
    confirm_home: Option<&str>,
    confirm_switch: Option<&str>,
    confirm_git_hooks: Option<&str>,
    revert_switch: Option<&str>,
    allow_older: bool,
    ask: impl FnOnce(&str, &serde_json::Value) -> Result<bool>,
) -> Result<serde_json::Value> {
    update_command_full(
        home,
        confirm,
        confirm_cleanup,
        confirm_home,
        confirm_switch,
        confirm_git_hooks,
        &[],
        &[],
        None,
        &[],
        revert_switch,
        allow_older,
        None,
        ask,
    )
}

/// [`update_command_switch`] with the conflict replacement tokens
/// (SPEC-20261125-update-conflict-baseline revision 2): `confirm_conflict_replace` carries the
/// `--confirm-conflict-replace` tokens, applied together with `confirm` only. `confirm_backup_replace`
/// carries the `--confirm-backup-replace` tokens of an unmanaged skill folder (card C-948), applied
/// together with `confirm` only. `confirm_tidy` and
/// `tidy_pick` are the tidy flags (SPEC-20261128-home-tidy-update-step).
#[allow(clippy::too_many_arguments)]
pub fn update_command_full(
    home: &Path,
    confirm: Option<&str>,
    confirm_cleanup: Option<&str>,
    confirm_home: Option<&str>,
    confirm_switch: Option<&str>,
    confirm_git_hooks: Option<&str>,
    confirm_conflict_replace: &[String],
    confirm_backup_replace: &[String],
    confirm_tidy: Option<&str>,
    tidy_pick: &[String],
    revert_switch: Option<&str>,
    allow_older: bool,
    process_home: Option<&Path>,
    ask: impl FnOnce(&str, &serde_json::Value) -> Result<bool>,
) -> Result<serde_json::Value> {
    let notice = run_language(home);
    if let Some(stamp) = revert_switch {
        if confirm.is_some()
            || confirm_cleanup.is_some()
            || confirm_home.is_some()
            || confirm_switch.is_some()
            || confirm_git_hooks.is_some()
            || !confirm_conflict_replace.is_empty()
            || !confirm_backup_replace.is_empty()
            || confirm_tidy.is_some()
            || !tidy_pick.is_empty()
        {
            return Err(
                "--revert-switch cannot be combined with a confirming flag; nothing changed".into(),
            );
        }
        let r = switch::revert(home, stamp)?;
        return Ok(json!({"mode": "revert_switch", "applied": true, "switch_result": r}));
    }
    // SPEC-20261204-auto-install-update: the user ran the update route, so the installed
    // binary's notice has said what it had to; the pending marker goes (best effort), and
    // the next run prints no line. A refused combination above changed nothing.
    clear_installed_pending(home);
    // SPEC-20261208-star-notice REQ-11: a run that draws screens takes the language of its
    // closing notice from the settings it reads anyway; a run that prints the envelope sets none.
    crate::update_tux::set_left_in_place(false);
    crate::update_tux::set_notice_language(notice);
    let scripted = confirm.is_some()
        || confirm_cleanup.is_some()
        || confirm_home.is_some()
        || confirm_switch.is_some()
        || confirm_git_hooks.is_some()
        || !confirm_conflict_replace.is_empty()
        || !confirm_backup_replace.is_empty()
        || confirm_tidy.is_some()
        || !tidy_pick.is_empty();
    let mut out = update_command_core(
        home,
        confirm,
        confirm_cleanup,
        confirm_home,
        confirm_switch,
        confirm_git_hooks,
        confirm_conflict_replace,
        confirm_backup_replace,
        confirm_tidy,
        tidy_pick,
        allow_older,
        process_home,
        ask,
    )?;
    // SPEC-20261207-v3-stop-and-update-aside REQ-10: a preview also names the Go `moai` first
    // on PATH, the pids that run it and the name it would be moved to; the preview writes
    // nothing and only `--confirm-go-aside <token>` applies the step.
    if out["mode"] == json!("preview") {
        if let Some(g) = std::env::current_dir()
            .ok()
            .and_then(|cwd| go_aside::plan(&cwd).to_json().cloned())
        {
            out["go_aside"] = g;
        }
    }
    // SPEC-20261205-plain-state-dir REQ-5: a confirmed update carries the earlier state folder
    // of the folder it runs in into `.moai`, after the apply; a preview moves nothing. A move
    // that stopped is reported beside the apply, which stays.
    if out["mode"] == json!("applied") {
        if let Err(why) = std::env::current_dir()
            .map_err(|_| "current directory unavailable".to_string())
            .and_then(|cwd| crate::ensure_project_state(&cwd))
        {
            eprintln!("{why}");
            out["project_state_result"] = json!({"state": "error", "message": why});
        }
    }
    // A preview keeps exactly the keys it had (#2872 stage 2); only an applied result is
    // extended. One preview is also extended: the one that has nothing to apply, on a person's
    // terminal with no saved model setting, because the model step still has to be reachable
    // there (SPEC-20261121-model-step-reachable).
    let nothing_to_apply =
        out["mode"] == json!("preview") && out["nothing_to_apply"] == json!(true);
    if out["mode"] != json!("applied") && !nothing_to_apply {
        return Ok(out);
    }
    let wrote = visible_change(&out);
    let models_saved = models_saved(home);
    let terminal = crate::update_tux::human() && crate::update_tux::can_ask();
    // A saved setting does not keep the step shut: every update on a terminal reaches its keep
    // question (SPEC-20261215-config-models D-4).
    let opens = model_step_opens(scripted, terminal, wrote, false);
    // The model step stays shut because there is no terminal to ask on (not a scripted run,
    // not the already-saved suppression): tell a Claude Code session what it did not get asked.
    if !scripted && !crate::update_tux::can_ask() && (wrote || !models_saved) {
        crate::progress::declined_question_hint("the model settings questions");
    }
    if nothing_to_apply && !opens {
        return Ok(out);
    }
    out["models"] = if opens {
        let stdin = std::io::stdin();
        crate::update_models::stage_from(
            home,
            &mut stdin.lock(),
            &mut std::io::stderr(),
            process_home,
        )
    } else {
        crate::update_models::report(home)
    };
    Ok(out)
}

/// Whether a finished update changed anything a person can see (SPEC-20261125-update-screen-facts
/// REQ-1): a skill file published, or an agents, routing, style, bin-names, hooks, extra-skills or
/// keys part that wrote. An update that only adopted files or moved receipt baselines changed
/// nothing visible, so it does not open the model step by itself.
pub fn visible_change(out: &serde_json::Value) -> bool {
    let state = |key: &str| out[key]["state"].as_str();
    let skill_file = out["result"]["hosts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|h| h["files"].as_array().into_iter().flatten())
        .any(|f| f["published"] == json!(true));
    skill_file
        || state("keys_result") == Some("applied")
        || state("agents_result") == Some("applied")
        || (state("agents_result") == Some("partial")
            && out["agents_result"]["written"]
                .as_array()
                .is_some_and(|w| !w.is_empty()))
        || state("routing_result") == Some("applied")
        || state("style_result") == Some("applied")
        || state("bin_names_result") == Some("applied")
        || out["bin_names_result"]["earlier_link"]["state"] == json!("repointed")
        || matches!(state("hooks_result"), Some("applied" | "partial"))
}

/// Whether the terminal model step opens after the update part: never on a scripted run
/// (`--confirm…`) or without a person's terminal; on a terminal when this run wrote files, and
/// also when no model setting is saved, so a person whose earlier run applied everything (the
/// installer's scripted `--confirm`) can still reach the questions
/// (SPEC-20261121-model-step-reachable).
pub fn model_step_opens(scripted: bool, terminal: bool, wrote: bool, models_saved: bool) -> bool {
    !scripted && terminal && (wrote || !models_saved)
}

/// Whether the user launcher settings under `home` are done for the model step: at least one
/// model setting is saved (`launcher.models` is a non-empty object) and, when the Claude Code
/// host is installed, the permission mode is answered (`launcher.role_access` is present;
/// SPEC-20261211-first-run-choices REQ-8). A file that cannot be read, or whose `models` is
/// not an object, counts as saved: a run with nothing to apply then does not force the step
/// open over it and says nothing about the damage. It reads the file and never writes it.
pub fn models_saved(home: &Path) -> bool {
    match crate::model_effort_questions::read_launcher(&crate::update_models::settings_path(home)) {
        Ok(launcher) => match launcher.get("models") {
            None => false,
            Some(serde_json::Value::Object(models)) if models.is_empty() => false,
            Some(serde_json::Value::Object(_)) => {
                !(crate::model_effort_questions::access_unanswered(&launcher)
                    && crate::update_models::installed_tools(home).contains(&"claude"))
            }
            Some(_) => true,
        },
        Err(_) => true,
    }
}

/// True when confirming `plan` would write at least one file (#2540): some host is not
/// blocked and has a `create` or `update` action. A host blocked for a backup-then-replace
/// counts as writing nothing here, since `update` never confirms that procedure.
pub fn plan_writes_anything(plan: &UpdatePlan) -> bool {
    plan.hosts.iter().any(|h| {
        h.preflight != "blocked"
            && (h.adopt.is_some()
                || baseline_moves(h).next().is_some()
                || h.files
                    .iter()
                    .any(|f| matches!(f.action.as_str(), "create" | "update" | "remove")))
    })
}

/// SPEC-20261125-update-conflict-baseline REQ-1: the files of a host that are already the
/// package's but that the receipt owns at other bytes. The confirmed update records the bytes on
/// disk as their baseline; no file byte is written.
fn baseline_moves(host: &HostPlan) -> impl Iterator<Item = &FilePlan> {
    host.files.iter().filter(|f| {
        f.action == "unchanged"
            && f.baseline_sha256.is_some()
            && f.current_sha256.is_some()
            && f.baseline_sha256 != f.current_sha256
    })
}

/// A short per-host summary of a plan for the terminal question (#2522).
pub fn plan_summary(plan: &UpdatePlan) -> String {
    let mut out = String::new();
    for h in &plan.hosts {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for f in &h.files {
            *counts.entry(f.action.as_str()).or_default() += 1;
        }
        let mut counts: Vec<String> = counts.iter().map(|(a, n)| format!("{a} {n}")).collect();
        if let Some(a) = &h.adopt {
            counts.push(format!("adopt {}", a.files.len()));
        }
        let moves = baseline_moves(h).count();
        if moves > 0 {
            counts.push(format!("baseline {moves}"));
        }
        out.push_str(&format!(
            "  {}: {} — {}{}\n",
            h.host,
            h.preflight,
            counts.join(", "),
            h.blocked_reason
                .as_ref()
                .map(|r| format!(" ({r})"))
                .unwrap_or_default()
        ));
        if let Some(w) = &h.going_back {
            out.push_str(&format!("  warning: {}: {w}\n", h.host));
        }
    }
    out
}

/// Applies the plan host by host (REQ-04B-03..06). Refuses anything but a freshly
/// recomputed identical digest before touching a single file. `confirm_backup_replace`
/// carries the tokens of the hosts whose backup-then-replace the user confirmed
/// (#2483); a token the plan did not offer is refused before any write.
pub fn apply_update(
    home: &Path,
    staged: &StagedPackage,
    plan: &UpdatePlan,
    plan_digest: &str,
    permission_reference: &str,
    confirm_backup_replace: &[String],
) -> Result<serde_json::Value> {
    apply_update_in(
        home,
        staged,
        plan,
        plan_digest,
        permission_reference,
        confirm_backup_replace,
        &[],
        false,
    )
}

/// [`apply_update`] recomputing the plan with `allow_older` (audit N1): only `moai update
/// --allow-older` passes it, so `update-apply` never goes back to an older build.
/// `confirm_conflict_replace` carries the `--confirm-conflict-replace` tokens
/// (SPEC-20261125-update-conflict-baseline revision 2): a host whose offer token is in it gets
/// its conflicting files copied to a backup folder and then replaced; a token the plan did not
/// offer is refused before any write.
#[allow(clippy::too_many_arguments)]
fn apply_update_in(
    home: &Path,
    staged: &StagedPackage,
    plan: &UpdatePlan,
    plan_digest: &str,
    permission_reference: &str,
    confirm_backup_replace: &[String],
    confirm_conflict_replace: &[String],
    allow_older: bool,
) -> Result<serde_json::Value> {
    validate_permission(permission_reference)?;
    // The one write check of HOME: the update stops as a whole here, before it writes under HOME
    // or in the Claude settings folder.
    crate::home_write::check(home)?;
    let fresh = plan_update_in(home, staged, allow_older)?;
    // The whole plan BODY must equal a fresh recompute (a tampered body with a stolen
    // digest field is still refused), and the caller's digest must bind both.
    if plan.schema_version != UPDATE_SCHEMA_VERSION
        || plan.protocol_version != PROTOCOL_VERSION
        || *plan != fresh
        || fresh.plan_digest != plan_digest
        || plan.plan_digest != plan_digest
    {
        return Err("stale or altered plan; re-preview required".into());
    }
    for token in confirm_backup_replace {
        let offered = fresh.hosts.iter().any(|h| {
            h.backup_then_replace
                .as_ref()
                .is_some_and(|b| &b.confirm_token == token)
        });
        if !offered {
            return Err(
                "confirmation token does not match any backup-then-replace in the plan; nothing written"
                    .into(),
            );
        }
    }
    for token in confirm_conflict_replace {
        let offered = fresh.hosts.iter().any(|h| {
            h.conflict_replace
                .as_ref()
                .is_some_and(|c| &c.confirm_token == token)
        });
        if !offered {
            return Err(
                "confirmation token does not match any conflict replacement in the plan; nothing written"
                    .into(),
            );
        }
    }
    let canonical_home = fs::canonicalize(home).map_err(|_| "home directory unavailable")?;
    // #2696 C4b2: the first install into a HOME with no MoAI state makes `~/.moai` and its
    // marker before anything else is written there.
    crate::home_root::adopt_new(&canonical_home, "update-apply")?;
    let install_id = current_install_id(&canonical_home)?;

    let mut outcomes: Vec<HostOutcome> = Vec::new();
    // SPEC-20261125-update-screen-facts REQ-4: the files each host adopted, kept beside its outcome.
    let mut adopted_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut published_anywhere = false;
    let mut any_failed = false;
    let mut any_conflict_only = false;

    for host_plan in &fresh.hosts {
        let host = host_plan.host.as_str();
        if host_plan.preflight == "blocked" {
            if let Some(btr) = host_plan
                .backup_then_replace
                .as_ref()
                .filter(|b| confirm_backup_replace.iter().any(|t| t == &b.confirm_token))
            {
                // #2483: the user confirmed this host's backup-then-replace.
                let o = backup_then_replace(
                    &canonical_home,
                    &install_id,
                    host,
                    staged,
                    &fresh,
                    plan_digest,
                    btr,
                )?;
                any_failed |= o.status == "failed";
                published_anywhere |= o.status == "replaced";
                outcomes.push(o);
                continue;
            }
            // REQ-04B-02: a blocked host is never written; the others go on.
            outcomes.push(HostOutcome {
                host: host.to_string(),
                status: "blocked".into(),
                files: Vec::new(),
                receipt_status: None,
                reload_required: "no".into(),
                reload_basis: "no files written".into(),
                blocked_reason: host_plan.blocked_reason.clone(),
                backup_dir: None,
            });
            continue;
        }

        let root = projection_root(&canonical_home, host)?;
        // Revision 2 (REQ-11): with this host's replacement token, every conflicting file is
        // copied into a backup folder first and then planned as an update of the bytes it has; a
        // failed copy starts nothing for the host. Without the token the files stay conflicts.
        let mut host_files: Vec<FilePlan> = host_plan.files.clone();
        let mut conflict_backup_dir: Option<String> = None;
        if let Some(offer) = host_plan.conflict_replace.as_ref().filter(|c| {
            confirm_conflict_replace
                .iter()
                .any(|t| t == &c.confirm_token)
        }) {
            let named: Vec<AdoptFile> = offer
                .files
                .iter()
                .map(|f| AdoptFile {
                    path: f.path.clone(),
                    sha256: f.current_sha256.clone(),
                    matched: "conflict".into(),
                })
                .collect();
            match adopt_backup(
                &canonical_home,
                host,
                &root,
                &named,
                "conflict",
                plan_digest,
            ) {
                Ok(dir) => {
                    conflict_backup_dir = Some(dir.to_string_lossy().into_owned());
                    for f in host_files
                        .iter_mut()
                        .filter(|f| f.action == "conflict")
                        .filter(|f| offer.files.iter().any(|c| c.path == f.path))
                    {
                        f.action = "update".into();
                    }
                }
                Err(e) => {
                    any_failed = true;
                    outcomes.push(HostOutcome {
                        host: host.to_string(),
                        status: "failed".into(),
                        files: Vec::new(),
                        receipt_status: None,
                        reload_required: "no".into(),
                        reload_basis: format!("conflict backup failed; host not started: {e}"),
                        blocked_reason: None,
                        backup_dir: None,
                    });
                    continue;
                }
            }
        }
        let writes: Vec<&FilePlan> = host_files
            .iter()
            .filter(|f| f.action == "create" || f.action == "update")
            .collect();
        let conflict_only = host_files.iter().any(|f| f.action == "conflict");

        let moves: Vec<&FilePlan> = baseline_moves(host_plan).collect();
        // SPEC-20261207-update-output D-4: the files the new package dropped, moved into the
        // backup folder after the writes.
        let removes: Vec<&FilePlan> = host_files.iter().filter(|f| f.action == "remove").collect();
        if writes.is_empty() && host_plan.adopt.is_none() && moves.is_empty() && removes.is_empty()
        {
            // Nothing to write: report, never touch (REQ-04B-07 rerun; conflicts keep
            // the user bytes, REQ-04B-09).
            let status = if conflict_only {
                "conflict"
            } else {
                "unchanged"
            };
            any_conflict_only |= conflict_only;
            let files = host_plan
                .files
                .iter()
                .map(|f| file_result(f, false, None))
                .collect();
            // SPEC-20261125-update-installed-from-link REQ-4: no file moves, but the receipt keeps
            // the version of the build that checked the host.
            let recorded = record_version_only(
                home,
                &canonical_home,
                &install_id,
                host,
                &fresh.target_version,
                plan_digest,
                &staged.digest,
            )?;
            outcomes.push(HostOutcome {
                host: host.to_string(),
                status: status.into(),
                files,
                receipt_status: recorded,
                reload_required: "no".into(),
                reload_basis: "no files written".into(),
                blocked_reason: None,
                backup_dir: None,
            });
            continue;
        }

        // SPEC-20261123-update-adopt-unowned REQ-5: the adopted files are copied into a backup
        // folder BEFORE any receipt is written; a failure starts nothing for this host.
        let mut adopt_backup_dir: Option<String> = None;
        if let Some(adopt) = &host_plan.adopt {
            match adopt_backup(
                &canonical_home,
                host,
                &root,
                &adopt.files,
                "adopt",
                plan_digest,
            ) {
                Ok(dir) => adopt_backup_dir = Some(dir.to_string_lossy().into_owned()),
                Err(e) => {
                    any_failed = true;
                    outcomes.push(HostOutcome {
                        host: host.to_string(),
                        status: "failed".into(),
                        files: Vec::new(),
                        receipt_status: None,
                        reload_required: "no".into(),
                        reload_basis: format!("adoption backup failed; host not started: {e}"),
                        blocked_reason: None,
                        backup_dir: None,
                    });
                    continue;
                }
            }
        }

        // REQ-04C-03 (#2089): known-good copies of every overwritten file, BEFORE the
        // transaction starts; a copy failure starts nothing for this host.
        if let Err(e) = known_good_copies(&canonical_home, &install_id, host, &root, &writes) {
            any_failed = true;
            outcomes.push(HostOutcome {
                host: host.to_string(),
                status: "failed".into(),
                files: Vec::new(),
                receipt_status: None,
                reload_required: "no".into(),
                reload_basis: format!("known-good copy failed; host not started: {e}"),
                blocked_reason: None,
                backup_dir: None,
            });
            continue;
        }

        // Transaction start: pending receipt BEFORE the first file write (REQ-04B-04a),
        // carrying the pre-apply ownership manifest.
        // Creates the receipt directory (refusing a symlinked component) before any write.
        host_receipt_path(&canonical_home, &install_id, host, true)?;
        // #2521: the same baseline the plan used (an earlier version folder's receipt is
        // read, never written; the new receipt goes under this installation's id).
        let previous = resolve_host_receipt(&canonical_home, &install_id, host)?.receipt;
        let pre_owned = owned_map(previous.as_ref());
        // SPEC-20261126-keep-restore-backup REQ-5, REQ-6: only this installation's own committed
        // receipt hands its backup on, never `previous`, which may be another installation's. It
        // is read here because the pending save below overwrites it.
        let kept_backup = load_host_receipt(&host_receipt_path(
            &canonical_home,
            &install_id,
            host,
            false,
        )?)?
        .filter(|r| r.status == "committed")
        .and_then(|r| r.backup);
        let top_skills_existed = fs::symlink_metadata(skills_parent(home, host)?).is_ok();
        let mut receipt = HostReceipt {
            schema_version: crate::install::RECEIPT_SCHEMA_VERSION,
            install_id: install_id.clone(),
            host: host.to_string(),
            operation: "update.apply".into(),
            plan_digest: plan_digest.to_string(),
            package_digest: staged.digest.clone(),
            package_version: fresh.target_version.clone(),
            build_commit: crate::build_commit::BUILD_COMMIT.map(str::to_string),
            version_before: previous.as_ref().map(|p| p.package_version.clone()),
            top_skills_existed_before: top_skills_existed,
            status: "pending".into(),
            started_at: now_rfc3339(),
            finished_at: None,
            entries: writes
                .iter()
                .map(|f| HostReceiptEntry {
                    path: f.path.clone(),
                    action: f.action.clone(),
                    before_sha256: f.current_sha256.clone(),
                    after_sha256: f.new_sha256.clone(),
                    published: false,
                    error: None,
                })
                .collect(),
            owned: owned_vec(host, &pre_owned),
            backup: None,
        };
        save_host_receipt(&canonical_home, &install_id, &receipt)?;

        // (b) per file: 01-B engine (unique temp + fsync + rename / exclusive create),
        // each re-verifying the target right before publish and fsyncing its directory.
        let mut owned_now = pre_owned.clone();
        // REQ-6: the adopted files are owned from the commit on, at the bytes the plan saw.
        if let Some(adopt) = &host_plan.adopt {
            for a in &adopt.files {
                owned_now.insert(a.path.clone(), a.sha256.clone());
            }
        }
        // REQ-1: a file that is already the package's is owned at the bytes it has.
        for m in &moves {
            if let Some(sha) = &m.current_sha256 {
                owned_now.insert(m.path.clone(), sha.clone());
            }
        }
        let mut host_published = 0usize;
        let mut failed: Option<String> = None;
        for (idx, w) in writes.iter().enumerate() {
            let target = root.join(&w.path);
            let new_bytes = staged
                .files
                .get(&w.path)
                .ok_or_else(|| "package file disappeared".to_string())?;
            // Re-verify the current bytes still match the plan (REQ-04B-03); an
            // unreadable target is THIS host's failure, not a global error.
            let before = match read_opt(&target) {
                Ok(b) => b,
                Err(e) => {
                    failed = Some(e);
                    receipt.entries[idx].error = failed.clone();
                    break;
                }
            };
            let before_sha = before.as_deref().map(sha256_hex);
            if before_sha != w.current_sha256 {
                failed = Some("target changed during apply; temporary file discarded".into());
                receipt.entries[idx].error = failed.clone();
                break;
            }
            let result = if w.action == "create" {
                publish_exclusive(&target, new_bytes)
            } else {
                publish_replace(&target, before.as_deref(), new_bytes)
            };
            match result {
                Ok(()) => {
                    let written = read_opt(&target)?;
                    let written_sha = written.as_deref().map(sha256_hex);
                    if written_sha.as_deref() != w.new_sha256.as_deref() {
                        failed = Some("published bytes do not match the plan".into());
                        receipt.entries[idx].error = failed.clone();
                        break;
                    }
                    receipt.entries[idx].published = true;
                    owned_now.insert(w.path.clone(), written_sha.expect("sha of a written file"));
                    host_published += 1;
                }
                Err(e) => {
                    failed = Some(e);
                    receipt.entries[idx].error = failed.clone();
                    break;
                }
            }
        }
        published_anywhere |= host_published > 0;

        if let Some(_err) = failed {
            // REQ-04B-05: keep the receipt pending WITH THE PRE-APPLY OWNERSHIP
            // manifest, report failed, never roll back another host (04-C recovers).
            any_failed = true;
            receipt.finished_at = Some(now_rfc3339());
            save_host_receipt(&canonical_home, &install_id, &receipt)?;
            let files = writes
                .iter()
                .zip(&receipt.entries)
                .map(|(f, e)| file_result_with(f, e))
                .collect();
            outcomes.push(HostOutcome {
                host: host.to_string(),
                status: "failed".into(),
                files,
                receipt_status: Some("pending".into()),
                reload_required: "unknown".into(),
                reload_basis: "apply failed mid-transaction; host state is pending (04-C recovery)"
                    .into(),
                blocked_reason: None,
                backup_dir: None,
            });
            continue;
        }

        // (c) every touched directory was fsynced by publish_replace/publish_exclusive;
        // (d) full re-verification, then committed (ownership manifest moves forward).
        for w in &writes {
            let target = root.join(&w.path);
            let written = read_opt(&target)?;
            if written.as_deref().map(sha256_hex).as_deref() != w.new_sha256.as_deref() {
                return Err("published bytes do not match the plan".into());
            }
        }
        // REQ-7: an adopted file that no write touched must still be the bytes the plan saw.
        if let Some(adopt) = &host_plan.adopt {
            for a in &adopt.files {
                if writes.iter().any(|w| w.path == a.path) {
                    continue;
                }
                let now = read_opt(&root.join(&a.path))?.map(|b| sha256_hex(&b));
                if now.as_deref() != Some(a.sha256.as_str()) {
                    return Err("an adopted file changed during apply; run recovery-plan".into());
                }
            }
        }
        // REQ-1: a file whose baseline moves must still be the bytes the plan saw, or the receipt
        // would own bytes that are not there.
        for m in &moves {
            let now = read_opt(&root.join(&m.path))?.map(|b| sha256_hex(&b));
            if now != m.current_sha256 {
                return Err("a file changed during apply; run recovery-plan".into());
            }
        }
        // SPEC-20261207-update-output REQ-5, REQ-8: the dropped files move into the backup
        // folder; a file that changed or a backup folder that cannot be used leaves it in place.
        let moved = if removes.is_empty() {
            DroppedMove::default()
        } else {
            move_dropped(&canonical_home, host, &root, &removes, plan_digest)
        };
        for path in &moved.moved {
            owned_now.remove(path);
        }
        published_anywhere |= !moved.moved.is_empty();
        // SPEC-20261126-keep-restore-backup REQ-1, REQ-2: the restore offer stays. Recovery
        // restores only when every file under the root has an entry with its bytes, so each owned
        // path this apply did not write gets one after the writes. Only the commit save carries
        // this; a failed apply keeps the pending receipt without it (REQ-7).
        if let Some(backup) = kept_backup {
            for (path, sha) in &owned_now {
                if writes.iter().any(|w| &w.path == path) {
                    continue;
                }
                receipt.entries.push(HostReceiptEntry {
                    path: path.clone(),
                    action: "unchanged".into(),
                    before_sha256: Some(sha.clone()),
                    after_sha256: Some(sha.clone()),
                    published: false,
                    error: None,
                });
            }
            receipt.backup = Some(backup);
        }
        receipt.owned = owned_vec(host, &owned_now);
        receipt.status = "committed".into();
        receipt.finished_at = Some(now_rfc3339());
        save_host_receipt(&canonical_home, &install_id, &receipt)?;
        published_anywhere |= host_plan.adopt.is_some();
        if let Some(a) = &host_plan.adopt {
            adopted_counts.insert(host.to_string(), a.files.len());
        }

        let (reload, basis) = reload_state(host, top_skills_existed, host_published > 0);
        let mut all: Vec<serde_json::Value> = writes
            .iter()
            .zip(&receipt.entries)
            .map(|(f, e)| file_result_with(f, e))
            .collect();
        for f in host_files
            .iter()
            .filter(|f| f.action != "create" && f.action != "update")
        {
            if f.action != "remove" {
                all.push(file_result(f, false, None));
            } else if moved.moved.contains(&f.path) {
                all.push(file_result(f, true, None));
            } else {
                // Left in place: reported as the blocked removal it is, with the reason.
                let mut left = f.clone();
                left.action = "remove_blocked".into();
                let why = moved
                    .left
                    .iter()
                    .find(|(p, _)| p == &f.path)
                    .map(|(_, why)| why.clone());
                all.push(file_result(&left, false, why));
            }
        }
        // A host whose receipt alone moved (REQ-1) wrote no file: it is unchanged, or a conflict
        // when files of it are in conflict.
        let wrote = host_published > 0 || host_plan.adopt.is_some() || !moved.moved.is_empty();
        any_conflict_only |= !wrote && conflict_only;
        outcomes.push(HostOutcome {
            host: host.to_string(),
            status: if wrote {
                "applied"
            } else if conflict_only {
                "conflict"
            } else {
                "unchanged"
            }
            .into(),
            files: all,
            receipt_status: Some("committed".into()),
            reload_required: reload.into(),
            reload_basis: basis,
            blocked_reason: None,
            backup_dir: conflict_backup_dir
                .or(adopt_backup_dir)
                .or(moved.backup_dir),
        });
    }

    let overall = if any_failed {
        "partial"
    } else if !outcomes.is_empty() && outcomes.iter().all(|o| o.status == "blocked") {
        "blocked"
    } else if published_anywhere {
        "applied"
    } else if any_conflict_only {
        "conflict"
    } else {
        "unchanged"
    };
    Ok(json!({
        "status": overall,
        "plan_digest": plan_digest,
        "package_digest": staged.digest,
        "package_version": fresh.target_version,
        "hosts": outcomes
            .iter()
            .map(|o| {
                let mut v = host_outcome_json(o);
                if let Some(n) = adopted_counts.get(&o.host) {
                    v["adopted"] = json!(n);
                }
                v
            })
            .collect::<Vec<_>>(),
        "host_loaded": false,
        "execution_verified": "not_run",
        "reload_note": "host loading is not measured here (08-C owns the live check)",
        "writes": false,
    }))
}

/// UTC `YYYYMMDDTHHMMSSZ` for backup directory names. Test seam (#2505): debug builds take
/// an alphanumeric `MOAI_TEST_BACKUP_STAMP` instead, so same-second runs reproduce.
pub(crate) fn compact_stamp() -> String {
    #[cfg(debug_assertions)]
    if let Ok(s) = std::env::var("MOAI_TEST_BACKUP_STAMP") {
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return s;
        }
    }
    now_rfc3339().replace(['-', ':'], "")
}

/// Backup folder names tried for one stamp (#2505): `<stamp>-<host>`, then `<stamp>.2-<host>`
/// through `<stamp>.16-<host>`. The `-<host>` suffix stays last so a listing still groups by
/// host.
pub(crate) const BACKUP_NAME_TRIES: usize = 16;

/// Creates the first free backup folder name for `stamp` and `host` (exclusive create, so two
/// runs never share one). A taken name moves on to the next; any other error, or all names
/// taken, stops before anything moved and says why.
pub(crate) fn create_backup_dir(backups: &Path, stamp: &str, host: &str) -> Result<PathBuf> {
    for n in 1..=BACKUP_NAME_TRIES {
        let name = if n == 1 {
            format!("{stamp}-{host}")
        } else {
            format!("{stamp}.{n}-{host}")
        };
        let dir = backups.join(name);
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "creating the backup folder {} failed ({e}); nothing moved",
                    dir.display()
                ))
            }
        }
    }
    Err(format!(
        "all {BACKUP_NAME_TRIES} backup folder names for this second ({stamp}-{host}, \
         {stamp}.2-{host} … {stamp}.{BACKUP_NAME_TRIES}-{host}) already exist under {}; \
         nothing moved — retry in a second",
        backups.display()
    ))
}

/// SPEC-20261123-update-adopt-unowned REQ-5, REQ-7: copies every adopted file and a manifest
/// into a new `<stamp>-<host>-adopt` folder under the HOME's `backups`, and returns it. Each
/// file is read again first and must still have the sha256 the plan saw; nothing is written
/// before that holds. The skill folder is only read. A failure after the folder was made leaves
/// it as it is (it holds copies, nothing else) and the host starts nothing.
///
/// Revision 2 of SPEC-20261125-update-conflict-baseline takes the same copy (`kind` `conflict`,
/// folder `<stamp>-<host>-conflict`) of the files a confirmed replacement overwrites.
pub(crate) fn adopt_backup(
    home: &Path,
    host: &str,
    root: &Path,
    adopted: &[AdoptFile],
    kind: &str,
    plan_digest: &str,
) -> Result<PathBuf> {
    let mut copies: Vec<(String, Vec<u8>, u32)> = Vec::new();
    for a in adopted {
        if !relative_ok(&a.path) {
            return Err("an adopted path is not a plain relative path".into());
        }
        let target = root.join(&a.path);
        let meta = fs::symlink_metadata(&target)
            .map_err(|_| "an adopted file is missing; nothing written".to_string())?;
        if !meta.is_file() {
            return Err("an adopted file is not a regular file; nothing written".into());
        }
        let bytes = read_opt(&target)?
            .ok_or_else(|| "an adopted file is missing; nothing written".to_string())?;
        if sha256_hex(&bytes) != a.sha256 {
            return Err("an adopted file changed since the plan; nothing written".into());
        }
        copies.push((a.path.clone(), bytes, file_mode(&meta)));
    }
    // The skill conflicts (`conflict`) and the agents and rules layers (`agents-conflict`,
    // `routing-conflict`) share one fault point.
    if kind.ends_with("conflict") {
        test_fault("conflict_backup_copy")?;
    }
    let backups = crate::home_root::backup_root(home)?;
    refuse_backup_roots(home, &backups)?;
    fs::create_dir_all(&backups).map_err(|_| "backup directory unavailable")?;
    refuse_state_symlinks(&backups, "backup")?;
    let dir = create_backup_dir(&backups, &compact_stamp(), &format!("{host}-{kind}"))?;
    let files: Vec<serde_json::Value> = adopted
        .iter()
        .zip(&copies)
        .map(|(a, (_, _, mode))| {
            json!({"path": a.path, "sha256": a.sha256, "matched": a.matched, "mode": mode})
        })
        .collect();
    let manifest = json!({
        "schema_version": 1,
        "kind": kind,
        "host": host,
        "source_root": root.to_string_lossy(),
        "plan_digest": plan_digest,
        "created_at": now_rfc3339(),
        "files": files,
    });
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|_| "manifest encode failed".to_string())?;
    publish_exclusive(&dir.join(ADOPT_MANIFEST), &manifest_bytes)?;
    for (rel, bytes, _) in &copies {
        let copy = dir.join(ADOPT_FILES).join(rel);
        publish_exclusive(&copy, bytes)?;
        if read_opt(&copy)?.map(|b| sha256_hex(&b)) != Some(sha256_hex(bytes)) {
            return Err("an adoption backup copy does not match its source".into());
        }
    }
    Ok(dir)
}

/// What a confirmed apply did with the files the new package dropped
/// (SPEC-20261207-update-output D-4).
#[derive(Default)]
struct DroppedMove {
    /// The paths moved into the backup folder: no longer on disk and no longer owned.
    moved: Vec<String>,
    /// The paths left in place, each with why.
    left: Vec<(String, String)>,
    /// The backup folder the moved files were copied into.
    backup_dir: Option<String>,
}

/// SPEC-20261207-update-output REQ-5, REQ-6, REQ-8: moves each `remove` file of a host into a new
/// `<stamp>-<host>-remove` folder under the HOME's `backups` (the copy and manifest of
/// `adopt_backup`, each copy read back), and only then takes it off the skill folder. A file that
/// is not a plain file, or whose bytes are not the plan's, stays where it is and is named in
/// `left`; a backup folder that cannot be used leaves every file in place. Nothing is deleted
/// without its verified copy, and an emptied folder inside the skill folder goes with its last
/// file.
fn move_dropped(
    home: &Path,
    host: &str,
    root: &Path,
    files: &[&FilePlan],
    plan_digest: &str,
) -> DroppedMove {
    let mut out = DroppedMove::default();
    let mut ready: Vec<AdoptFile> = Vec::new();
    for f in files {
        let target = root.join(&f.path);
        let plain =
            relative_ok(&f.path) && fs::symlink_metadata(&target).is_ok_and(|m| m.is_file());
        let bytes = if plain {
            read_opt(&target).ok().flatten()
        } else {
            None
        };
        match (bytes, &f.current_sha256) {
            (Some(b), Some(want)) if &sha256_hex(&b) == want => ready.push(AdoptFile {
                path: f.path.clone(),
                sha256: want.clone(),
                matched: "remove".into(),
            }),
            _ => out.left.push((
                f.path.clone(),
                "the file is not the one the plan saw; left in place".into(),
            )),
        }
    }
    if ready.is_empty() {
        return out;
    }
    let dir = match adopt_backup(home, host, root, &ready, "remove", plan_digest) {
        Ok(dir) => dir,
        Err(why) => {
            for a in ready {
                out.left
                    .push((a.path, format!("no backup folder: {why}; left in place")));
            }
            return out;
        }
    };
    out.backup_dir = Some(dir.to_string_lossy().into_owned());
    for a in ready {
        let target = root.join(&a.path);
        // Read again right before the file goes: it must still be the copied bytes.
        let same = read_opt(&target)
            .ok()
            .flatten()
            .is_some_and(|b| sha256_hex(&b) == a.sha256);
        if !same {
            out.left.push((
                a.path,
                "the file changed after its backup; left in place".into(),
            ));
            continue;
        }
        if let Err(e) = fs::remove_file(&target) {
            out.left.push((a.path, format!("could not be moved: {e}")));
            continue;
        }
        // A folder the move emptied goes too, never the skill folder itself.
        let mut parent = target.parent().map(Path::to_path_buf);
        while let Some(p) = parent {
            if p == root || !p.starts_with(root) || fs::remove_dir(&p).is_err() {
                break;
            }
            parent = p.parent().map(Path::to_path_buf);
        }
        out.moved.push(a.path);
    }
    out
}

/// #2483: one confirmed backup-then-replace. Order: fresh scan equal to the preview →
/// exclusive backup directory → `MANIFEST.json` → pending receipt (carrying `backup`) →
/// move the original folder into the backup (same-filesystem rename) → verify the moved
/// tree against the manifest → create the package files → verify → committed. Before the
/// move nothing in the projection changed; after it the original sits intact in the
/// backup — so at every point the original or the backup is whole, and a failure after
/// the pending receipt reads as `pending` in `recovery-plan`.
fn backup_then_replace(
    home: &Path,
    install_id: &str,
    host: &str,
    staged: &StagedPackage,
    plan: &UpdatePlan,
    plan_digest: &str,
    btr: &BackupThenReplace,
) -> Result<HostOutcome> {
    let mut receipt: Option<HostReceipt> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let run = run_backup_then_replace(
        home,
        install_id,
        host,
        staged,
        plan,
        plan_digest,
        btr,
        &mut receipt,
        &mut backup_dir,
    );
    let dir_text = backup_dir
        .as_ref()
        .map(|d| d.to_string_lossy().into_owned());
    let created: Vec<serde_json::Value> = receipt
        .as_ref()
        .map(|r| {
            r.entries
                .iter()
                .map(|e| {
                    json!({"path": e.path, "action": e.action, "before_sha256": e.before_sha256,
                       "after_sha256": if e.published { e.after_sha256.clone() } else { None },
                       "published": e.published, "error": e.error})
                })
                .collect()
        })
        .unwrap_or_default();
    match run {
        Ok(()) => {
            let (reload, basis) = reload_state(host, true, true);
            Ok(HostOutcome {
                host: host.to_string(),
                status: "replaced".into(),
                files: created,
                receipt_status: Some("committed".into()),
                reload_required: reload.into(),
                reload_basis: basis,
                blocked_reason: None,
                backup_dir: dir_text,
            })
        }
        Err(e) => match receipt {
            None => Ok(HostOutcome {
                host: host.to_string(),
                status: "failed".into(),
                files: Vec::new(),
                receipt_status: None,
                reload_required: "no".into(),
                reload_basis: format!(
                    "backup-then-replace stopped before the original folder moved: {e}"
                ),
                blocked_reason: None,
                backup_dir: dir_text,
            }),
            Some(mut r) => {
                r.finished_at = Some(now_rfc3339());
                save_host_receipt(home, install_id, &r)?;
                Ok(HostOutcome {
                    host: host.to_string(),
                    status: "failed".into(),
                    files: created,
                    receipt_status: Some("pending".into()),
                    reload_required: "unknown".into(),
                    reload_basis: format!(
                        "backup-then-replace failed after the pending receipt: {e}; run recovery-plan"
                    ),
                    blocked_reason: None,
                    backup_dir: dir_text,
                })
            }
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn run_backup_then_replace(
    home: &Path,
    install_id: &str,
    host: &str,
    staged: &StagedPackage,
    plan: &UpdatePlan,
    plan_digest: &str,
    btr: &BackupThenReplace,
    receipt_out: &mut Option<HostReceipt>,
    backup_out: &mut Option<PathBuf>,
) -> Result<()> {
    let root = projection_root(home, host)?;
    if source_files(&root)? != btr.source_files {
        return Err("projection changed since the plan; nothing moved".into());
    }
    let backups = crate::home_root::backup_root(home)?;
    refuse_backup_roots(home, &backups)?;
    fs::create_dir_all(&backups).map_err(|_| "backup directory unavailable")?;
    refuse_state_symlinks(&backups, "backup")?;
    let dir = create_backup_dir(&backups, &compact_stamp(), host)?;
    *backup_out = Some(dir.clone());

    let manifest = json!({
        "schema_version": 1,
        "host": host,
        "source_root": btr.source_root,
        "source_tree_sha256": btr.source_tree_sha256,
        "plan_digest": plan_digest,
        "created_at": now_rfc3339(),
        "files": btr.source_files,
    });
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|_| "manifest encode failed".to_string())?;
    publish_exclusive(&dir.join(BACKUP_MANIFEST), &manifest_bytes)?;

    let previous = load_host_receipt(&host_receipt_path(home, install_id, host, false)?)?;
    let mut receipt = HostReceipt {
        schema_version: crate::install::RECEIPT_SCHEMA_VERSION,
        install_id: install_id.to_string(),
        host: host.to_string(),
        operation: "update.backup_then_replace".into(),
        plan_digest: plan_digest.to_string(),
        package_digest: staged.digest.clone(),
        package_version: plan.target_version.clone(),
        build_commit: crate::build_commit::BUILD_COMMIT.map(str::to_string),
        version_before: previous.as_ref().map(|p| p.package_version.clone()),
        top_skills_existed_before: true,
        status: "pending".into(),
        started_at: now_rfc3339(),
        finished_at: None,
        entries: staged
            .files
            .iter()
            .map(|(rel, bytes)| HostReceiptEntry {
                path: rel.clone(),
                action: "create".into(),
                before_sha256: None,
                after_sha256: Some(sha256_hex(bytes)),
                published: false,
                error: None,
            })
            .collect(),
        owned: Vec::new(),
        backup: Some(ReplaceBackup {
            dir: dir.to_string_lossy().into_owned(),
            manifest_sha256: sha256_hex(&manifest_bytes),
            source_tree_sha256: btr.source_tree_sha256.clone(),
            file_count: btr.source_files.len(),
        }),
    };
    save_host_receipt(home, install_id, &receipt)?;
    *receipt_out = Some(receipt.clone());
    test_fault("after_backup")?;

    // #2505: write and verify the whole package in `<backup>/incoming` first. The projection
    // then holds either the original or the complete package; the only moment it holds
    // neither is the gap between the two renames below. A failure while staging leaves the
    // original in place (recovery-plan: `release`).
    let incoming = dir.join(BACKUP_INCOMING);
    fs::create_dir(&incoming)
        .map_err(|e| format!("creating the staging folder failed ({e}); nothing moved"))?;
    for (idx, (rel, bytes)) in staged.files.iter().enumerate() {
        let target = incoming.join(rel);
        if let Err(e) = publish_exclusive(&target, bytes) {
            receipt.entries[idx].error = Some(e.clone());
            *receipt_out = Some(receipt.clone());
            return Err(e);
        }
        if read_opt(&target)?.map(|b| sha256_hex(&b)) != receipt.entries[idx].after_sha256 {
            *receipt_out = Some(receipt.clone());
            return Err("staged bytes do not match the package; nothing moved".into());
        }
        if idx == 0 {
            test_fault("mid_stage")?;
        }
    }

    let moved = dir.join(BACKUP_TREE);
    fs::rename(&root, &moved)
        .map_err(|_| "moving the original folder into the backup failed; nothing moved")?;
    test_corrupt_first_file("corrupt_after_move", &moved, &btr.source_files);
    if source_files(&moved).ok().as_ref() != Some(&btr.source_files) {
        return Err(match fs::rename(&moved, &root) {
            Ok(()) => "the moved folder does not match the manifest; moved back".into(),
            Err(_) => format!(
                "the moved folder does not match the manifest and moving it back failed; \
                 it stays at {}",
                moved.display()
            ),
        });
    }
    test_fault("mid_replace")?;
    let into_place = match injected_rename_error("stage_rename") {
        Some(e) => Err(e),
        None => fs::rename(&incoming, &root),
    };
    if let Err(e) = into_place {
        return Err(match fs::rename(&moved, &root) {
            Ok(()) => {
                format!("moving the staged package into place failed ({e}); the original was moved back")
            }
            Err(_) => format!(
                "moving the staged package into place failed ({e}) and moving the original \
                 back failed; it stays at {}",
                moved.display()
            ),
        });
    }

    let mut owned = BTreeMap::new();
    for (idx, (rel, _)) in staged.files.iter().enumerate() {
        let written = read_opt(&root.join(rel))?.map(|b| sha256_hex(&b));
        if written != receipt.entries[idx].after_sha256 {
            *receipt_out = Some(receipt.clone());
            return Err("published bytes do not match the package".into());
        }
        receipt.entries[idx].published = true;
        owned.insert(rel.clone(), written.expect("sha of a written file"));
    }
    *receipt_out = Some(receipt.clone());
    receipt.owned = owned_vec(host, &owned);
    receipt.status = "committed".into();
    receipt.finished_at = Some(now_rfc3339());
    save_host_receipt(home, install_id, &receipt)?;
    *receipt_out = Some(receipt);
    Ok(())
}

/// REQ-04B-06: reload state and its documented basis per host.
fn reload_state(
    host: &str,
    top_skills_existed_before: bool,
    wrote: bool,
) -> (&'static str, String) {
    match host {
        "claude" => {
            if wrote && !top_skills_existed_before {
                (
                    "yes",
                    "the top-level skills directory was created; running sessions need /reload-skills (code.claude.com/docs/en/skills, 2026-11-08)".into(),
                )
            } else if wrote {
                (
                    "no",
                    "Claude reflects skill file changes live (code.claude.com/docs/en/skills, 2026-11-08)".into(),
                )
            } else {
                ("no", "no files written".into())
            }
        }
        other => unreachable!("unknown host {other}"),
    }
}

fn file_result(f: &FilePlan, published: bool, error: Option<String>) -> serde_json::Value {
    json!({
        "path": f.path,
        "action": f.action,
        "before_sha256": f.current_sha256,
        "after_sha256": if published { f.new_sha256.clone() } else { None },
        "published": published,
        "error": error,
    })
}

fn file_result_with(f: &FilePlan, e: &HostReceiptEntry) -> serde_json::Value {
    json!({
        "path": f.path,
        "action": f.action,
        "before_sha256": e.before_sha256,
        "after_sha256": if e.published { e.after_sha256.clone() } else { None },
        "published": e.published,
        "error": e.error.clone(),
    })
}

fn host_outcome_json(o: &HostOutcome) -> serde_json::Value {
    let mut v = host_outcome_fields(o);
    if let Some(dir) = &o.backup_dir {
        v["backup_dir"] = json!(dir);
    }
    v
}

fn host_outcome_fields(o: &HostOutcome) -> serde_json::Value {
    json!({
        "host": o.host,
        "status": o.status,
        "files": o.files,
        "receipt_status": o.receipt_status,
        "reload_required": o.reload_required,
        "reload_basis": o.reload_basis,
        "blocked_reason": o.blocked_reason,
        "host_loaded": false,
        "execution_verified": "not_run",
    })
}

// ---- the background auto-update's markers and notice (SPEC-20261204-auto-install-update) ----
//
// The background check (`src/auto_update.rs` of the binary) writes two small markers under
// the `state` top-level name of the HOME state folder: when it last checked, and which
// version it installed that this build has not applied yet. The next `moai` run and the
// status line read the pending one; a `moai update` run clears it, because the user
// followed the guidance. Readers never create the state folder.

/// The state folder subfolder of the auto-update markers, under the `state` top-level name
/// (`home_layout`), so no new top-level name is introduced.
pub const AUTO_UPDATE_STATE_DIR: &str = "state/auto-update";
/// The marker naming the version the background check installed and this build has not
/// applied yet: `{"schema_version":1,"version":"<version>"}`.
pub const AUTO_UPDATE_PENDING_FILE: &str = "installed.json";
/// The marker naming when the background check last ran: decimal Unix seconds.
pub const AUTO_UPDATE_LAST_CHECK_FILE: &str = "last-check";
/// Largest pending marker read; the writer writes well under this.
const AUTO_UPDATE_PENDING_LIMIT: u64 = 4096;
/// Schema of [`AUTO_UPDATE_PENDING_FILE`] the reader accepts.
pub const AUTO_UPDATE_PENDING_SCHEMA: u32 = 1;

/// The auto-update marker folder under `home`'s state folder. Pure.
pub fn auto_update_dir(home: &Path) -> PathBuf {
    crate::home_root::path(home).join(AUTO_UPDATE_STATE_DIR)
}

/// The pending marker file under `home`. Pure.
pub fn installed_pending_file(home: &Path) -> PathBuf {
    auto_update_dir(home).join(AUTO_UPDATE_PENDING_FILE)
}

/// The last-check marker file under `home`. Pure.
pub fn last_check_file(home: &Path) -> PathBuf {
    auto_update_dir(home).join(AUTO_UPDATE_LAST_CHECK_FILE)
}

/// The version the background check installed and this build has not applied yet, read
/// from the pending marker. Reads only: a missing, non-regular or unreadable marker, and
/// one that names no version, answer `None` and never create the state folder.
pub fn read_installed_pending(home: &Path) -> Option<String> {
    let file = installed_pending_file(home);
    let meta = fs::symlink_metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > AUTO_UPDATE_PENDING_LIMIT {
        return None;
    }
    let bytes = fs::read(&file).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    if value["schema_version"] != serde_json::json!(AUTO_UPDATE_PENDING_SCHEMA) {
        return None;
    }
    let version = value["version"].as_str()?;
    let plain = !version.is_empty()
        && version.len() <= 64
        && !version.chars().any(char::is_control)
        && !crate::secret_shaped(version);
    plain.then(|| version.to_string())
}

/// Removes the pending marker (best effort): the user ran `moai update`, so the notice
/// said what it had to. A missing marker is fine.
pub fn clear_installed_pending(home: &Path) {
    let _ = fs::remove_file(installed_pending_file(home));
}

/// The one line the next `moai` run prints for a version the background check installed
/// (REQ-4): it names the version together with the terminal command `moai update`, which
/// applies an installed release (SPEC-20261212-statusline-update-command REQ-7).
pub fn installed_notice_line(version: &str) -> String {
    format!("moai: update {version} installed · apply it with moai update")
}

#[cfg(test)]
mod auto_update_marker_tests {
    use super::*;

    /// SPEC-20261204-auto-install-update: the pending marker reads only what the check
    /// wrote, a wrong schema or garbage reads as nothing, reading never creates the state
    /// folder, and the clear removes it.
    #[test]
    fn the_pending_marker_reads_only_what_the_check_wrote() {
        let tmp = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap();
        assert_eq!(read_installed_pending(&home), None);
        assert!(
            !crate::home_root::path(&home).exists(),
            "reading created the state folder"
        );
        let file = installed_pending_file(&home);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            format!("{{\"schema_version\":{AUTO_UPDATE_PENDING_SCHEMA},\"version\":\"4.2650.0\"}}"),
        )
        .unwrap();
        assert_eq!(read_installed_pending(&home).as_deref(), Some("4.2650.0"));
        std::fs::write(&file, "{\"schema_version\":2,\"version\":\"4.2650.0\"}").unwrap();
        assert_eq!(read_installed_pending(&home), None, "a wrong schema");
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(read_installed_pending(&home), None, "not an object");
        std::fs::write(&file, "{\"schema_version\":1,\"version\":\"\"}").unwrap();
        assert_eq!(read_installed_pending(&home), None, "no version named");
        clear_installed_pending(&home);
        assert_eq!(read_installed_pending(&home), None, "cleared");
        assert!(!file.exists(), "the clear removed the file");
    }
}

#[cfg(test)]
mod version_folder_tests {
    // Every item of this module is unix only.
    #[cfg(unix)]
    use super::*;

    /// #2543: a version folder whose name is not UTF-8 cannot form an install id; it lends
    /// nothing, and the other folders still do — it never fails the whole plan.
    #[cfg(unix)]
    #[test]
    fn a_folder_name_that_is_not_utf8_lends_nothing_instead_of_failing() {
        use std::os::unix::ffi::OsStrExt;
        let versions = Path::new("/home-fixture/.moai-cli/versions");
        let bad = PathBuf::from(std::ffi::OsStr::from_bytes(b"\xff\xfe-not-utf8"));
        let good = PathBuf::from("2026.11.0-rc.1");
        let ids = earlier_install_ids(
            versions,
            &[bad, good.clone()],
            std::ffi::OsStr::new("moai-cli"),
        )
        .expect("a non-UTF-8 folder name must not fail the plan");
        assert_eq!(ids.len(), 1, "{ids:?}");
        assert_eq!(ids[0].0, good);
        assert_eq!(
            ids[0].1,
            crate::install::install_id(&versions.join(&good).join("bin").join("moai-cli")).unwrap()
        );
    }

    /// A temporary HOME (canonical, so the paths a test builds equal the ones the function reads)
    /// with this generation's marker, so [`crate::home_root::path`] keeps naming the same state
    /// folder while the test adds `versions/`, `path/` and `bin/` under it (without a marker a
    /// state folder holding those names reads as unknown and the state folder moves).
    #[cfg(unix)]
    fn link_home() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap();
        let state = home.join(crate::home_root::MOAI_DIR);
        fs::create_dir_all(&state).unwrap();
        fs::write(
            state.join(crate::state_root::NEW_MARKER),
            crate::state_root::marker_bytes("version_folder_tests", &[]),
        )
        .unwrap();
        assert_eq!(
            crate::home_root::path(&home),
            state,
            "the marked state folder"
        );
        (tmp, home)
    }

    /// A regular file at `<state>/versions/<version>/bin/moai`, the way an installed build sits.
    #[cfg(unix)]
    fn version_binary(home: &Path, version: &str) -> PathBuf {
        let bin = crate::home_root::path(home)
            .join("versions")
            .join(version)
            .join("bin");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("moai");
        fs::write(&exe, b"fixture build\n").unwrap();
        exe
    }

    /// A symlink at `<state>/<rel>` (`path/moai`, `bin/moai`, ...) pointing at `target`.
    #[cfg(unix)]
    fn link_at(home: &Path, rel: &str, target: &Path) -> PathBuf {
        let link = crate::home_root::path(home).join(rel);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(target, &link).unwrap();
        link
    }

    /// A plain file at `<state>/<rel>`, copied from `source`, where a link would sit. The product
    /// only reads this place (`bin/moai`) and never writes it.
    // @cc:careful keep `rel` an argument: a literal join after `home_root::path` counts as a
    // product write in `home_layout`'s source scan.
    #[cfg(unix)]
    fn plain_file_at(home: &Path, rel: &str, source: &Path) {
        let plain = crate::home_root::path(home).join(rel);
        fs::create_dir_all(plain.parent().unwrap()).unwrap();
        fs::copy(source, &plain).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_execution_link_version_is_the_folder_the_link_points_to() {
        for rel in ["bin/moai", "path/moai-cli", "path/moai"] {
            let (_tmp, home) = link_home();
            let exe = version_binary(&home, "4.2648.26");
            link_at(&home, rel, &exe);
            assert_eq!(
                execution_link_version(&home),
                Some("4.2648.26".to_string()),
                "link at {rel}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_missing_dangling_plain_file_outside_layout_or_non_version_link_reads_none() {
        // No link at all.
        let (_tmp, home) = link_home();
        version_binary(&home, "4.2648.26");
        assert_eq!(execution_link_version(&home), None, "no link");

        // A link whose target is gone.
        let (_tmp, home) = link_home();
        let gone = version_binary(&home, "4.2648.26");
        link_at(&home, "bin/moai", &gone);
        fs::remove_file(&gone).unwrap();
        assert_eq!(execution_link_version(&home), None, "dangling link");

        // A plain file where the link should be, even one that sits in a version folder.
        let (_tmp, home) = link_home();
        let exe = version_binary(&home, "4.2648.26");
        plain_file_at(&home, "bin/moai", &exe);
        assert_eq!(execution_link_version(&home), None, "plain file");

        // A link into a build that is not under versions/.
        let (_tmp, home) = link_home();
        let outside = home.join("elsewhere").join("4.2648.26").join("bin");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("moai"), b"fixture build\n").unwrap();
        link_at(&home, "bin/moai", &outside.join("moai"));
        assert_eq!(
            execution_link_version(&home),
            None,
            "target outside versions"
        );

        // A link into a folder whose name is not a version.
        let (_tmp, home) = link_home();
        let exe = version_binary(&home, "a");
        link_at(&home, "bin/moai", &exe);
        assert_eq!(
            execution_link_version(&home),
            None,
            "non-version folder name"
        );

        // A link to a folder, not to a regular file.
        let (_tmp, home) = link_home();
        let exe = version_binary(&home, "4.2648.26");
        link_at(&home, "bin/moai", exe.parent().unwrap());
        assert_eq!(execution_link_version(&home), None, "link to a folder");
    }

    #[cfg(unix)]
    #[test]
    fn the_first_candidate_in_order_wins() {
        let (_tmp, home) = link_home();
        let first = link_at(&home, "path/moai", &version_binary(&home, "4.2648.26"));
        let second = link_at(&home, "path/moai-cli", &version_binary(&home, "4.2648.24"));
        let third = link_at(&home, "bin/moai", &version_binary(&home, "4.2648.20"));
        assert_eq!(execution_link_version(&home).as_deref(), Some("4.2648.26"));

        fs::remove_file(&first).unwrap();
        assert_eq!(execution_link_version(&home).as_deref(), Some("4.2648.24"));

        fs::remove_file(&second).unwrap();
        assert_eq!(execution_link_version(&home).as_deref(), Some("4.2648.20"));

        // An earlier candidate that does not count is skipped, not returned as None.
        let bad = link_at(&home, "path/moai", &version_binary(&home, "a"));
        assert_eq!(execution_link_version(&home).as_deref(), Some("4.2648.20"));

        fs::remove_file(&bad).unwrap();
        fs::remove_file(&third).unwrap();
        assert_eq!(execution_link_version(&home), None);
    }
}

#[cfg(test)]
mod user_layer_tests {
    use super::*;

    /// SPEC-20261127-update-linked-profile-display REQ-7: the summary names the default folder's
    /// file for a `linked` routing row and the row's own file otherwise. Hand-built rows only: no
    /// file and no environment variable is read, so the HOME guard has nothing to observe.
    #[test]
    fn routing_summary_names_the_default_file_for_a_linked_row() {
        let section = |action: &str| crate::agents::FilePlan {
            path: "/home/u/.claude/rules/moai.md".into(),
            action: action.into(),
            tracked_by_default: false,
            expected_sha256: None,
            section_id: None,
            baseline_sha256: None,
            rendered_sha256: None,
            detail: None,
        };
        let row = |section: Option<crate::agents::FilePlan>| crate::home_routing::HostPlan {
            host: "claude".into(),
            config_dir: "/home/u/profiles/p".into(),
            file: "/home/u/profiles/p/rules/moai.md".into(),
            preflight: "ok".into(),
            blocked_reason: None,
            section,
            flow: None,
            language: None,
            old_block: None,
            legacy_flow: None,
            backup_blocked: Vec::new(),
            conflict_replace: None,
        };
        assert_eq!(
            routing_summary_file(&row(Some(section("linked")))),
            "/home/u/.claude/rules/moai.md"
        );
        for action in ["unchanged", "create", "conflict", "not_linked"] {
            assert_eq!(
                routing_summary_file(&row(Some(section(action)))),
                "/home/u/profiles/p/rules/moai.md",
                "{action}"
            );
        }
        assert_eq!(
            routing_summary_file(&row(None)),
            "/home/u/profiles/p/rules/moai.md"
        );
    }

    /// SPEC-20261205-update-conflict-visibility AC-3 (REQ-3): the summary's routing block speaks
    /// one line per distinct routing file — a `linked` row folds into the default row it names
    /// (`routing_summary_file`), so a linked duplicate adds no line, and a linked row whose
    /// C-1064 REQ-3 (SPEC-20261217-install-update-cleanup): a staged package that carries no
    /// language source skips the language rule with a reason in the preview, and the routing
    /// plan of that package carries no language file; the package that has it plans the
    /// language file and names no skip.
    #[test]
    fn a_package_without_the_language_source_skips_the_language_rule() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        // A package copy without the language source — the folder and its stage agree, as
        // they do for a real release that predates the rule.
        let pkg = tmp.path().join("pkg");
        let mut stack = vec![root.join("skills/moai")];
        while let Some(from) = stack.pop() {
            let to = pkg.join(from.strip_prefix(root.join("skills/moai")).unwrap());
            fs::create_dir_all(&to).unwrap();
            for entry in fs::read_dir(&from).unwrap() {
                let entry = entry.unwrap();
                let dst = to.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    stack.push(entry.path());
                    fs::create_dir_all(&dst).unwrap();
                } else {
                    fs::copy(entry.path(), &dst).unwrap();
                }
            }
        }
        fs::remove_file(pkg.join(crate::home_routing::LANGUAGE_SOURCE)).unwrap();
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let layer = user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        let skip = layer
            .skipped
            .iter()
            .find(|s| s["part"] == "language")
            .unwrap_or_else(|| panic!("no language skip: {:?}", layer.skipped));
        assert_eq!(
            skip["reason"],
            json!(format!(
                "the package has no {}",
                crate::home_routing::LANGUAGE_SOURCE
            ))
        );
        let row = &layer.routing.hosts[0];
        assert!(row.language.is_none(), "{row:?}");
        let real = root.join("skills/moai");
        let layer = user_layer_plan(&home, &real, &agents, &stage_package(&real).unwrap()).unwrap();
        assert!(!layer.skipped.iter().any(|s| s["part"] == "language"));
        assert!(layer.routing.hosts[0].language.is_some());
    }

    /// default row is absent keeps its own line. Hand-built rows on a real plan of an empty
    /// HOME; no file and no environment variable is read beyond the package staging.
    #[test]
    fn the_summary_speaks_one_line_per_distinct_routing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let mut layer =
            user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        let section = |action: &str, path: &str| crate::agents::FilePlan {
            path: path.into(),
            action: action.into(),
            tracked_by_default: false,
            expected_sha256: None,
            section_id: None,
            baseline_sha256: None,
            rendered_sha256: None,
            detail: None,
        };
        let row = |config_dir: &str, file: &str, section: Option<crate::agents::FilePlan>| {
            crate::home_routing::HostPlan {
                host: "claude".into(),
                config_dir: config_dir.into(),
                file: file.into(),
                preflight: "ok".into(),
                blocked_reason: None,
                section,
                flow: None,
                language: None,
                old_block: None,
                legacy_flow: None,
                backup_blocked: Vec::new(),
                conflict_replace: None,
            }
        };
        let default_file = "/home/u/.claude/rules/moai.md";
        layer.routing.hosts = vec![
            // The default row: the file moai writes, in conflict.
            row(
                "/home/u/.claude",
                default_file,
                Some(section("conflict", default_file)),
            ),
            // A linked row naming that default file: it folds into the default row, no line of
            // its own.
            row(
                "/home/u/.claude-work",
                "/home/u/.claude-work/rules/moai.md",
                Some(section("linked", default_file)),
            ),
            // A linked row whose default row is absent: it keeps its own line.
            row(
                "/home/u/.zed",
                "/home/u/.zed/rules/moai.md",
                Some(section("linked", "/home/u/.cursor/rules/moai.md")),
            ),
        ];
        let text = layer_summary(&layer);
        let routing = text
            .split("routing section\n")
            .nth(1)
            .unwrap_or_else(|| panic!("no routing section: {text}"))
            .split("output style\n")
            .next()
            .unwrap();
        assert_eq!(routing.lines().count(), 2, "{routing}");
        assert_eq!(
            routing.lines().filter(|l| l.contains(default_file)).count(),
            1,
            "the linked duplicate folds into the default row: {routing}"
        );
        assert_eq!(
            routing
                .lines()
                .filter(|l| l.contains("/home/u/.cursor/rules/moai.md"))
                .count(),
            1,
            "a linked row whose default row is absent keeps its own line: {routing}"
        );
    }

    fn package(dir: &Path, routing: &str) {
        fs::create_dir_all(dir.join("references/home")).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            "---\nname: moai\ndescription: d\n---\nx\n",
        )
        .unwrap();
        fs::write(dir.join("references/home/routing.md"), routing).unwrap();
    }

    /// #2638: the agents and the section must come from the staged snapshot; a plan whose
    /// package on disk differs from the staged one is refused before anything is written.
    #[test]
    fn a_package_that_differs_from_the_staged_one_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("b"));
        package(&a, "A ({invoke})\n");
        package(&b, "B ({invoke})\n");
        let staged = stage_package(&a).unwrap();
        let agents = tmp.path().join("agents");
        assert!(user_layer_plan(&home, &a, &agents, &staged).is_ok());
        let e = user_layer_plan(&home, &b, &agents, &staged).err().unwrap();
        assert!(e.contains("package changed"), "{e}");
    }

    /// SPEC-20261122-output-style-install-checks: the update plan of an empty HOME writes the
    /// style file, so its own `notices` list (never `skipped`) carries the `/status` pointer, and
    /// the terminal summary prints it as a notice, not as a skipped write.
    #[test]
    fn the_update_plan_carries_the_style_notice_and_prints_it_as_a_notice() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let layer = user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        let pointer = |list: &[serde_json::Value]| {
            list.iter()
                .filter(|s| s["reason"].as_str().is_some_and(|r| r.contains("/status")))
                .count()
        };
        assert_eq!(pointer(&layer.notices), 1, "{:?}", layer.notices);
        assert_eq!(pointer(&layer.skipped), 0, "{:?}", layer.skipped);
        let text = layer_summary(&layer);
        assert!(
            text.contains("  notice style claude: if the style does not show up"),
            "{text}"
        );
        assert!(!text.contains("  skipped style claude"), "{text}");
    }

    /// SPEC-20261127-installed-binary-name-moai AC-8: the terminal summary names a command name
    /// an earlier install left in place on a line of its own after the `command names` state,
    /// one line per name, and none when nothing was left.
    #[test]
    fn the_summary_names_each_command_name_left_in_place() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let mut layer =
            user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        layer.bin_names.left_in_place = Vec::new();
        assert!(
            !layer_summary(&layer).contains("left in place"),
            "{}",
            layer_summary(&layer)
        );
        let names = [
            PathBuf::from("/home/u/state/versions/a/bin/moai-cli"),
            PathBuf::from("/home/u/state/path/moai-cli"),
        ];
        layer.bin_names.left_in_place = names.to_vec();
        let text = layer_summary(&layer);
        let state = format!("command names\n  moai: {}\n", layer.bin_names.state);
        let expected = format!(
            "{state}  left in place: {}\n  left in place: {}\n",
            names[0].display(),
            names[1].display()
        );
        assert!(text.contains(&expected), "{text}");
    }

    /// SPEC-20261214-install-old-bin-link AC-8: the summary names the earlier command link under
    /// `command names`: both versions of a stale one, the reason and the PATH-order guidance of
    /// a kept one, and nothing for an absent one.
    #[test]
    fn the_summary_names_the_earlier_link() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let mut layer =
            user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        let link = |state: &'static str, reason: Option<&str>| crate::bin_names::EarlierLink {
            state,
            path: PathBuf::from("/home/u/state/bin/moai"),
            kind: "link",
            target: Some("/home/u/state/versions/1.0.0/bin/moai".into()),
            found_version: Some("1.0.0".into()),
            this_version: "2.0.0".into(),
            to: PathBuf::from("/home/u/state/versions/2.0.0/bin/moai"),
            reason: reason.map(String::from),
        };
        layer.bin_names.earlier_link = None;
        assert!(
            !layer_summary(&layer).contains("earlier link"),
            "{}",
            layer_summary(&layer)
        );
        layer.bin_names.earlier_link = Some(link("absent", None));
        assert!(!layer_summary(&layer).contains("earlier link"));
        layer.bin_names.earlier_link = Some(link("stale", None));
        let text = layer_summary(&layer);
        assert!(
            text.contains(
                "  earlier link: stale /home/u/state/bin/moai (version 1.0.0 -> 2.0.0)\n"
            ),
            "{text}"
        );
        layer.bin_names.earlier_link =
            Some(link("kept", Some("it is a regular file; left as it is")));
        let text = layer_summary(&layer);
        assert!(
            text.contains("  earlier link: kept /home/u/state/bin/moai: it is a regular file; left as it is\n"),
            "{text}"
        );
        // The folder is shown with the platform separator (`state\path` on Windows).
        let folder = Path::new("/home/u/state").join("path");
        let guidance = format!(
            "    if the shell finds it first, put {} first on PATH (this command does not edit PATH)\n",
            folder.display()
        );
        assert!(text.contains(&guidance), "{text}");
        // A stale link counts as a write; a kept one does not.
        layer.bin_names.state = "unchanged";
        layer.bin_names.earlier_link = Some(link("stale", None));
        assert!(layer.bin_names.writes());
        layer.bin_names.earlier_link = Some(link("kept", Some("x")));
        assert!(!layer.bin_names.writes());
    }

    /// #2872 stage 2: the terminal summary gets a cleanup block only when the cleanup plan
    /// archives something; otherwise it is the summary it was.
    #[test]
    fn the_summary_shows_cleanup_only_when_something_is_archived() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let mut layer =
            user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        assert!(layer.cleanup.is_none(), "an empty HOME archives nothing");
        let plain = layer_summary(&layer);
        assert!(!plain.contains("cleanup"), "{plain}");
        layer.cleanup = Some(
            json!({"counts": {"archive": 2, "keep": 3}, "confirm_token": "cleanup:0123456789abcdef"}),
        );
        assert_eq!(
            layer_summary(&layer),
            format!("{plain}cleanup\n  archive 2 · keep 3 · confirm with: moai update --confirm-cleanup cleanup:0123456789abcdef\n")
        );
        // A token not offered by the preview is refused; none given is no cleanup.
        assert!(cleanup_token(&layer, None).unwrap().is_none());
        assert_eq!(
            cleanup_token(&layer, Some("cleanup:0123456789abcdef")).unwrap(),
            Some("cleanup:0123456789abcdef")
        );
        assert!(cleanup_token(&layer, Some("cleanup:0123456789abcdee")).is_err());
        layer.cleanup = None;
        assert!(cleanup_token(&layer, Some("cleanup:0123456789abcdef")).is_err());
        // The terminal is asked only for a plan that writes and never on a cleanup run.
        assert!(asks(None, None, true));
        assert!(!asks(None, None, false));
        assert!(!asks(Some("cleanup:0123456789abcdef"), None, true));
        // #2871 U2b: a home token alone leaves the layer a preview too.
        assert!(!asks(None, Some("home:0123456789abcdef"), true));
        // C-33 S3: a switch token alone leaves the layer a preview too — the terminal yes never
        // confirms the switch — and no token at all still asks.
        let sw = Some("switch:0123456789abcdef");
        assert!(layer_asks(None, None, None, None, true));
        assert!(!layer_asks(None, None, sw, None, true));
        assert!(!layer_asks(
            None,
            Some("home:0123456789abcdef"),
            None,
            None,
            true
        ));
        assert!(!layer_asks(
            Some("cleanup:0123456789abcdef"),
            None,
            sw,
            None,
            true
        ));
    }

    /// Audit 6847256437 B1: a host whose skill copy passed the preview but did not land in the
    /// apply (`failed`), or is missing from the result, gets no agents and no section.
    #[test]
    fn a_skill_copy_that_did_not_apply_gets_no_agents_and_no_section() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let layer = user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        let hosts = |g: &[String]| g.iter().map(String::as_str).collect::<Vec<_>>().join(",");
        let skipped = |g: &SkillGate| {
            g.skipped
                .iter()
                .map(|s| {
                    format!(
                        "{}:{}",
                        s["part"].as_str().unwrap(),
                        s["host"].as_str().unwrap()
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        // The copy landed (applied or already unchanged): the Claude parts go on.
        let ok = json!({"hosts": [{"host": "claude", "status": "unchanged"}]});
        let g = gate_on_skills(&ok, &layer);
        assert_eq!(hosts(&g.agents), "claude");
        assert_eq!(hosts(&g.routing), "claude");
        assert_eq!(hosts(&g.style), "claude");
        assert!(g.skipped.is_empty());
        // The Claude copy failed during the apply: its agents, section and style stop.
        let failed = json!({"hosts": [{"host": "claude", "status": "failed"}]});
        let g = gate_on_skills(&failed, &layer);
        assert_eq!(hosts(&g.agents), "");
        assert_eq!(hosts(&g.routing), "");
        assert_eq!(hosts(&g.style), "");
        assert_eq!(skipped(&g), "agents:claude,routing:claude,style:claude");
        assert!(g
            .skipped
            .iter()
            .all(|s| s["reason"] == json!("the skill copy did not apply")));
        // A host missing from the result counts as not landed.
        let missing = json!({"hosts": []});
        let g = gate_on_skills(&missing, &layer);
        assert_eq!(hosts(&g.agents), "");
        assert_eq!(hosts(&g.routing), "");
        assert_eq!(hosts(&g.style), "");
    }
}

#[cfg(test)]
mod routing_recheck_tests {
    use super::*;
    use crate::home_routing::{HostPlan, Plan};

    fn row(dir: &str) -> HostPlan {
        HostPlan {
            host: "claude".into(),
            config_dir: dir.into(),
            file: format!("{dir}/rules/moai.md"),
            preflight: "ok".into(),
            blocked_reason: None,
            section: None,
            flow: None,
            language: None,
            old_block: None,
            legacy_flow: None,
            backup_blocked: Vec::new(),
            conflict_replace: None,
        }
    }

    fn plan(dirs: &[&str], digest: &str) -> Plan {
        Plan {
            schema_version: 1,
            home: "/h".into(),
            package_digest: "p".into(),
            source_sha256: "s".into(),
            flow_source_sha256: None,
            language_source_sha256: None,
            hosts: dirs.iter().map(|d| row(d)).collect(),
            not_supported: Vec::new(),
            plan_digest: digest.into(),
        }
    }

    #[test]
    fn routing_recheck_sees_a_changed_digest_beside_a_profile_row() {
        // One host, two rows (the default folder and a profile): the digest still counts. The
        // confirmed names are what `gate_on_skills` gives, one per row.
        let previewed = plan(&["/h/.claude", "/p"], "old");
        assert!(routing_recheck_moved(
            &["claude", "claude"],
            &previewed,
            &plan(&["/h/.claude", "/p"], "new")
        ));
    }

    #[test]
    fn routing_recheck_sees_a_changed_digest_with_one_row() {
        let previewed = plan(&["/h/.claude"], "old");
        assert!(routing_recheck_moved(
            &["claude"],
            &previewed,
            &plan(&["/h/.claude"], "new")
        ));
    }

    #[test]
    fn routing_recheck_leaves_an_unchanged_digest_alone() {
        let previewed = plan(&["/h/.claude", "/p"], "same");
        assert!(!routing_recheck_moved(
            &["claude", "claude"],
            &previewed,
            &plan(&["/h/.claude", "/p"], "same")
        ));
    }

    /// Audit #394 B1: the apply does not pass the preview's host count of its own. It passes
    /// what `gate_on_skills` gives, which holds one name per routing row, so a preview with a
    /// profile row confirms two names for one host. The re-check has to read that shape.
    #[test]
    fn routing_recheck_reads_the_hosts_the_apply_gate_gives_for_a_profile_row() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pkg = root.join("skills/moai");
        let agents = root.join(crate::agent_defs::SOURCE_DIR);
        let mut layer =
            user_layer_plan(&home, &pkg, &agents, &stage_package(&pkg).unwrap()).unwrap();
        // The preview of a session with a profile folder: the default row plus the profile row.
        let mut profile = layer.routing.hosts[0].clone();
        profile.config_dir = "/p".into();
        layer.routing.hosts.push(profile);
        let landed = json!({"hosts": [{"host": "claude", "status": "applied"}]});
        let gate = gate_on_skills(&landed, &layer);
        let confirmed: Vec<&str> = gate.routing.iter().map(String::as_str).collect();
        let mut now = layer.routing.clone();
        now.plan_digest = "moved".into();
        assert!(
            routing_recheck_moved(&confirmed, &layer.routing, &now),
            "confirmed {confirmed:?} for {} rows",
            layer.routing.hosts.len()
        );
        // The same digest is left alone.
        assert!(!routing_recheck_moved(
            &confirmed,
            &layer.routing,
            &layer.routing.clone()
        ));
    }

    /// Audit #394 M3: the apply step itself refuses a routing plan that moved after the
    /// preview. The preview saw a user-owned file (a conflict); the file is gone when the apply
    /// plans again, so the fresh plan would create both files. Nothing may be written.
    #[test]
    fn the_routing_part_refuses_a_plan_that_moved_after_the_preview_and_writes_nothing() {
        const PERMISSION: &str = "moai-cli update confirmation";
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let rules = home.join(".claude/rules");
        fs::create_dir_all(&rules).unwrap();
        fs::write(rules.join("moai.md"), "user text\n").unwrap();
        let pkg = Path::new(env!("CARGO_MANIFEST_DIR")).join("skills/moai");
        let previewed = crate::home_routing::plan_for(&home, &pkg, &["claude"]).unwrap();
        assert_eq!(
            previewed.hosts[0].section.as_ref().unwrap().action,
            "conflict"
        );
        fs::remove_file(rules.join("moai.md")).unwrap();
        let out = routing_part(&home, &pkg, &["claude"], &previewed, PERMISSION, &[]).unwrap();
        assert_eq!(out["state"], json!("refused"), "{out}");
        assert_eq!(fs::read_dir(&rules).unwrap().count(), 0, "{out}");
        // Control: the plan the preview saw is applied, so the refusal above is the re-check's.
        let fresh = crate::home_routing::plan_for(&home, &pkg, &["claude"]).unwrap();
        let out = routing_part(&home, &pkg, &["claude"], &fresh, PERMISSION, &[]).unwrap();
        assert_eq!(out["state"], json!("applied"), "{out}");
        assert!(rules.join("moai.md").is_file());
    }

    #[test]
    fn routing_recheck_skips_the_comparison_when_fewer_hosts_were_confirmed() {
        // A blocked skill copy leaves a host out of the apply: that plan differs on purpose.
        let previewed = plan(&["/h/.claude", "/p"], "old");
        assert!(!routing_recheck_moved(&[], &previewed, &plan(&[], "new")));
    }
}
