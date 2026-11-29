//! #2725 S2a: which generation owns a project's `.moai/` — read only.
//!
//! The project state moves from `.moai-cli/` to `.moai/` (#2725, leader decisions 6854854683),
//! the folder name the Go generation already uses. Nothing may overwrite or move a `.moai/`
//! before this classification says whose it is (design 6854765655 §2):
//!
//! | `.moai/` | verdict |
//! | --- | --- |
//! | absent | `none` |
//! | a link or another non-folder | `refuse` (never followed) |
//! | valid Rust marker only | `rust` |
//! | Go markers only | `go` |
//! | both | `mixed` (nothing moves; the user decides) |
//! | a folder with neither, empty | `empty` |
//! | a folder with neither, not empty | `unknown` (nothing moves; the user decides) |
//! | unreadable or newer Rust marker | `refuse` |
//! | not `rust`, with a Go backup beside it and `.moai` absent or holding a go-state receipt | `interrupted` (a stopped migration; recovery first) |
//! | HOME only ([`classify_home`]): schema-2 Rust marker, Go markers or not | `rust-first` (#2871 I2, D-M1) |
//!
//! Go markers: `.moai/manifest.json` (the Go deploy manifest), `.moai/config/config.yaml`,
//! and `.moai/config/sections/system.yaml` with a `moai:` block holding `version:`.
//! Rust marker: `.moai/moai.json` = `{"schema_version": 1, "generation": "moai", …}`, written
//! last by a migration (decision D1), or the earlier `.moai/moai-cli.json` with `"generation":
//! "moai-cli"` (the rename of #2871, leader decision 6886824285 item 2: readers accept both
//! names, writers write only the new one). Each name pairs with its own generation value; a
//! mismatched pair is not a marker. `moai.json` alone decides when it exists. Every path is read with
//! `symlink_metadata`; a link anywhere on the way is not a marker. Writes nothing.
//!
//! A Go backup is the Go folder after `go-state-apply` renamed it (#2725 rev2 D2, #2696):
//! exactly `.moai-backup`, or `.moai-backup-<UTC>` when that name was taken. The Go tool's own
//! `.moai-backups/` (plural) is not one.

use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The Go and Rust folder name once the state has moved (#2725).
pub const MOAI_DIR: &str = ".moai";
/// The Rust generation marker inside `.moai/` that every writer writes (decision D1), with
/// `"generation": "moai"` ([`NEW_GENERATION`]). #2871 marker rename (leader decision 6886824285
/// item 2): the writers flipped to this name after the readers learned both; an existing
/// [`LEGACY_MARKER`] is read, never rewritten, renamed or deleted. The one exception (leader
/// audit 6900128841 B1): `home-install-apply` and `home-install-revert` of an install an
/// earlier build began write, find and move the marker under the name that goes with the
/// `generation` in its saved bytes, so a resumed install ends with `moai-cli.json` and its
/// revert takes that file into the journal folder.
pub const RUST_MARKER: &str = NEW_MARKER;
/// The marker name of this generation, paired with [`NEW_GENERATION`].
pub const NEW_MARKER: &str = "moai.json";
/// The earlier marker name, paired with [`LEGACY_GENERATION`]. Read by every reader; written
/// or moved only by `home-install-apply`/`home-install-revert` for an install an earlier build
/// began (see [`RUST_MARKER`]).
pub const LEGACY_MARKER: &str = "moai-cli.json";
/// `"generation"` inside [`LEGACY_MARKER`].
pub const LEGACY_GENERATION: &str = "moai-cli";
/// `"generation"` inside [`NEW_MARKER`].
pub const NEW_GENERATION: &str = "moai";

/// Either marker file name, ASCII case-insensitive (APFS and NTFS fold the case, so `MOAI.JSON`
/// is the same file there).
pub fn is_marker_name(name: &str) -> bool {
    name.eq_ignore_ascii_case(LEGACY_MARKER) || name.eq_ignore_ascii_case(NEW_MARKER)
}
/// The marker schema this build writes and understands.
pub const MARKER_SCHEMA: u64 = 1;
/// #2871 I2 R1: a HOME marker with this schema makes the HOME this generation's first
/// (`rust-first`, user decision D-M1 6876633358), Go markers or not. Only
/// [`classify_home`] reads it; projects and older builds refuse it as `newer`. No command
/// writes it now: `home-install-apply`, which wrote it as the last step of its move, was removed
/// (SPEC-20261123-home-state-retire, REQ-24), so a HOME carries it only from an earlier build.
pub const HOME_MARKER_SCHEMA: u64 = 2;
/// The earlier generation's project root folder, for the one place that states it as a leftover
/// and for the workflow reference that still names it (#2936 L2b).
pub const EARLIER_PROJECT_DIR: &str = crate::PROJECT_STATE_DIR;
/// The name `go-state-apply` gives the Go folder (#2725 rev2 D2); never overwritten.
pub const GO_BACKUP: &str = ".moai-backup";
/// The receipt a `go-state-apply` that moved the Go folder keeps under `.moai/backups/<UTC>/`.
pub const GO_STATE_RECEIPT: &str = "go-state-receipt.json";
/// The one size limit of a go-state receipt: the go-state apply refuses to save a receipt above
/// it and the revert and the state reader here read up to it. A project with 1,319 restored SPEC
/// copies has a receipt of 262,362 bytes and the receipt grows with every copy, so a limit of
/// 256 KiB would read a finished revert as a stopped one.
pub const GO_STATE_RECEIPT_MAX: u64 = 16 * 1024 * 1024;
/// Markers are small JSON objects; anything larger is not one.
const MARKER_LIMIT: u64 = 64 * 1024;
/// `system.yaml` is a few KiB; a larger file is not read for the version key.
const SYSTEM_YAML_LIMIT: u64 = 1024 * 1024;

/// What a classification found. `generation` is one of the eight verdicts above.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Classified {
    pub generation: &'static str,
    /// `absent`, `folder`, `link` or `other` — what `.moai` itself is.
    pub moai_dir: &'static str,
    /// Go markers found, as paths relative to the project.
    pub go_markers: Vec<String>,
    /// `valid`, `absent`, `newer` or `unreadable`.
    pub rust_marker: &'static str,
    /// The marker file that decided `rust_marker` (`moai.json` or `moai-cli.json`); `None` when
    /// there is no marker.
    pub marker_file: Option<&'static str>,
    /// The Go backups beside `.moai` that make the verdict `interrupted`, sorted (empty
    /// for every other verdict).
    pub interrupted: Vec<String>,
    /// Entries directly inside `.moai/` (0 unless it is a real folder).
    pub entries: u64,
    /// The earlier Rust project root (`.moai-cli/project.yaml`) is present.
    pub legacy_root: bool,
    pub reason: String,
    /// `rust-first` only (#2871 I2 R1): the Go markers this generation now outranks; their items
    /// retire in a later step, nothing moves here.
    pub go_retire_pending: Vec<String>,
}

impl Classified {
    /// This generation owns the project's state: the verdict is `rust`, or `mixed` with a valid
    /// `moai.json` — git brought Go markers back beside the marker (SPEC-20261121-resurrected-marker).
    /// The older marker name `moai-cli.json` beside Go markers owns nothing. The verdict name
    /// stays `mixed`, which go-state and the HOME code read as before.
    pub fn rust_owned(&self) -> bool {
        self.generation == "rust"
            || (self.generation == "mixed" && self.marker_file == Some("moai.json"))
    }

    pub fn to_json(&self) -> Value {
        let mut v = json!({
            "generation": self.generation,
            "moai_dir": self.moai_dir,
            "go_markers": self.go_markers,
            "rust_marker": self.rust_marker,
            "interrupted": self.interrupted,
            "entries": self.entries,
            "legacy_root": self.legacy_root.then_some(crate::PROJECT_STATE_DIR),
            "reason": self.reason,
        });
        // Only a `rust-first` verdict carries the key, so every other verdict's JSON is unchanged.
        if self.generation == "rust-first" {
            v["go_retire_pending"] = json!(self.go_retire_pending);
        }
        // Likewise `marker_file` appears only when a marker exists.
        if let Some(file) = self.marker_file {
            v["marker_file"] = json!(file);
        }
        v
    }
}

/// A regular file at `root/parts…`, reached without following any link.
pub(crate) fn regular_file(root: &Path, parts: &[&str]) -> Option<fs::Metadata> {
    let mut path = root.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        path.push(part);
        // `symlink_metadata` describes a link as a link, so neither `is_file` nor `is_dir`
        // below accepts one: a link at any step ends the walk (mutant K4 showed a separate
        // `is_symlink` check changed nothing).
        let meta = fs::symlink_metadata(&path).ok()?;
        let last = i + 1 == parts.len();
        if last {
            return meta.is_file().then_some(meta);
        }
        if !meta.is_dir() {
            return None;
        }
    }
    None
}

pub(crate) fn read_limited(root: &Path, parts: &[&str], limit: u64) -> Option<Vec<u8>> {
    let meta = regular_file(root, parts)?;
    if meta.len() > limit {
        return None;
    }
    let mut path = root.to_path_buf();
    path.extend(parts);
    fs::read(path).ok()
}

/// `system.yaml` names the Go version under a top-level `moai:` block.
fn system_yaml_has_version(text: &str) -> bool {
    let mut in_moai = false;
    for line in text.lines() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            in_moai = line.trim_end() == "moai:";
            continue;
        }
        if in_moai && line.trim_start().starts_with("version:") {
            return true;
        }
    }
    false
}

fn go_markers(moai: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if regular_file(moai, &["manifest.json"]).is_some() {
        found.push(format!("{MOAI_DIR}/manifest.json"));
    }
    if regular_file(moai, &["config", "config.yaml"]).is_some() {
        found.push(format!("{MOAI_DIR}/config/config.yaml"));
    }
    let system = ["config", "sections", "system.yaml"];
    if read_limited(moai, &system, SYSTEM_YAML_LIMIT)
        .and_then(|b| String::from_utf8(b).ok())
        .is_some_and(|t| system_yaml_has_version(&t))
    {
        found.push(format!("{MOAI_DIR}/config/sections/system.yaml"));
    }
    found
}

/// What one marker file says (`.moai/moai-cli.json` or `.moai/moai.json`): `valid`, `absent`, `newer` or `unreadable`; `schema-2` too when
/// `accept` is [`HOME_MARKER_SCHEMA`] (HOME only). Old builds read schema 2 as `newer` and
/// refuse it. `schema` is the number found for `valid`, `schema-2` and `newer`.
struct OneMarker {
    status: &'static str,
    schema: Option<u64>,
}

/// Read `moai/<name>` and demand `generation` as its generation: `moai-cli.json` carries
/// `"moai-cli"`, `moai.json` carries `"moai"` and no other pairing is a marker. A file that is
/// not a regular file (a link, a folder, a FIFO) is `unreadable` and never opened. `Absent`
/// follows the old rule for the old name (any failed `lstat`) and only a missing name for the
/// new one, so a name that exists but cannot be examined still decides.
fn read_one_marker(moai: &Path, name: &str, generation: &str, accept: u64) -> OneMarker {
    let unreadable = OneMarker {
        status: "unreadable",
        schema: None,
    };
    match fs::symlink_metadata(moai.join(name)) {
        Err(e) if name == LEGACY_MARKER || e.kind() == std::io::ErrorKind::NotFound => {
            return OneMarker {
                status: "absent",
                schema: None,
            }
        }
        Err(_) => return unreadable,
        Ok(m) if !m.is_file() => return unreadable,
        Ok(_) => {}
    }
    let Some(bytes) = read_limited(moai, &[name], MARKER_LIMIT) else {
        return unreadable;
    };
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(&bytes) else {
        return unreadable;
    };
    if map.get("generation").and_then(Value::as_str) != Some(generation) {
        return unreadable;
    }
    match map.get("schema_version").and_then(Value::as_u64) {
        Some(MARKER_SCHEMA) => OneMarker {
            status: "valid",
            schema: Some(MARKER_SCHEMA),
        },
        Some(HOME_MARKER_SCHEMA) if accept >= HOME_MARKER_SCHEMA => OneMarker {
            status: "schema-2",
            schema: Some(HOME_MARKER_SCHEMA),
        },
        Some(v) if v > MARKER_SCHEMA => OneMarker {
            status: "newer",
            schema: Some(v),
        },
        _ => unreadable,
    }
}

/// The decided marker of a `.moai/`: its status string, the file that decided it, and, when the
/// two names disagree, why (#2871 marker rename, leader decision 6886824285 item 2).
struct Marker {
    status: &'static str,
    file: Option<&'static str>,
    conflict: Option<String>,
}

/// Read both marker names; reads only, nothing is renamed, rewritten or deleted.
///
/// - `moai.json` present (any `lstat` answer but "not found"): it alone decides. The old file is
///   never a fallback for it.
/// - `moai.json` absent: `moai-cli.json` decides, exactly as before the rename.
/// - Both present and the new one readable: the new one decides unless the old one is `newer`
///   or carries a higher schema than the new one (`markers disagree`, refused). An old
///   schema 1 beside a new schema 2 is the expected pair of a HOME install, and an unreadable
///   old file beside a good new one is ignored.
fn rust_marker(moai: &Path, accept: u64) -> Marker {
    let new = read_one_marker(moai, NEW_MARKER, NEW_GENERATION, accept);
    let old = read_one_marker(moai, LEGACY_MARKER, LEGACY_GENERATION, accept);
    if new.status == "absent" {
        return Marker {
            status: old.status,
            file: (old.status != "absent").then_some(LEGACY_MARKER),
            conflict: None,
        };
    }
    let decided = |conflict: Option<String>| Marker {
        status: if conflict.is_some() {
            "newer"
        } else {
            new.status
        },
        file: Some(NEW_MARKER),
        conflict,
    };
    if !matches!(new.status, "valid" | "schema-2") {
        return decided(None);
    }
    let new_schema = new.schema.unwrap_or(MARKER_SCHEMA);
    let disagrees = old.status == "newer"
        || (matches!(old.status, "valid" | "schema-2") && old.schema.unwrap_or(0) > new_schema);
    if disagrees {
        // Both files carry a schema here (`newer`, `valid` and `schema-2` all do).
        let old_schema = old.schema.unwrap_or(0);
        return decided(Some(format!(
            "markers disagree: {LEGACY_MARKER} is schema {old_schema} and {NEW_MARKER} is schema \
             {new_schema}; this build leaves both alone"
        )));
    }
    decided(None)
}

/// A UTC stamp `YYYYMMDDTHHMMSSZ`, the only suffix a backup or apply name carries.
pub fn utc_stamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 16
        && b[8] == b'T'
        && b[15] == b'Z'
        && b[..8].iter().chain(&b[9..15]).all(u8::is_ascii_digit)
}

/// `.moai-backup` or `.moai-backup-<UTC>`, and nothing else (not the Go `.moai-backups`).
pub fn go_backup_name(name: &str) -> bool {
    name == GO_BACKUP
        || name
            .strip_prefix(GO_BACKUP)
            .and_then(|r| r.strip_prefix('-'))
            .is_some_and(utc_stamp)
}

/// The newest Go backup folder directly under `root` that is a real folder, not a link (#2936
/// S1g): `go-state-apply` keeps the Go `.moai/` whole there, so a reader that wants a Go file the
/// move took away looks inside it. `.moai-backup` sorts before every `.moai-backup-<UTC>`, so the
/// last name is the most recent one. Only read: a caller never writes below it.
pub fn latest_go_backup(root: &Path) -> Option<PathBuf> {
    go_backups(root)
        .into_iter()
        .rev()
        .map(|name| root.join(name))
        .find(|path| fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()))
}

/// The Go backups directly under `root`, whatever each entry is, sorted.
fn go_backups(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(root)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| go_backup_name(n))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// `.moai/backups/<UTC>/go-state-receipt.json` exists as a regular file: this `.moai/` is the
/// one a go-state apply made (or a revert has not finished leaving).
fn holds_go_state_receipt(moai: &Path) -> bool {
    go_state_receipts(moai)
        .iter()
        .any(|receipt| !receipt_reverted(receipt))
}

/// Every `.moai/backups/<UTC>/go-state-receipt.json` that exists as a regular file, whatever
/// it says.
fn go_state_receipts(moai: &Path) -> Vec<PathBuf> {
    fs::read_dir(moai.join("backups"))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| utc_stamp(n))
                .filter(|n| regular_file(moai, &["backups", n, GO_STATE_RECEIPT]).is_some())
                .map(|n| moai.join("backups").join(n).join(GO_STATE_RECEIPT))
                .collect()
        })
        .unwrap_or_default()
}

/// A receipt whose `state` says `reverted` is a finished undo: it no longer marks a migration
/// stopped midway. A receipt that cannot be read or is above [`GO_STATE_RECEIPT_MAX`] counts as
/// still open. The read stops one byte past the limit, so a file that grew after a size check
/// is never read whole.
fn receipt_reverted(path: &Path) -> bool {
    use std::io::Read;
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let mut bytes = Vec::new();
    if file
        .take(GO_STATE_RECEIPT_MAX + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > GO_STATE_RECEIPT_MAX
    {
        return false;
    }
    serde_json::from_slice::<Value>(&bytes).is_ok_and(|v| v["state"] == "reverted")
}

/// Classify `root/.moai` (design 6854765655 §2). Reads only. A project's `.moai/` that holds
/// only a real `specs/` folder reads as absent ([`specs_only`]).
pub fn classify(root: &Path) -> Classified {
    classify_inner(root, go_markers, MARKER_SCHEMA, true)
}

/// The same verdict table over `root/.moai` with another set of Go markers: the HOME state
/// folder `~/.moai` has different Go files than a project's (#2723 design 6860356009 §2,
/// #2725 rev2 — one table and one set of rules for both). `go` returns the markers found,
/// as paths relative to `root`. The specs-only rule of [`classify`] is a project rule and does
/// not apply here.
pub fn classify_with(root: &Path, go: fn(&Path) -> Vec<String>) -> Classified {
    classify_inner(root, go, MARKER_SCHEMA, false)
}

/// The project's shared SPECs folder inside `.moai/` (SDD, decision U-A): git-tracked, so a
/// fresh clone of a repository that tracks its SPECs has it without any MoAI state.
pub const SPECS_DIR: &str = "specs";

/// `moai` (a project's `.moai/`) is a real folder whose only entry (besides a Finder
/// `.DS_Store` file) is a real `specs/` folder:
/// what a fresh clone of a repository that tracks its SPECs has. SDD B1 (leader decision
/// 2026-11-17): it is no MoAI state, so [`classify`] reads it like an absent `.moai/` (verdict
/// `none` when nothing else is there, never `unknown`), and writing a SPEC never changes a
/// project's verdict. A link is never followed: a linked `.moai/` or `specs/` is not this.
pub fn specs_only(moai: &Path) -> bool {
    if !fs::symlink_metadata(moai).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    let Ok(entries) = fs::read_dir(moai) else {
        return false;
    };
    let mut names = Vec::new();
    for e in entries {
        let Ok(e) = e else {
            return false;
        };
        // Finder's `.DS_Store` (a regular file) is no state (RB1 N-c).
        if e.file_name() == ".DS_Store" && e.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        names.push(e.file_name());
        if names.len() > 1 {
            return false;
        }
    }
    names.len() == 1
        && names[0] == SPECS_DIR
        && fs::symlink_metadata(moai.join(SPECS_DIR)).is_ok_and(|m| m.is_dir())
}

/// SPEC-20261121-project-state-move REQ-1: a project's `.moai/` that is a real folder whose
/// first-level names are all names the team keeps in git ([`KEPT`]), with no generation marker,
/// no Go marker and no unfinished go-state receipt, holds no machine state of either generation.
/// It reads like an absent `.moai/` (verdict `none`), and a new project adopts it in place.
/// Besides the kept names it may hold a real `backups/` folder (git ignores it; an earlier
/// undo leaves it), the real [`LOCAL_DIR`] folder of this machine's output (git ignores it
/// too) and Finder's `.DS_Store`. At least one kept name or the local folder must be there: an
/// empty folder keeps its own verdict. Without a kept name, the local folder beside `backups/`
/// counts only when that folder holds a go-state receipt, so a flaky record, which adds the
/// local folder, changes no verdict (SPEC-20261126-tracked-state-move REQ-11, REQ-12). A link,
/// a kept name of the wrong type or an unlisted name anywhere keeps the folder as it is read
/// today. [`specs_only`] is the narrower case.
pub fn kept_only(moai: &Path) -> bool {
    if !fs::symlink_metadata(moai).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    let Ok(entries) = fs::read_dir(moai) else {
        return false;
    };
    let mut kept = 0;
    let mut local = false;
    let mut backups = false;
    for e in entries {
        let Ok(e) = e else {
            return false;
        };
        let Ok(kind) = e.file_type() else {
            return false;
        };
        let name = e.file_name();
        let Some(name) = name.to_str() else {
            return false;
        };
        if name == ".DS_Store" && kind.is_file() {
            continue;
        }
        if name == "backups" && kind.is_dir() {
            backups = true;
            continue;
        }
        // The entry's own type: a link named like the local folder is not one.
        if name == LOCAL_DIR && kind.is_dir() {
            local = true;
            continue;
        }
        let listed = KEPT.iter().find_map(|k| {
            let folder = k.ends_with('/');
            (k.trim_end_matches('/') == name).then_some(folder)
        });
        let is_marker = name == RUST_MARKER || name == LEGACY_MARKER;
        match listed {
            Some(folder)
                if !is_marker && (kind.is_dir() == folder) && (folder || kind.is_file()) =>
            {
                kept += 1
            }
            _ => return false,
        }
    }
    // @cc:careful a flaky record adds the local folder: beside `backups/` with no receipt it
    // must not turn the folder's verdict into `none`.
    let local_counts = local && (!backups || !go_state_receipts(moai).is_empty());
    (kept > 0 || local_counts) && go_markers(moai).is_empty() && !holds_go_state_receipt(moai)
}

/// The HOME verdict (#2871 I2 R1): the table above with the HOME's Go markers, plus one row —
/// a schema-2 marker is `rust-first`, Go markers or not; the Go markers found are reported as
/// `go_retire_pending` and nothing moves. A HOME without a schema-2 marker gets exactly the
/// verdict of [`classify_with`] (`mixed` stays for schema 1). The way to the layout root
/// ([`crate::home_layout::RUST_HOME_LAYOUT`]) must be real folders, or the verdict is `refuse`.
pub fn classify_home(home: &Path) -> Classified {
    classify_inner(
        home,
        crate::home_state::home_go_markers,
        HOME_MARKER_SCHEMA,
        false,
    )
}

fn classify_inner(
    root: &Path,
    go: fn(&Path) -> Vec<String>,
    accept: u64,
    specs_as_absent: bool,
) -> Classified {
    let go_markers = go;
    let moai = root.join(MOAI_DIR);
    let moai_dir = match fs::symlink_metadata(&moai) {
        Err(_) => "absent",
        Ok(m) if m.file_type().is_symlink() => "link",
        Ok(_) if specs_as_absent && (specs_only(&moai) || kept_only(&moai)) => "absent",
        Ok(m) if m.is_dir() => "folder",
        Ok(_) => "other",
    };
    // @cc:careful `specs_as_absent` is true only for the project verdict ([`classify`]); the HOME
    // verdicts must make no call on the earlier folder (SPEC-20261123-home-state-retire REQ-18).
    let legacy_root = specs_as_absent
        && regular_file(root, &[crate::PROJECT_STATE_DIR, "project.yaml"]).is_some();
    let (go, found, entries) = if moai_dir == "folder" {
        let entries = fs::read_dir(&moai).map(|rd| rd.count() as u64).unwrap_or(0);
        (go_markers(&moai), rust_marker(&moai, accept), entries)
    } else {
        (
            Vec::new(),
            Marker {
                status: "absent",
                file: None,
                conflict: None,
            },
            0,
        )
    };
    let marker = found.status;
    // The file that decided, for the reasons below.
    let decided_by = found.file.unwrap_or(NEW_MARKER);
    // #2696: a go-state apply renames the Go folder to a backup, makes a new `.moai/` holding
    // its receipt and writes the marker last; a revert removes the marker first. A backup
    // beside a `.moai` that is missing, or that is the apply's own folder without a valid
    // marker, is a migration stopped midway in either direction. A backup beside the Go
    // folder or beside any other `.moai/` is not (a finished revert, or the user's folder).
    let backups = go_backups(root);
    // #2696 C4a: the earlier-root move has no Go backup, so its own `.moai/` holding a receipt
    // without a valid marker is a stopped migration by itself.
    let stopped = marker != "valid"
        && marker != "schema-2"
        && ((!backups.is_empty() && moai_dir == "absent")
            || (moai_dir == "folder" && holds_go_state_receipt(&moai)));
    let interrupted = if stopped {
        if backups.is_empty() {
            vec![MOAI_DIR.to_string()]
        } else {
            backups
        }
    } else {
        Vec::new()
    };
    let (generation, reason) = if stopped {
        (
            "interrupted",
            format!(
                "a go-state migration stopped midway ({} and a .moai that is not this \
                 generation's); run go-state-revert-plan before anything else",
                interrupted.join(", ")
            ),
        )
    } else {
        match moai_dir {
            "absent" => ("none", "no .moai/ here".to_string()),
            "link" => ("refuse", ".moai is a link; it is never followed".to_string()),
            "other" => ("refuse", ".moai is neither a folder nor a link".to_string()),
            _ => match (marker, go.is_empty()) {
                ("newer", _) => (
                    "refuse",
                    found.conflict.clone().unwrap_or_else(|| {
                        format!(
                            "{MOAI_DIR}/{decided_by} is from a newer moai; this build leaves it alone"
                        )
                    }),
                ),
                ("unreadable", _) => (
                    "refuse",
                    format!("{MOAI_DIR}/{decided_by} is not a marker this build can read"),
                ),
                ("schema-2", _) => match crate::home_layout::check_root_in(
                    crate::home_layout::RUST_HOME_LAYOUT,
                    root,
                ) {
                    Ok(()) => (
                        "rust-first",
                        "this generation's HOME; Go items stay until they retire".to_string(),
                    ),
                    Err(e) => ("refuse", e),
                },
                ("valid", true) => ("rust", "this generation's state".to_string()),
                ("valid", false) => (
                    "mixed",
                    format!(
                        "both the Rust marker and Go markers ({}) are present; nothing moves until the user decides",
                        go.join(", ")
                    ),
                ),
                (_, false) => (
                    "go",
                    format!("Go-generation state ({}); offer the migration preview", go.join(", ")),
                ),
                (_, true) if entries == 0 => ("empty", "an empty .moai/ folder".to_string()),
                (_, true) => (
                    "unknown",
                    format!(
                        ".moai/ holds {entries} entries but no generation marker; nothing moves until the user decides"
                    ),
                ),
            },
        }
    };
    Classified {
        generation,
        moai_dir,
        go_retire_pending: if generation == "rust-first" {
            go.clone()
        } else {
            Vec::new()
        },
        go_markers: go,
        rust_marker: marker,
        marker_file: found.file,
        interrupted,
        entries,
        legacy_root,
        reason,
    }
}

/// What an `unknown` verdict (a `.moai/` that holds files and no marker, none of them Go
/// markers) means for the folder being resolved.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unknown {
    /// Ours: a project's tracked part of a worktree (SPECs, evals, `project.yaml`) or a git
    /// common folder, where no other tool writes.
    Ours,
    /// Ours only when every first-level name is one this generation writes (a HOME that a
    /// writer started before any marker); any other name may belong to another tool, such as a
    /// Go HOME whose items [`crate::home_state::home_go_markers`] does not list.
    OnlyRustNames,
}

/// First-level names under a HOME's `.moai` that this generation writes and
/// [`crate::home_layout::HOME_TABLE`] does not list. The slice that owns the HOME move adds them
/// to the table; until then they must not make the HOME look foreign.
const RUST_NAMES_NOT_IN_THE_TABLE: &[&str] = &["build", "edit-diagnostics"];

/// Every entry directly inside `moai` is a name this generation writes (a marker name, a
/// `Writes` row of the HOME table, or one of [`RUST_NAMES_NOT_IN_THE_TABLE`]); Finder's
/// `.DS_Store` is ignored. An unreadable folder answers no.
fn only_rust_names(moai: &Path) -> bool {
    let Ok(entries) = fs::read_dir(moai) else {
        return false;
    };
    entries.into_iter().all(|e| {
        let Ok(e) = e else {
            return false;
        };
        let name = e.file_name();
        let Some(name) = name.to_str() else {
            return false;
        };
        name == ".DS_Store"
            || is_marker_name(name)
            || RUST_NAMES_NOT_IN_THE_TABLE.contains(&name)
            || crate::home_layout::lookup(name)
                .is_some_and(|row| row.rust == crate::home_layout::RustUse::Writes)
    })
}

/// The one rule of the three resolvers ([`dir`], [`crate::home_root::dir`],
/// [`crate::clone_root::dir`]; SPEC-20261121-path-root-moai-default): does `root` resolve to
/// `.moai`? `generation` is the verdict of the classification of `root/.moai`.
///
/// | verdict | earlier folder present | answer |
/// | --- | --- | --- |
/// | `rust`, `rust-first` | either | `.moai` |
/// | `none`, `empty` | no | `.moai` |
/// | `unknown` | no | `.moai` when [`Unknown`] says so, else the earlier folder |
/// | `none`, `empty`, `unknown` | yes | `.moai-cli` (a legacy tree keeps every path it had) |
/// | `go`, `mixed`, `interrupted`, `refuse` | either | `.moai-cli` (Go's folder is never written) |
///
/// One exception, made by the caller and not by this rule: the project resolver [`dir`] passes a
/// `mixed` verdict whose marker is a valid `moai.json` as `rust`, so that case answers `.moai`
/// with or without the earlier folder (SPEC-20261121-resurrected-marker REQ-9). The HOME and
/// clone resolvers pass the verdict as it is.
///
/// The earlier folder is present when `root/<earlier>` exists in any form; a link counts and
/// is never followed. A tree that a writer started on `.moai` before any marker (its entries make
/// the verdict `unknown`) must keep resolving to `.moai`, or the state it just wrote would be
/// stranded; that is why only a foreign-looking HOME falls back. Reads only.
pub(crate) fn resolves_to_moai(
    generation: &str,
    root: &Path,
    earlier: &str,
    unknown: Unknown,
) -> bool {
    let earlier_absent = || fs::symlink_metadata(root.join(earlier)).is_err();
    match generation {
        "rust" | "rust-first" => true,
        "none" | "empty" => earlier_absent(),
        "unknown" => {
            earlier_absent() && (unknown == Unknown::Ours || only_rust_names(&root.join(MOAI_DIR)))
        }
        _ => false,
    }
}

/// The project-relative folder that holds `root`'s state now (#2725 S2b): `.moai` once
/// [`classify`] says `rust`, or when the project has no earlier `.moai-cli` and no Go state
/// ([`resolves_to_moai`]); otherwise the earlier `.moai-cli` (decision D7: both are read, one
/// writes). A `mixed` verdict whose marker is a valid `moai.json` (git brought Go markers back
/// beside it) counts as `rust` ([`Classified::rust_owned`]); the verdict name stays `mixed`.
/// A project that has `.moai-cli` and no valid marker keeps exactly the paths it had
/// before, and a new project, a worktree without a marker included, never gets `.moai-cli`
/// from this function.
pub fn dir(root: &Path) -> &'static str {
    let classified = classify(root);
    // SPEC-20261121-resurrected-marker: a valid `moai.json` beside Go markers that git brought
    // back owns the project, so it resolves like the verdict `rust`.
    let generation = if classified.rust_owned() {
        "rust"
    } else {
        classified.generation
    };
    if resolves_to_moai(generation, root, crate::PROJECT_STATE_DIR, Unknown::Ours) {
        MOAI_DIR
    } else {
        crate::PROJECT_STATE_DIR
    }
}

/// #2696 C2b: a project with no MoAI state at all — verdict `none` (no `.moai` of any kind,
/// no stopped migration) and no earlier `.moai-cli` — starts on this generation's folder.
pub fn is_new_project(root: &Path) -> bool {
    fs::symlink_metadata(root.join(crate::PROJECT_STATE_DIR)).is_err()
        && classify(root).generation == "none"
}

/// The folder a writer that creates state uses: `.moai` for a new project (which
/// [`adopt_new`] then marks), otherwise [`dir`]. A preview and its apply both ask this, so the
/// path the user approved is the path written.
pub fn create_dir(root: &Path) -> &'static str {
    if is_new_project(root) {
        MOAI_DIR
    } else {
        dir(root)
    }
}

/// The marker this generation writes last (decision D1), with `extra` fields beside the two
/// that [`classify`] reads.
pub fn marker_bytes(created_by: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let mut map = serde_json::Map::new();
    map.insert("schema_version".into(), json!(MARKER_SCHEMA));
    map.insert("generation".into(), json!(NEW_GENERATION));
    map.insert(
        "created_by".into(),
        json!(format!("moai-cli {} {created_by}", crate::BUILD_VERSION)),
    );
    for (k, v) in extra {
        map.insert((*k).into(), json!(v));
    }
    let mut bytes = serde_json::to_vec_pretty(&Value::Object(map)).expect("marker encodes");
    bytes.push(b'\n');
    bytes
}

/// The bytes of a schema-2 HOME marker (#2871 U3c, user decision D-M1): the two fields
/// [`classify_home`] reads, who wrote it and the stamp of the install it closes. No production
/// code calls this since the mover was removed (SPEC-20261123-home-state-retire, REQ-24); the
/// tests use it to build the HOME an earlier build's install left.
pub fn home_marker_bytes(created_by: &str, stamp: &str) -> Vec<u8> {
    let mut map = serde_json::Map::new();
    map.insert("schema_version".into(), json!(HOME_MARKER_SCHEMA));
    map.insert("generation".into(), json!(NEW_GENERATION));
    map.insert(
        "created_by".into(),
        json!(format!("moai-cli {} {created_by}", crate::BUILD_VERSION)),
    );
    map.insert("install_stamp".into(), json!(stamp));
    let mut bytes = serde_json::to_vec_pretty(&Value::Object(map)).expect("marker encodes");
    bytes.push(b'\n');
    bytes
}

/// Make a new project's `.moai/` and its marker (#2696 C2b), so every later read and write
/// resolves to `.moai`. Does nothing for any other project and says whether it wrote. The
/// folder is created exclusively and the marker published without overwriting. A `.moai/`
/// that holds only the project's SPECs ([`specs_only`]) is kept and gets the marker.
pub fn adopt_new(root: &Path, created_by: &str) -> Result<bool, String> {
    if !is_new_project(root) {
        return Ok(false);
    }
    if !specs_only(&root.join(MOAI_DIR)) && !kept_only(&root.join(MOAI_DIR)) {
        fs::create_dir(root.join(MOAI_DIR))
            .map_err(|_| format!("{MOAI_DIR}: folder create failed"))?;
    }
    crate::apply::publish_exclusive(
        &root.join(MOAI_DIR).join(RUST_MARKER),
        &marker_bytes(created_by, &[]),
    )?;
    Ok(true)
}

/// `root/<dir(root)>/<sub>`; an empty `sub` is the folder itself.
pub fn path(root: &Path, sub: &str) -> std::path::PathBuf {
    let base = root.join(dir(root));
    if sub.is_empty() {
        base
    } else {
        base.join(sub)
    }
}

/// `<dir(root)>/<sub>`, the project-relative spelling receipts and outputs record.
pub fn rel(root: &Path, sub: &str) -> String {
    if sub.is_empty() {
        dir(root).to_string()
    } else {
        format!("{}/{sub}", dir(root))
    }
}

/// What the team keeps in git under the state folder (SPEC-20261120-moai-layout, REQ-1): the
/// profile, the two generation markers (a fresh checkout classifies the folder by them), the
/// generation manifests and workflows, the team's own `config/`, `decisions/` and `docs/`, the
/// SPECs, the project's development scripts in `tools/` and its evaluation sets in `evals/`.
/// A name ending in `/` is a folder. The order is the order of the managed `.gitignore` block's
/// `!` lines: the first nine keep the places they had before the layout rule, the last two
/// follow them.
pub const KEPT: [&str; 11] = [
    "project.yaml",
    "moai-cli.json",
    "moai.json",
    "manifests/",
    "workflows/",
    "config/",
    "decisions/",
    "docs/",
    "specs/",
    "tools/",
    "evals/",
];

/// The kept folders whose content the managed `.gitignore` block does not allow whole
/// (SPEC-20261127-state-kept-narrowing): per folder, the one pattern (relative to the folder) that
/// is allowed back after the block ignores what is directly inside it. `manifests/` holds the
/// `.json` files Rust writes, `workflows/` the generated sub-folders (a flat file there is an
/// earlier generation's) and `decisions/` the `.jsonl` run logs. Only the block reads this list:
/// [`KEPT`] stays the list of first-level names that [`is_kept`], the classifier and go-state read,
/// and every name here is also in it.
pub const KEPT_NARROW: [(&str, &str); 3] = [
    ("manifests", "*.json"),
    ("workflows", "*/"),
    ("decisions", "*.jsonl"),
];

/// The kinds of machine output the folder holds today. Each lives under `local/`, which git
/// ignores, so a new worktree does not carry a copy of it. The list names what exists; a kind
/// that is not in [`KEPT`] is local to the machine whether or not it is listed here.
pub const LOCAL_KINDS: [&str; 15] = [
    "receipts",
    "backups",
    "index",
    "logs",
    "state",
    "cache",
    "forge",
    "messages",
    "archive",
    "evidence",
    "imports",
    "settings-backups",
    "lane-stop-hook",
    "project-skill-rollback",
    "statusline.local.yaml",
];

/// The places a host reads its own files, which the layout never moves: the instruction file, the
/// two hosts' folders and the issue templates this tool writes.
pub const HOST_OWNED: [&str; 4] = ["AGENTS.md", ".claude", ".codex", ".github/ISSUE_TEMPLATE"];

/// The folder of the machine's own output under the state folder.
pub const LOCAL_DIR: &str = "local";

/// Whether `name` (with or without its trailing `/`) is one of the kinds the team keeps in git.
pub fn is_kept(name: &str) -> bool {
    let name = name.trim_end_matches('/');
    KEPT.iter().any(|k| k.trim_end_matches('/') == name)
}

/// `<state>/local/<kind>`: where a local kind lives (REQ-2).
pub fn local_path(root: &Path, kind: &str) -> std::path::PathBuf {
    path(root, LOCAL_DIR).join(kind)
}

/// `<state>/<kind>`: where an earlier project kept the kind (REQ-2).
pub fn earlier_path(root: &Path, kind: &str) -> std::path::PathBuf {
    path(root, kind)
}

/// Where a writer creates the kind (REQ-6): always the new place.
pub fn write_path(root: &Path, kind: &str) -> std::path::PathBuf {
    local_path(root, kind)
}

/// Where a reader finds the kind (REQ-5, REQ-10): `local/<kind>` when it exists, else the earlier
/// `<state>/<kind>`, else `None` (the kind is absent). A link counts as existing, a dangling
/// one too, so the reader never silently skips to the other place past a broken link.
pub fn read_path(root: &Path, kind: &str) -> Option<std::path::PathBuf> {
    [local_path(root, kind), earlier_path(root, kind)]
        .into_iter()
        .find(|p| fs::symlink_metadata(p).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }

    const MARKER_V1: &str = r#"{"schema_version":1,"generation":"moai-cli","created_by":"moai-cli test","project_id":"p"}"#;
    const SYSTEM_YAML: &str = "# System\nmoai:\n  # MoAI-ADK version\n  version: \"2.4.0\"\n";

    fn verdict(setup: impl FnOnce(&Path)) -> Classified {
        let tmp = tempfile::tempdir().unwrap();
        setup(tmp.path());
        classify(tmp.path())
    }

    #[test]
    fn every_row_of_the_design_table() {
        assert_eq!(verdict(|_| {}).generation, "none");
        assert_eq!(
            verdict(|r| fs::create_dir(r.join(".moai")).unwrap()).generation,
            "empty"
        );
        assert_eq!(
            verdict(|r| write(r, ".moai/notes.txt", "mine")).generation,
            "unknown"
        );
        assert_eq!(
            verdict(|r| write(r, ".moai/manifest.json", "{}")).generation,
            "go"
        );
        assert_eq!(
            verdict(|r| write(r, ".moai/config/config.yaml", "x: 1\n")).generation,
            "go"
        );
        assert_eq!(
            verdict(|r| write(r, ".moai/config/sections/system.yaml", SYSTEM_YAML)).generation,
            "go"
        );
        assert_eq!(
            verdict(|r| write(r, ".moai/moai-cli.json", MARKER_V1)).generation,
            "rust"
        );
        let mixed = verdict(|r| {
            write(r, ".moai/moai-cli.json", MARKER_V1);
            write(r, ".moai/manifest.json", "{}");
        });
        assert_eq!(mixed.generation, "mixed");
        assert_eq!(mixed.go_markers, vec![".moai/manifest.json".to_string()]);
        assert_eq!(
            verdict(|r| write(r, ".moai", "a file")).generation,
            "refuse"
        );
        let interrupted = verdict(|r| {
            write(r, ".moai-backup/manifest.json", "{}");
            write(
                r,
                ".moai/backups/20261113T150000Z/go-state-receipt.json",
                "{}",
            );
        });
        assert_eq!(interrupted.generation, "interrupted");
        assert_eq!(interrupted.interrupted, vec![".moai-backup".to_string()]);
    }

    /// AUDIT #3125 S2: the newest Go backup that is a real folder; a link, a file, or a name that is
    /// not a backup name never counts, however new it looks.
    #[test]
    fn the_newest_real_go_backup_is_named() {
        let tmp = tempfile::tempdir().unwrap();
        let r = tmp.path();
        assert_eq!(latest_go_backup(r), None);
        for d in [
            ".moai-backup",
            ".moai-backup-20261115T050000Z",
            ".moai-backup-20261116T050000Z",
            ".moai-backups",
            ".moai-backup-old",
        ] {
            fs::create_dir(r.join(d)).unwrap();
        }
        // Newer by name, but a plain file.
        fs::write(r.join(".moai-backup-20261117T000000Z"), "x").unwrap();
        assert_eq!(
            latest_go_backup(r),
            Some(r.join(".moai-backup-20261116T050000Z"))
        );
        #[cfg(unix)]
        {
            // Newer by name, but a link to a folder.
            std::os::unix::fs::symlink(
                r.join(".moai-backup"),
                r.join(".moai-backup-20261118T000000Z"),
            )
            .unwrap();
            assert_eq!(
                latest_go_backup(r),
                Some(r.join(".moai-backup-20261116T050000Z"))
            );
        }
    }

    /// #2696: which Go backups beside which `.moai` mean a stopped migration.
    #[test]
    fn a_go_backup_means_interrupted_only_beside_a_missing_or_unfinished_moai() {
        const RECEIPT: &str = ".moai/backups/20261113T150000Z/go-state-receipt.json";
        let backup = |r: &Path| write(r, ".moai-backup/manifest.json", "{}");
        // Renamed, nothing made yet; and made, marker not yet written (or already removed).
        assert_eq!(verdict(backup).generation, "interrupted");
        let c = verdict(|r| {
            backup(r);
            write(r, RECEIPT, "{}");
        });
        assert_eq!(c.generation, "interrupted");
        // The stamped name counts too; both are listed.
        let c = verdict(|r| {
            backup(r);
            write(r, ".moai-backup-20261113T150000Z/manifest.json", "{}");
        });
        assert_eq!(
            c.interrupted,
            vec![
                ".moai-backup".to_string(),
                ".moai-backup-20261113T150000Z".to_string()
            ]
        );
        // Finished: the marker is valid.
        let c = verdict(|r| {
            backup(r);
            write(r, RECEIPT, "{}");
            write(r, ".moai/moai-cli.json", MARKER_V1);
        });
        assert_eq!((c.generation, c.interrupted.len()), ("rust", 0));
        // Beside the Go folder (a finished revert) or a folder without the receipt.
        let c = verdict(|r| {
            backup(r);
            write(r, ".moai/manifest.json", "{}");
        });
        assert_eq!((c.generation, c.interrupted.len()), ("go", 0));
        let c = verdict(|r| {
            backup(r);
            write(r, ".moai/notes.txt", "mine");
        });
        assert_eq!(c.generation, "unknown");
        // Not backups: the Go tool's plural folder, other suffixes, a receipt not under a stamp.
        for other in [
            ".moai-backups",
            ".moai-backup-old",
            ".moai-backup-20261113T150000",
            ".moai-backup20261113T150000Z",
        ] {
            let c = verdict(|r| write(r, &format!("{other}/x"), "x"));
            assert_eq!(c.generation, "none", "{other}");
        }
        let c = verdict(|r| {
            backup(r);
            write(r, ".moai/backups/latest/go-state-receipt.json", "{}");
        });
        assert_eq!(c.generation, "unknown");
        // #2696 C4a: the earlier-root move has no Go backup; its own `.moai/` holding a receipt
        // and no valid marker is interrupted by itself, and names `.moai`.
        let c = verdict(|r| write(r, RECEIPT, "{}"));
        assert_eq!(
            (c.generation, c.interrupted.clone()),
            ("interrupted", vec![".moai".to_string()])
        );
        let c = verdict(|r| {
            write(r, RECEIPT, "{}");
            write(r, ".moai/moai-cli.json", MARKER_V1);
        });
        assert_eq!(c.generation, "rust");
    }

    /// A receipt of exactly `size` bytes whose `state` is `state`.
    fn receipt_of(state: &str, size: u64) -> String {
        let head = format!(r#"{{"state":"{state}","pad":""#);
        let tail = "\"}";
        let fill = size as usize - head.len() - tail.len();
        format!("{head}{}{tail}", "x".repeat(fill))
    }

    /// B1 of the audit of the project state move: a finished undo leaves a `reverted` receipt, and
    /// a receipt grows with every restored SPEC copy (296,561 bytes for 2,000 of them). Its
    /// `state` is read up to [`GO_STATE_RECEIPT_MAX`], pinned on both sides of the old 256 KiB
    /// limit and of the real one; above the real one the receipt still counts as open.
    #[test]
    fn a_reverted_receipt_is_read_up_to_the_receipt_limit() {
        const RECEIPT: &str = ".moai/backups/20261113T150000Z/go-state-receipt.json";
        let old_limit = 256 * 1024;
        for (size, finished) in [
            (old_limit, true),
            (old_limit + 1, true),
            (296_561, true),
            (GO_STATE_RECEIPT_MAX, true),
            (GO_STATE_RECEIPT_MAX + 1, false),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            write(tmp.path(), RECEIPT, &receipt_of("reverted", size));
            let path = tmp.path().join(RECEIPT);
            assert_eq!(fs::metadata(&path).unwrap().len(), size);
            assert_eq!(receipt_reverted(&path), finished, "{size} bytes");
            // Beside kept names: a finished undo reads as before the move, an open one as stopped.
            write(tmp.path(), ".moai/project.yaml", "name: p\n");
            let c = classify(tmp.path());
            let want = if finished { "none" } else { "interrupted" };
            assert_eq!(c.generation, want, "{size} bytes beside a kept name");
            assert_eq!(kept_only(&tmp.path().join(".moai")), finished, "{size}");
        }
        // The state decides, not the size: a large receipt that is not `reverted` stays open.
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), RECEIPT, &receipt_of("pending", 296_561));
        assert!(!receipt_reverted(&tmp.path().join(RECEIPT)));
        write(tmp.path(), ".moai/project.yaml", "name: p\n");
        assert_eq!(classify(tmp.path()).generation, "interrupted");
    }

    #[test]
    fn utc_stamps_are_exactly_sixteen_characters() {
        assert!(utc_stamp("20261113T150000Z"));
        for bad in [
            "",
            "20261113T150000",
            "20261113T150000ZZ",
            "20261113X150000Z",
            "2026111aT150000Z",
            "20261113T15000aZ",
            "20261113T150000z",
        ] {
            assert!(!utc_stamp(bad), "{bad}");
        }
    }

    #[test]
    fn the_rust_marker_must_be_exactly_this_schema() {
        let marker = |body: &str| verdict(|r| write(r, ".moai/moai-cli.json", body));
        let c = marker(r#"{"schema_version":2,"generation":"moai-cli"}"#);
        assert_eq!((c.generation, c.rust_marker), ("refuse", "newer"));
        for bad in [
            r#"{"schema_version":0,"generation":"moai-cli"}"#,
            r#"{"schema_version":1,"generation":"moai"}"#,
            r#"{"schema_version":1}"#,
            r#"{"schema_version":"1","generation":"moai-cli"}"#,
            "[1]",
            "not json",
        ] {
            let c = marker(bad);
            assert_eq!(
                (c.generation, c.rust_marker),
                ("refuse", "unreadable"),
                "{bad}"
            );
        }
        // A folder named like the marker is not one.
        let c = verdict(|r| fs::create_dir_all(r.join(".moai/moai-cli.json")).unwrap());
        assert_eq!((c.generation, c.rust_marker), ("refuse", "unreadable"));
    }

    #[test]
    fn the_marker_size_limit_is_64_kib() {
        // 65536 bytes: a valid marker padded with spaces still counts; 65537 does not.
        let padded = |len: usize| {
            let mut s = MARKER_V1.to_string();
            while s.len() < len {
                s.push(' ');
            }
            s
        };
        let at = verdict(|r| write(r, ".moai/moai-cli.json", &padded(65536)));
        assert_eq!(at.rust_marker, "valid");
        let over = verdict(|r| write(r, ".moai/moai-cli.json", &padded(65537)));
        assert_eq!(
            (over.generation, over.rust_marker),
            ("refuse", "unreadable")
        );
    }

    #[test]
    fn system_yaml_counts_only_with_a_version_under_moai() {
        for (text, want) in [
            (SYSTEM_YAML, true),
            ("moai:\n  version: 1\n", true),
            ("moai:\n  update_check_frequency: daily\n", false),
            ("other:\n  version: 1\nmoai:\n  name: x\n", false),
            ("version: 1\n", false),
            ("moai:\nnext:\n  version: 1\n", false),
        ] {
            assert_eq!(system_yaml_has_version(text), want, "{text:?}");
        }
        // `config/` is a name the team keeps in git and this file has no version, so it is no Go
        // marker: the folder holds only kept names and reads like an absent one
        // (SPEC-20261121-project-state-move REQ-1), no longer `unknown`.
        let c = verdict(|r| write(r, ".moai/config/sections/system.yaml", "moai:\n  name: x\n"));
        assert_eq!(c.generation, "none");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_never_markers() {
        use std::os::unix::fs::symlink;
        // `.moai` itself a link to a real Rust folder: refused, not followed.
        let c = verdict(|r| {
            write(r, "elsewhere/moai-cli.json", MARKER_V1);
            symlink(r.join("elsewhere"), r.join(".moai")).unwrap();
        });
        assert_eq!((c.generation, c.moai_dir), ("refuse", "link"));
        // A linked marker file or a linked `config` folder is not a marker.
        let c = verdict(|r| {
            write(r, "outside/m.json", MARKER_V1);
            fs::create_dir(r.join(".moai")).unwrap();
            symlink(r.join("outside/m.json"), r.join(".moai/moai-cli.json")).unwrap();
        });
        assert_eq!((c.generation, c.rust_marker), ("refuse", "unreadable"));
        let c = verdict(|r| {
            write(r, "outside/config.yaml", "x: 1\n");
            fs::create_dir(r.join(".moai")).unwrap();
            symlink(r.join("outside"), r.join(".moai/config")).unwrap();
        });
        assert_eq!(c.generation, "unknown");
        assert!(c.go_markers.is_empty());
    }

    const MARKER_V2: &str = r#"{"schema_version":2,"generation":"moai-cli"}"#;
    const ACTIVE: &str = ".moai/state/active-sessions.json";

    fn home_verdict(setup: impl FnOnce(&Path)) -> Classified {
        let tmp = tempfile::tempdir().unwrap();
        setup(tmp.path());
        classify_home(tmp.path())
    }

    /// Every name and its bytes under `root`, links described not followed (a no-write check).
    fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                let m = fs::symlink_metadata(&p).unwrap();
                let rel = p.strip_prefix(root).unwrap().display().to_string();
                if m.is_dir() {
                    stack.push(p);
                    out.push((rel, b"dir".to_vec()));
                } else if m.is_file() {
                    out.push((rel, fs::read(&p).unwrap_or_default()));
                } else {
                    out.push((rel, b"other".to_vec()));
                }
            }
        }
        out.sort();
        out
    }

    /// #2871 U3c: the marker `home-install-apply` writes is the schema-2 marker the HOME verdict
    /// reads, and it carries the install stamp; a project root refuses it as `newer`.
    #[test]
    fn the_home_marker_bytes_make_a_home_rust_first() {
        let bytes = home_marker_bytes("home-install-apply", "20261114T120000Z");
        let text = String::from_utf8(bytes.clone()).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema_version"], json!(HOME_MARKER_SCHEMA));
        assert_eq!(v["generation"], json!(NEW_GENERATION));
        assert_eq!(v["install_stamp"], json!("20261114T120000Z"));
        assert!(v["created_by"]
            .as_str()
            .unwrap()
            .ends_with("home-install-apply"));
        assert!(text.ends_with('\n'));
        let c = home_verdict(|h| {
            fs::create_dir_all(h.join(".moai")).unwrap();
            fs::write(h.join(".moai").join(RUST_MARKER), &bytes).unwrap();
        });
        assert_eq!((c.generation, c.rust_marker), ("rust-first", "schema-2"));
        let project = verdict(|r| {
            fs::create_dir_all(r.join(".moai")).unwrap();
            fs::write(r.join(".moai").join(RUST_MARKER), &bytes).unwrap();
        });
        assert_eq!(project.rust_marker, "newer");
    }

    /// #2871 I2 R1 (D-M1 6876633358): a schema-2 marker on a HOME is this generation first;
    /// the Go markers beside it are reported as retiring, nothing moves.
    #[test]
    fn a_schema_2_home_marker_is_rust_first() {
        let c = home_verdict(|h| {
            write(h, ".moai/moai-cli.json", MARKER_V2);
            write(h, ACTIVE, "[]");
        });
        assert_eq!((c.generation, c.rust_marker), ("rust-first", "schema-2"));
        assert_eq!(c.go_retire_pending, vec![ACTIVE.to_string()]);
        assert_eq!(c.to_json()["go_retire_pending"], json!([ACTIVE]));
        // Rust-first without Go markers too.
        let c = home_verdict(|h| write(h, ".moai/moai-cli.json", MARKER_V2));
        assert_eq!(c.generation, "rust-first");
        assert!(c.go_retire_pending.is_empty());
        // Every HOME without a schema-2 marker keeps its verdict, and its JSON keys.
        for (setup, want) in [
            (Box::new(|_: &Path| {}) as Box<dyn Fn(&Path)>, "none"),
            (
                Box::new(|h: &Path| fs::create_dir(h.join(".moai")).unwrap()),
                "empty",
            ),
            (Box::new(|h: &Path| write(h, ACTIVE, "[]")), "go"),
            (
                Box::new(|h: &Path| write(h, ".moai/moai-cli.json", MARKER_V1)),
                "rust",
            ),
            (
                Box::new(|h: &Path| {
                    write(h, ".moai/moai-cli.json", MARKER_V1);
                    write(h, ACTIVE, "[]");
                }),
                "mixed",
            ),
        ] {
            let c = home_verdict(|h| setup(h));
            assert_eq!(c.generation, want);
            assert!(c.to_json().get("go_retire_pending").is_none(), "{want}");
            let tmp = tempfile::tempdir().unwrap();
            setup(tmp.path());
            assert_eq!(
                classify_home(tmp.path()),
                classify_with(tmp.path(), crate::home_state::home_go_markers),
                "{want}"
            );
        }
        // Projects never read schema 2: an older-style refusal, as before.
        let c = verdict(|r| {
            write(r, ".moai/moai-cli.json", MARKER_V2);
            write(r, ".moai/manifest.json", "{}");
        });
        assert_eq!((c.generation, c.rust_marker), ("refuse", "newer"));
    }

    #[test]
    fn schema_2_home_marker_boundaries() {
        let refused = |c: &Classified, marker: &str| {
            assert_eq!((c.generation, c.rust_marker), ("refuse", marker));
        };
        // Schema 3 is newer than this build.
        refused(
            &home_verdict(|h| {
                write(
                    h,
                    ".moai/moai-cli.json",
                    r#"{"schema_version":3,"generation":"moai-cli"}"#,
                )
            }),
            "newer",
        );
        // 65536 bytes still reads; 65537 does not.
        let padded = |len: usize| {
            let mut s = MARKER_V2.to_string();
            while s.len() < len {
                s.push(' ');
            }
            s
        };
        let at = home_verdict(|h| write(h, ".moai/moai-cli.json", &padded(65536)));
        assert_eq!(at.generation, "rust-first");
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        write(h, ".moai/moai-cli.json", &padded(65537));
        let before = snapshot(h);
        refused(&classify_home(h), "unreadable");
        assert_eq!(snapshot(h), before, "nothing written");
        // A folder in the marker's place.
        refused(
            &home_verdict(|h| fs::create_dir_all(h.join(".moai/moai-cli.json")).unwrap()),
            "unreadable",
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let tmp = tempfile::tempdir().unwrap();
            let h = tmp.path();
            write(h, "outside/m.json", MARKER_V2);
            fs::create_dir(h.join(".moai")).unwrap();
            symlink(h.join("outside/m.json"), h.join(".moai/moai-cli.json")).unwrap();
            let before = snapshot(h);
            refused(&classify_home(h), "unreadable");
            assert_eq!(snapshot(h), before, "nothing written");
            // A FIFO is never opened (opening it would block).
            let tmp = tempfile::tempdir().unwrap();
            let h = tmp.path();
            fs::create_dir(h.join(".moai")).unwrap();
            let status = std::process::Command::new("mkfifo")
                .arg(h.join(".moai/moai-cli.json"))
                .status()
                .unwrap();
            assert!(status.success());
            let before = snapshot(h);
            refused(&classify_home(h), "unreadable");
            assert_eq!(snapshot(h), before, "nothing written");
            // A linked `.moai` holding a schema-2 marker is not followed.
            let c = home_verdict(|h| {
                write(h, "elsewhere/moai-cli.json", MARKER_V2);
                symlink(h.join("elsewhere"), h.join(".moai")).unwrap();
            });
            assert_eq!((c.generation, c.moai_dir), ("refuse", "link"));
        }
    }

    /// The secret Go marker is seen by its metadata only: a 0o000 `credentials.yaml` beside a
    /// schema-2 marker is listed, never opened.
    #[cfg(unix)]
    #[test]
    fn home_classification_never_opens_secret_files() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        write(h, ".moai/moai-cli.json", MARKER_V2);
        write(h, ".moai/credentials.yaml", "token: x\n");
        let secret = h.join(".moai/credentials.yaml");
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
        let c = classify_home(h);
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(c.generation, "rust-first");
        assert_eq!(
            c.go_retire_pending,
            vec![".moai/credentials.yaml".to_string()]
        );
    }

    // ---- #2871 marker rename, PR-A: read both names, write unchanged ----

    /// Both file names with the generation each one is paired with.
    const NAMES: [(&str, &str); 2] = [("moai-cli.json", "moai-cli"), ("moai.json", "moai")];

    fn body(generation: &str, schema: u64) -> String {
        format!(r#"{{"schema_version":{schema},"generation":"{generation}"}}"#)
    }

    fn put(root: &Path, name: &str, text: &str) {
        write(root, &format!(".moai/{name}"), text);
    }

    fn padded(text: &str, len: usize) -> String {
        let mut s = text.to_string();
        while s.len() < len {
            s.push(' ');
        }
        s
    }

    /// Project and HOME verdicts of the same setup: `(generation, rust_marker, marker_file)`.
    fn both(setup: impl Fn(&Path)) -> [(&'static str, &'static str, Option<&'static str>); 2] {
        let p = verdict(&setup);
        let h = home_verdict(&setup);
        [
            (p.generation, p.rust_marker, p.marker_file),
            (h.generation, h.rust_marker, h.marker_file),
        ]
    }

    #[test]
    fn the_marker_names_and_generations_are_pinned() {
        assert_eq!(RUST_MARKER, "moai.json", "writers write the new name");
        assert_eq!((NEW_MARKER, NEW_GENERATION), ("moai.json", "moai"));
        assert_eq!(
            (LEGACY_MARKER, LEGACY_GENERATION),
            ("moai-cli.json", "moai-cli")
        );
        for name in ["moai.json", "moai-cli.json", "MOAI.JSON", "Moai-Cli.Json"] {
            assert!(is_marker_name(name), "{name}");
        }
        for name in [
            "moai.json.bak",
            "moai",
            "moai-json",
            "xmoai.json",
            "",
            "moai.json ",
        ] {
            assert!(!is_marker_name(name), "{name:?}");
        }
        // The bytes a writer produces carry the new pair, and read back as a valid marker.
        let v: Value = serde_json::from_slice(&marker_bytes("t", &[])).unwrap();
        assert_eq!(v["generation"], json!("moai"));
        assert_eq!(v["schema_version"], json!(MARKER_SCHEMA));
        let c = verdict(|r| {
            put(
                r,
                RUST_MARKER,
                &String::from_utf8(marker_bytes("t", &[])).unwrap(),
            )
        });
        assert_eq!((c.generation, c.marker_file), ("rust", Some("moai.json")));
    }

    /// A new project gets `.moai/moai.json` with `"moai"` and no `moai-cli.json`; an old-name
    /// marker beside it (not a new project: `.moai` exists) is read, and left byte for byte.
    #[test]
    fn adopt_new_writes_only_the_new_name() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(adopt_new(tmp.path(), "test").unwrap());
        let moai = tmp.path().join(".moai");
        assert!(moai.join("moai.json").is_file());
        assert!(fs::symlink_metadata(moai.join("moai-cli.json")).is_err());
        let v: Value = serde_json::from_slice(&fs::read(moai.join("moai.json")).unwrap()).unwrap();
        assert_eq!(v["generation"], json!("moai"));
        let c = classify(tmp.path());
        assert_eq!((c.generation, c.marker_file), ("rust", Some("moai.json")));
        // A project that already has an old-name marker is not new: nothing is written, the
        // old file stays as it was and keeps deciding.
        let old = tempfile::tempdir().unwrap();
        put(old.path(), "moai-cli.json", MARKER_V1);
        let before = snapshot(old.path());
        assert!(!adopt_new(old.path(), "test").unwrap());
        assert_eq!(
            snapshot(old.path()),
            before,
            "an old-name marker is left untouched"
        );
        assert_eq!(dir(old.path()), MOAI_DIR);
        assert_eq!(classify(old.path()).marker_file, Some("moai-cli.json"));
    }

    /// Each name alone: valid for a project, schema 2 for a HOME, newer and unreadable refused,
    /// and the reason names the file that decided.
    #[test]
    fn either_marker_name_decides_alone() {
        for (name, generation) in NAMES {
            let v1 = body(generation, 1);
            let v2 = body(generation, 2);
            let got = both(|r| put(r, name, &v1));
            assert_eq!(got[0], ("rust", "valid", Some(name)), "{name}");
            assert_eq!(got[1], ("rust", "valid", Some(name)), "{name}");
            // Schema 2: a HOME is rust-first, a project refuses it as newer.
            let got = both(|r| put(r, name, &v2));
            assert_eq!(got[0], ("refuse", "newer", Some(name)), "{name}");
            assert_eq!(got[1], ("rust-first", "schema-2", Some(name)), "{name}");
            // Schema 3 is newer for both; schema 0 and a wrong shape are unreadable.
            let got = both(|r| put(r, name, &body(generation, 3)));
            assert_eq!(got[0], ("refuse", "newer", Some(name)), "{name}");
            assert_eq!(got[1], ("refuse", "newer", Some(name)), "{name}");
            assert!(verdict(|r| put(r, name, &body(generation, 3)))
                .reason
                .contains(name));
            for bad in [
                body(generation, 0),
                format!(r#"{{"schema_version":"1","generation":"{generation}"}}"#),
                format!(r#"{{"generation":"{generation}"}}"#),
                r#"{"schema_version":1}"#.to_string(),
                "[1]".to_string(),
                "not json".to_string(),
            ] {
                let got = both(|r| put(r, name, &bad));
                assert_eq!(got[0], ("refuse", "unreadable", Some(name)), "{name} {bad}");
                assert_eq!(got[1], ("refuse", "unreadable", Some(name)), "{name} {bad}");
                let c = verdict(|r| put(r, name, &bad));
                assert!(c.reason.contains(name), "{name}: {}", c.reason);
            }
        }
        // `moai.json` beside Go markers is `mixed`, as the old name is.
        let c = verdict(|r| {
            put(r, "moai.json", &body("moai", 1));
            write(r, ".moai/manifest.json", "{}");
        });
        assert_eq!((c.generation, c.marker_file), ("mixed", Some("moai.json")));
        // `dir` follows the verdict: the new name alone is a `rust` project.
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), "moai.json", &body("moai", 1));
        assert_eq!(dir(tmp.path()), MOAI_DIR);
        assert!(!is_new_project(tmp.path()));
    }

    /// SPEC-20261121-resurrected-marker: a valid `moai.json` keeps the project Rust-owned when
    /// the Go markers come back, whichever Go marker it is; every other shape is as before.
    #[test]
    fn a_valid_rust_marker_owns_the_state_folder_when_go_markers_come_back() {
        let go_markers: [(&str, &str); 3] = [
            (".moai/manifest.json", "{}"),
            (".moai/config/config.yaml", "x: 1\n"),
            (".moai/config/sections/system.yaml", SYSTEM_YAML),
        ];
        for (rel, text) in go_markers {
            let tmp = tempfile::tempdir().unwrap();
            put(tmp.path(), "moai.json", &body("moai", 1));
            write(tmp.path(), rel, text);
            let c = classify(tmp.path());
            assert_eq!(c.generation, "mixed", "{rel}");
            assert_eq!(c.marker_file, Some("moai.json"), "{rel}");
            assert_eq!(dir(tmp.path()), MOAI_DIR, "{rel}");

            // The same Go marker without the Rust marker: the Go generation, the earlier folder.
            let tmp = tempfile::tempdir().unwrap();
            write(tmp.path(), rel, text);
            assert_eq!(classify(tmp.path()).generation, "go", "{rel}");
            assert_eq!(dir(tmp.path()), crate::PROJECT_STATE_DIR, "{rel}");

            // The older marker name beside the Go marker: still `mixed`, not owned.
            let tmp = tempfile::tempdir().unwrap();
            put(tmp.path(), "moai-cli.json", &body("moai-cli", 1));
            write(tmp.path(), rel, text);
            assert_eq!(classify(tmp.path()).generation, "mixed", "{rel}");
            assert_eq!(dir(tmp.path()), crate::PROJECT_STATE_DIR, "{rel}");

            // A newer or unreadable `moai.json` is refused and owns nothing.
            for bad in [body("moai", 99), "not json".to_string()] {
                let tmp = tempfile::tempdir().unwrap();
                put(tmp.path(), "moai.json", &bad);
                write(tmp.path(), rel, text);
                assert_eq!(classify(tmp.path()).generation, "refuse", "{rel} {bad}");
                assert_eq!(dir(tmp.path()), crate::PROJECT_STATE_DIR, "{rel} {bad}");
            }
        }
    }

    /// The name and the generation travel together: either mismatch is not a marker.
    #[test]
    fn a_name_with_the_other_generation_is_refused() {
        for (name, other) in [("moai-cli.json", "moai"), ("moai.json", "moai-cli")] {
            for schema in [1, 2] {
                let got = both(|r| put(r, name, &body(other, schema)));
                assert_eq!(
                    got[0],
                    ("refuse", "unreadable", Some(name)),
                    "{name} {schema}"
                );
                assert_eq!(
                    got[1],
                    ("refuse", "unreadable", Some(name)),
                    "{name} {schema}"
                );
            }
        }
        // A good pair beside a crossed one: the crossed `moai.json` decides alone (refuse), and
        // a crossed old file beside a good new one is ignored.
        let got = both(|r| {
            put(r, "moai-cli.json", &body("moai-cli", 1));
            put(r, "moai.json", &body("moai-cli", 1));
        });
        assert_eq!(got[0], ("refuse", "unreadable", Some("moai.json")));
        let got = both(|r| {
            put(r, "moai-cli.json", &body("moai", 1));
            put(r, "moai.json", &body("moai", 1));
        });
        assert_eq!(got[0], ("rust", "valid", Some("moai.json")));
    }

    /// Classifying never writes, renames or deletes: one tree snapshot before and after, for
    /// each name alone and for both, in a project and in a HOME.
    #[test]
    fn classify_changes_nothing_for_either_name() {
        let setups: [Vec<(&str, String)>; 4] = [
            vec![("moai-cli.json", body("moai-cli", 1))],
            vec![("moai.json", body("moai", 1))],
            vec![
                ("moai-cli.json", body("moai-cli", 1)),
                ("moai.json", body("moai", 2)),
            ],
            vec![
                ("moai-cli.json", body("moai-cli", 3)),
                ("moai.json", body("moai", 1)),
            ],
        ];
        for files in &setups {
            let tmp = tempfile::tempdir().unwrap();
            let r = tmp.path();
            for (name, text) in files {
                put(r, name, text);
            }
            write(r, ACTIVE, "[]");
            let before = snapshot(r);
            let _ = classify(r);
            let _ = classify_home(r);
            let _ = classify_with(r, crate::home_state::home_go_markers);
            let _ = dir(r);
            let _ = is_new_project(r);
            assert_eq!(snapshot(r), before, "{files:?}");
        }
    }

    #[test]
    fn the_marker_size_limit_is_64_kib_at_both_names() {
        for (name, generation) in NAMES {
            // A project reads schema 1, a HOME schema 2: 65536 bytes pass, 65537 do not.
            let p1 = body(generation, 1);
            let p2 = body(generation, 2);
            let at = verdict(|r| put(r, name, &padded(&p1, 65536)));
            assert_eq!((at.generation, at.rust_marker), ("rust", "valid"), "{name}");
            let over = verdict(|r| put(r, name, &padded(&p1, 65537)));
            assert_eq!(
                (over.generation, over.rust_marker),
                ("refuse", "unreadable"),
                "{name}"
            );
            let at = home_verdict(|h| put(h, name, &padded(&p2, 65536)));
            assert_eq!(
                (at.generation, at.rust_marker),
                ("rust-first", "schema-2"),
                "{name}"
            );
            let over = home_verdict(|h| put(h, name, &padded(&p2, 65537)));
            assert_eq!(
                (over.generation, over.rust_marker),
                ("refuse", "unreadable"),
                "{name}"
            );
        }
    }

    /// A link, a folder or a FIFO in the place of either marker is `unreadable`; none is
    /// followed or opened (opening a FIFO would block), and nothing is written.
    #[cfg(unix)]
    #[test]
    fn a_link_a_folder_or_a_fifo_is_no_marker_at_either_name() {
        use std::os::unix::fs::symlink;
        for (name, generation) in NAMES {
            for home in [false, true] {
                let schema = if home { 2 } else { 1 };
                let classify_it = |r: &Path| {
                    if home {
                        classify_home(r)
                    } else {
                        classify(r)
                    }
                };
                // A link to a good marker.
                let tmp = tempfile::tempdir().unwrap();
                let r = tmp.path();
                write(r, "outside/m.json", &body(generation, schema));
                fs::create_dir(r.join(".moai")).unwrap();
                symlink(r.join("outside/m.json"), r.join(".moai").join(name)).unwrap();
                let before = snapshot(r);
                let c = classify_it(r);
                assert_eq!(
                    (c.generation, c.rust_marker, c.marker_file),
                    ("refuse", "unreadable", Some(name)),
                    "link {name} home={home}"
                );
                assert_eq!(snapshot(r), before, "link {name}");
                // A dangling link too.
                let tmp = tempfile::tempdir().unwrap();
                let r = tmp.path();
                fs::create_dir(r.join(".moai")).unwrap();
                symlink(r.join("nowhere"), r.join(".moai").join(name)).unwrap();
                let c = classify_it(r);
                assert_eq!(
                    (c.generation, c.rust_marker),
                    ("refuse", "unreadable"),
                    "dangling {name} home={home}"
                );
                // A folder.
                let tmp = tempfile::tempdir().unwrap();
                let r = tmp.path();
                fs::create_dir_all(r.join(".moai").join(name)).unwrap();
                let c = classify_it(r);
                assert_eq!(
                    (c.generation, c.rust_marker, c.marker_file),
                    ("refuse", "unreadable", Some(name)),
                    "folder {name} home={home}"
                );
                // A FIFO: `lstat` says it is no regular file, so it is never opened.
                let tmp = tempfile::tempdir().unwrap();
                let r = tmp.path();
                fs::create_dir(r.join(".moai")).unwrap();
                let status = std::process::Command::new("mkfifo")
                    .arg(r.join(".moai").join(name))
                    .status()
                    .unwrap();
                assert!(status.success());
                let before = snapshot(r);
                let c = classify_it(r);
                assert_eq!(
                    (c.generation, c.rust_marker, c.marker_file),
                    ("refuse", "unreadable", Some(name)),
                    "fifo {name} home={home}"
                );
                assert_eq!(snapshot(r), before, "fifo {name}");
            }
        }
    }

    /// Both files present: `moai.json` alone decides when it exists; the old file is no
    /// fallback for it, and is ignored unless it is newer or higher than the new one.
    #[test]
    fn with_both_marker_files_the_new_one_decides() {
        let old = |schema| body("moai-cli", schema);
        let new = |schema| body("moai", schema);
        // Equal and readable: new wins, and the verdict says so.
        let got = both(|r| {
            put(r, "moai-cli.json", &old(1));
            put(r, "moai.json", &new(1));
        });
        assert_eq!(got[0], ("rust", "valid", Some("moai.json")));
        assert_eq!(got[1], ("rust", "valid", Some("moai.json")));
        // An old v1 beside a new v2 is the expected pair of a HOME install, not a conflict.
        let got = both(|r| {
            put(r, "moai-cli.json", &old(1));
            put(r, "moai.json", &new(2));
        });
        assert_eq!(got[1], ("rust-first", "schema-2", Some("moai.json")));
        // For a project the new v2 is newer than this build.
        assert_eq!(got[0], ("refuse", "newer", Some("moai.json")));
        // An unreadable old file beside a good new one is ignored.
        for bad in [
            "not json",
            "[1]",
            r#"{"schema_version":1,"generation":"moai"}"#,
        ] {
            let got = both(|r| {
                put(r, "moai-cli.json", bad);
                put(r, "moai.json", &new(1));
            });
            assert_eq!(got[0], ("rust", "valid", Some("moai.json")), "{bad}");
            assert_eq!(got[1], ("rust", "valid", Some("moai.json")), "{bad}");
        }
        // The old file as a folder or a link is ignored too.
        let c = verdict(|r| {
            put(r, "moai.json", &new(1));
            fs::create_dir_all(r.join(".moai/moai-cli.json")).unwrap();
        });
        assert_eq!((c.generation, c.marker_file), ("rust", Some("moai.json")));
        // A new file that is unreadable or newer refuses on its own state; the good old file
        // is not a fallback.
        for (text, marker) in [
            ("not json", "unreadable"),
            (
                r#"{"schema_version":1,"generation":"moai-cli"}"#,
                "unreadable",
            ),
            (r#"{"schema_version":3,"generation":"moai"}"#, "newer"),
        ] {
            let got = both(|r| {
                put(r, "moai-cli.json", &old(1));
                put(r, "moai.json", text);
            });
            assert_eq!(got[0], ("refuse", marker, Some("moai.json")), "{text}");
            assert_eq!(got[1], ("refuse", marker, Some("moai.json")), "{text}");
            let c = verdict(|r| {
                put(r, "moai-cli.json", &old(1));
                put(r, "moai.json", text);
            });
            assert!(c.reason.contains("moai.json"), "{}", c.reason);
        }
        // A `moai.json` that is a link or a folder is "present": the old file does not decide.
        #[cfg(unix)]
        {
            let c = verdict(|r| {
                put(r, "moai-cli.json", &old(1));
                write(r, "outside/m.json", &new(1));
                std::os::unix::fs::symlink(r.join("outside/m.json"), r.join(".moai/moai.json"))
                    .unwrap();
            });
            assert_eq!((c.generation, c.marker_file), ("refuse", Some("moai.json")));
        }
        let c = verdict(|r| {
            put(r, "moai-cli.json", &old(1));
            fs::create_dir_all(r.join(".moai/moai.json")).unwrap();
        });
        assert_eq!((c.generation, c.rust_marker), ("refuse", "unreadable"));
        // `moai.json` absent: the old name decides exactly as before.
        let c = verdict(|r| put(r, "moai-cli.json", &old(1)));
        assert_eq!(
            (c.generation, c.marker_file),
            ("rust", Some("moai-cli.json"))
        );
    }

    /// Two markers that disagree refuse and say so: the old file newer than this build, or with
    /// a higher schema than the new one. Nothing is touched.
    #[test]
    fn markers_that_disagree_are_refused() {
        // Old v2 beside new v1 (a HOME reads both): refuse.
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        put(h, "moai-cli.json", &body("moai-cli", 2));
        put(h, "moai.json", &body("moai", 1));
        let before = snapshot(h);
        let c = classify_home(h);
        assert_eq!((c.generation, c.rust_marker), ("refuse", "newer"));
        assert!(c.reason.contains("markers disagree"), "{}", c.reason);
        assert!(c.reason.contains("moai-cli.json") && c.reason.contains("moai.json"));
        assert_eq!(c.marker_file, Some("moai.json"));
        assert_eq!(snapshot(h), before, "nothing written");
        // Old schema 3 (newer than this build) beside a good new file: refuse, home and project.
        for schema in [3, 7] {
            let got = both(|r| {
                put(r, "moai-cli.json", &body("moai-cli", schema));
                put(r, "moai.json", &body("moai", 1));
            });
            assert_eq!(got[0].0, "refuse", "{schema}");
            assert_eq!(got[1].0, "refuse", "{schema}");
        }
        // A project reads an old v2 as newer, so beside a new v1 it disagrees too.
        let c = verdict(|r| {
            put(r, "moai-cli.json", &body("moai-cli", 2));
            put(r, "moai.json", &body("moai", 1));
        });
        assert_eq!(c.generation, "refuse");
        assert!(c.reason.contains("markers disagree"), "{}", c.reason);
        // Equal schemas and a lower old schema are not a disagreement.
        let c = home_verdict(|h| {
            put(h, "moai-cli.json", &body("moai-cli", 2));
            put(h, "moai.json", &body("moai", 2));
        });
        assert_eq!(c.generation, "rust-first");
    }

    /// `marker_file` is in the JSON only when a marker exists; every other key is as before.
    #[test]
    fn the_json_names_the_deciding_file_only_when_there_is_one() {
        let none = verdict(|_| {}).to_json();
        assert!(none.get("marker_file").is_none(), "{none}");
        let unknown = verdict(|r| write(r, ".moai/notes.txt", "x")).to_json();
        assert!(unknown.get("marker_file").is_none(), "{unknown}");
        for (name, generation) in NAMES {
            let j = verdict(|r| put(r, name, &body(generation, 1))).to_json();
            assert_eq!(j["marker_file"], json!(name), "{j}");
            assert_eq!(j["rust_marker"], json!("valid"), "{j}");
            assert_eq!(j["generation"], json!("rust"), "{j}");
        }
    }

    #[test]
    fn the_legacy_root_is_reported_beside_the_verdict() {
        let c = verdict(|r| {
            write(
                r,
                &format!("{}/project.yaml", crate::PROJECT_STATE_DIR),
                "{}",
            )
        });
        assert_eq!(c.generation, "none");
        assert!(c.legacy_root);
        assert_eq!(c.to_json()["legacy_root"], json!(crate::PROJECT_STATE_DIR));
        assert_eq!(verdict(|_| {}).to_json()["legacy_root"], Value::Null);
    }

    /// SPEC-20261123-home-state-retire REQ-16/REQ-18 (AC-13): the HOME verdict never looks at the
    /// earlier HOME folder, so it makes no `lstat` call on `<home>/<earlier folder>/project.yaml`.
    /// The project-level verdict ([`classify`]) keeps reporting that same folder.
    #[test]
    fn the_home_verdict_makes_no_call_on_the_earlier_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path();
        // `legacy_root` is judged on this folder name (the one `PROJECT_STATE_DIR` names); the
        // HOME constant is not spelled here, so `home_state_paths_are_resolved_per_home` keeps
        // counting only the places that mean the earlier HOME folder.
        write(
            h,
            &format!("{}/project.yaml", crate::PROJECT_STATE_DIR),
            "{}",
        );
        assert!(
            classify(h).legacy_root,
            "the project verdict still reports the folder"
        );
        assert!(
            !classify_home(h).legacy_root,
            "the HOME verdict reads nothing under the earlier folder"
        );
        assert!(
            !classify_with(h, crate::home_state::home_go_markers).legacy_root,
            "the HOME verdict table makes no call on the earlier folder either"
        );
    }

    /// SPEC-20261127-state-kept-narrowing AC-1: the narrow list is a second list; every folder in
    /// it is a kept first-level name, the first-level names are the same eleven as before, and the
    /// readers of the names (`is_kept`) answer the same for every name, kept or not.
    #[test]
    fn the_narrow_allow_list_leaves_the_first_level_names_alone() {
        assert_eq!(
            KEPT_NARROW,
            [
                ("manifests", "*.json"),
                ("workflows", "*/"),
                ("decisions", "*.jsonl")
            ]
        );
        for (folder, pattern) in KEPT_NARROW {
            assert!(KEPT.contains(&format!("{folder}/").as_str()), "{folder}");
            assert!(is_kept(folder), "{folder}");
            assert!(
                !pattern.is_empty() && !pattern.starts_with('/'),
                "{pattern}"
            );
        }
        assert_eq!(KEPT.len(), 11);
        for name in KEPT {
            assert!(
                is_kept(name) && is_kept(name.trim_end_matches('/')),
                "{name}"
            );
        }
        for name in ["receipts", "local", "manifests-x", "config.yaml", ""] {
            assert!(!is_kept(name), "{name}");
        }
    }

    /// The layout rule: eleven kinds the team keeps in git, everything else under `local/`.
    #[test]
    fn the_layout_names_kept_kinds_and_local_paths() {
        let kept: Vec<&str> = KEPT.iter().map(|k| k.trim_end_matches('/')).collect();
        assert_eq!(
            kept,
            [
                "project.yaml",
                "moai-cli.json",
                "moai.json",
                "manifests",
                "workflows",
                "config",
                "decisions",
                "docs",
                "specs",
                "tools",
                "evals"
            ]
        );
        assert!(is_kept("tools") && is_kept("evals") && is_kept("specs"));
        assert!(!is_kept("receipts") && !is_kept("local"));
        for kind in LOCAL_KINDS {
            assert!(!is_kept(kind), "{kind} is both kept and local");
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(
            local_path(root, "receipts"),
            root.join(dir(root)).join("local/receipts")
        );
        assert_eq!(
            earlier_path(root, "receipts"),
            root.join(dir(root)).join("receipts")
        );
        assert_eq!(write_path(root, "receipts"), local_path(root, "receipts"));
    }

    /// A reader takes `local/<kind>` first and the earlier `<state>/<kind>` when the new one is
    /// absent; a writer creates only the new one and leaves the earlier one as it was.
    #[test]
    fn a_reader_falls_back_to_the_earlier_path_and_a_writer_uses_the_new_one() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert_eq!(read_path(root, "receipts"), None, "neither path exists");

        write(root, &format!("{}/receipts/old.json", dir(root)), "old");
        assert_eq!(
            read_path(root, "receipts"),
            Some(earlier_path(root, "receipts"))
        );

        let new = write_path(root, "receipts");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("new.json"), "new").unwrap();
        assert_eq!(
            read_path(root, "receipts"),
            Some(local_path(root, "receipts"))
        );
        assert_eq!(
            fs::read_to_string(earlier_path(root, "receipts").join("old.json")).unwrap(),
            "old",
            "the earlier folder is untouched"
        );
        assert!(!earlier_path(root, "receipts").join("new.json").exists());
    }

    /// A link counts as there, a broken one too: a reader never skips past a dangling
    /// `local/<kind>` link to the earlier folder, and a dangling earlier link is still found
    /// (`read_path` asks `symlink_metadata`, which does not follow the link).
    #[cfg(unix)]
    #[test]
    fn a_broken_link_counts_as_the_path_being_there() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write(root, &format!("{}/receipts/old.json", dir(root)), "old");
        fs::create_dir_all(path(root, LOCAL_DIR)).unwrap();
        symlink(root.join("nowhere"), local_path(root, "receipts")).unwrap();
        assert!(!local_path(root, "receipts").exists(), "the link dangles");
        assert_eq!(
            read_path(root, "receipts"),
            Some(local_path(root, "receipts")),
            "the broken new link is not skipped for the earlier folder"
        );

        symlink(root.join("nowhere"), earlier_path(root, "state")).unwrap();
        assert!(!earlier_path(root, "state").exists(), "the link dangles");
        assert_eq!(
            read_path(root, "state"),
            Some(earlier_path(root, "state")),
            "a broken earlier link is found, not reported as absent"
        );
    }

    /// The files a host reads in a fixed place are not part of the layout.
    #[test]
    fn host_owned_files_are_not_in_the_layout() {
        for name in HOST_OWNED {
            assert!(!is_kept(name), "{name} is listed as kept");
            assert!(!LOCAL_KINDS.contains(&name), "{name} is listed as local");
        }
        assert_eq!(
            HOST_OWNED,
            ["AGENTS.md", ".claude", ".codex", ".github/ISSUE_TEMPLATE"]
        );
    }
}
