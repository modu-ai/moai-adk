//! The MoAI git-hook feature (SPEC-20261121-go-path-removal): recognise the git hooks `moai`
//! manages in a repository, preview the change, retire the Go-generation hooks and install the
//! Rust hook texts in their place, with a revert record. The managed names are `pre-commit`,
//! `pre-push` and `reference-transaction` (the last has no Go generation and is installed only
//! where the integration branch guard can act, [`plan_with_guard`]); the texts live in
//! `install/git-hooks/` and travel inside the binary through
//! `include_str!`, so an install writes only the repository's own hooks folder. A commit
//! message hook is not managed: the card-number scan it would run belongs to the repositories
//! that own that rule, not to the product.
//!
//! Recognition needs positive proof that a hook is Go generation: the `.moai-<name>.sha256`
//! hash file beside it matches the hook's own sha256, or its first lines carry the exact Go
//! header line and the body runs the Go command line. A hook this feature installed counts as
//! current only byte-equal to the shipped text, and as an older generation of itself only
//! byte-equal to a text it shipped before ([`OLDER_PRE_COMMIT_TEXTS`]); an older generation is
//! replaced like a Go hook. Everything else belongs to the user — an
//! unreadable hook, a hook edited after it was installed, a hook that only mentions the
//! product — and is never touched: not retired, not overwritten, and its name blocks the
//! install of that hook. A hash file whose hook is gone is a leftover.
//!
//! Whenever a run changes a hook it brings the whole managed set to current: the free names
//! join the install, and the names the user holds stay the user's.
//!
//! The apply saves every retired byte (hook and hash file) with its original mode in
//! `.git/hooks/moai-retired-<stamp>/`; that folder is the revert record, and the revert moves
//! the bytes back only over hooks this feature installed (byte-equal to its own texts) or that
//! were absent; hooks the user holds or edited stay as they are. The update layer (`update`)
//! and the CLI verbs `git-hooks-plan`, `git-hooks-apply` and `git-hooks-revert` wire this
//! module; the feature tests also compile it by path, so it stands alone on `std`,
//! `serde_json` and `sha2`.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub mod update;

type Result<T> = std::result::Result<T, String>;

/// The hooks this feature manages, in the order the preview lists them.
pub const MANAGED: [&str; 3] = ["pre-commit", "pre-push", GUARD_HOOK];

/// The hook that keeps the integration branch moving only through the landing command
/// (SPEC-20261125-integration-guard-install). Unlike the other two it has no Go generation, and
/// it is installed only where the guard can act: see [`plan_with_guard`].
pub const GUARD_HOOK: &str = "reference-transaction";

/// The shipped hook texts — the exact bytes an install writes and a revert compares.
pub const PRE_COMMIT_TEXT: &str = include_str!("../../install/git-hooks/pre-commit");
pub const PRE_PUSH_TEXT: &str = include_str!("../../install/git-hooks/pre-push");
pub const REFERENCE_TRANSACTION_TEXT: &str =
    include_str!("../../install/git-hooks/reference-transaction");

fn text_of(name: &str) -> &'static str {
    match name {
        "pre-commit" => PRE_COMMIT_TEXT,
        GUARD_HOOK => REFERENCE_TRANSACTION_TEXT,
        _ => PRE_PUSH_TEXT,
    }
}

/// The pre-commit texts this feature shipped before the current one, byte for byte
/// (SPEC-20261217-hook-security-cleanup): a hook byte-equal to one of them is an older
/// generation of this feature's own hook, so the install replaces it instead of keeping it as
/// the user's. The first is the whitespace-only text that stood until the staged-additions scan
/// joined it. A text is added here when the shipped one changes; one edited by even a byte is
/// the user's and stays.
const OLDER_PRE_COMMIT_TEXTS: [&str; 1] = ["#!/bin/sh\n\
# MoAI pre-commit hook (Rust generation): one fast check with git itself — whitespace errors and\n\
# leftover conflict markers in the staged change. No Go tool, no heavy gate: heavier checks run\n\
# through `moai check affected` before READY. Installed by the MoAI git-hook feature\n\
# (`moai update --confirm-git-hooks <token>`).\n\
exec git diff --cached --check\n"];

/// The older texts of one managed hook.
fn older_texts(name: &str) -> &'static [&'static str] {
    match name {
        "pre-commit" => &OLDER_PRE_COMMIT_TEXTS,
        _ => &[],
    }
}

/// Largest hook read: 64 KiB is read, one byte more is "larger" (and then kept as a user hook).
const MAX_BYTES: usize = 65536;
/// How many header lines the mark check reads.
const HEADER_LINES: usize = 10;
/// The token prefix, so a token of another part is never taken for this one.
const PREFIX: &str = "git-hooks:";
const NOT_REVIEWED: &str =
    "the git-hooks token differs from the preview's; nothing applied, preview again";

/// What one managed hook is.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Go generation: the hash file matches the hook's sha256, or the exact Go header line
    /// and the Go command line are both there.
    GoGeneration,
    /// This generation: byte-equal to the shipped text.
    Current,
    /// An older generation of this feature's own hook: byte-equal to a text it shipped before
    /// ([`older_texts`]). It is replaced like a Go hook, with a saved copy and a revert.
    Older,
    /// The user's own hook (or the user's edit of one), never touched.
    User,
    /// No file of that name.
    Absent,
}

/// One managed hook as the scan found it.
struct Found {
    kind: Kind,
    /// `"hash file"` or `"header"` for a Go hook, empty otherwise.
    evidence: &'static str,
    /// Why a hook is the user's, for the preview's kept rows.
    reason: &'static str,
    /// The bytes read back (`None` when the file is absent or unreadable).
    bytes: Option<Vec<u8>>,
    /// Whether a Go-generation hash file sits beside the hook.
    hash_present: bool,
}

/// The git program: `MOAI_GIT_BIN` names it for a caller whose child carries no `PATH` (the
/// same convention as the landing runner).
fn git_program() -> String {
    std::env::var("MOAI_GIT_BIN").unwrap_or_else(|_| "git".to_string())
}

/// One read-only git question in `repo_root`: its trimmed standard output, or its failure in
/// words. The module stays standalone (a test compiles it by path), so this is its own runner.
fn git_text(repo_root: &Path, args: &[&str]) -> Result<String> {
    let out = std::process::Command::new(git_program())
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(repo_root)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("git could not run: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The hooks folder of the repository: the folder git actually reads hooks from, which is what
/// `git rev-parse --git-path hooks` answers — the common `.git/hooks` in a linked worktree, not
/// the worktree's own git dir (a linked worktree's `.git` file names a git dir whose hooks
/// folder git never reads). A relative answer is resolved against `repo_root`. Writes nothing.
fn hooks_folder(repo_root: &Path) -> Result<PathBuf> {
    let answered = git_text(repo_root, &["rev-parse", "--git-path", "hooks"])?;
    let stated = PathBuf::from(&answered);
    if stated.is_absolute() {
        Ok(stated)
    } else {
        Ok(repo_root.join(stated))
    }
}

/// `core.hooksPath` of `repo_root`, when it is set and not empty.
fn configured_hooks_path(repo_root: &Path) -> Option<String> {
    git_text(repo_root, &["config", "--get", "core.hooksPath"])
        .ok()
        .filter(|v| !v.is_empty())
}

/// The folder `core.hooksPath` names, resolved against `repo_root` when relative.
fn resolve_hooks_path(repo_root: &Path, value: &str) -> PathBuf {
    let stated = PathBuf::from(value);
    if stated.is_absolute() {
        stated
    } else {
        repo_root.join(stated)
    }
}

/// The first `MAX_BYTES + 1` bytes of a regular file; `None` when it does not open.
fn read_bounded(p: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(p)
        .ok()?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

fn hex_of(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A file that must not exist yet, written whole, mode set exactly (the umask is not trusted),
/// flushed to disk.
fn create_new_mode(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    f.write_all(bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    f.sync_all()
}

/// An executable hook text, written whole.
fn create_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    create_new_mode(path, bytes, 0o755)
}

/// The mode of a path (`0o644` off unix, where the value is unused).
fn mode_of(p: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::symlink_metadata(p)
            .map(|m| m.permissions().mode() & 0o777)
            .unwrap_or(0o644)
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        0o644
    }
}

fn absent(p: &Path) -> bool {
    matches!(fs::symlink_metadata(p), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

/// The exact Go-generation proofs: each pair is a header line a Go hook carried and the command
/// line its body must run — both together, never the product's name alone. A pre-commit hook
/// has two pairs because the v3 releases shipped two texts that call the gate:
/// v3.1.0-rc.0 to v3.1.2 (`… + heavy gate (moai gate)` with `if ! moai gate; then`) and v3.2.0
/// (`… + opt-in heavy gate (moai gate)` with `MOAI_PRECOMMIT=1 moai gate`). The earlier
/// pre-commit texts (v3.0.0-rc7, rc8) and the pre-push texts of rc1 and rc2 carry no command
/// line, so they prove nothing (SPEC-20261213-go-hook-v3-formats).
const GO_PRE_COMMIT_PROOFS: [(&str, &str); 2] = [
    (
        "# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + heavy gate (moai gate)",
        "if ! moai gate; then",
    ),
    (
        "# MoAI-ADK pre-commit hook — fast subset (gofmt + go vet) + opt-in heavy gate (moai gate)",
        "MOAI_PRECOMMIT=1 moai gate",
    ),
];
const GO_PRE_PUSH_PROOFS: [(&str, &str); 1] = [(
    "# MoAI-ADK pre-push hook — runs make ci-local; logs invocation outcome",
    "moai hook pre-push",
)];

/// Why a hook that calls the gate stays the user's: this version has no `moai gate`, so every
/// commit through the hook fails until the hook is replaced.
const KEPT_CALLS_MOAI_GATE: &str = "the hook calls `moai gate`, which this version does not have, so commits fail until the hook is replaced by hand";

/// Whether a non-comment line of the hook runs `moai gate`.
fn calls_moai_gate(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start();
        !l.starts_with('#') && l.contains("moai gate")
    })
}

/// Positive proof that `name` is a Go-generation hook: the exact header line inside the first
/// lines and the Go command line in the body. The proof reads the first lines only, so the
/// same text deep in the body of a user hook proves nothing.
fn go_proof(name: &str, text: &str) -> bool {
    let proofs: &[(&str, &str)] = match name {
        "pre-commit" => &GO_PRE_COMMIT_PROOFS,
        "pre-push" => &GO_PRE_PUSH_PROOFS,
        _ => return false,
    };
    proofs.iter().any(|(header, command)| {
        text.lines().take(HEADER_LINES).any(|l| l == *header) && text.contains(command)
    })
}

/// Whether the hash file beside the hook records the sha256 of the bytes read back.
fn hash_file_matches(folder: &Path, name: &str, bytes: Option<&[u8]>) -> bool {
    let Some(b) = bytes else {
        return false;
    };
    let Ok(record) = fs::read_to_string(folder.join(format!(".moai-{name}.sha256"))) else {
        return false;
    };
    let recorded = record.split_whitespace().next().unwrap_or("");
    !recorded.is_empty() && recorded.eq_ignore_ascii_case(&hex_of(b))
}

/// Recognise one managed hook in the folder. Recognition needs positive proof; a hook larger
/// than 64 KiB, unreadable, or edited counts as the user's: the feature never touches what it
/// cannot prove is its own.
fn recognize(folder: &Path, name: &str) -> Found {
    let path = folder.join(name);
    let exists = fs::symlink_metadata(&path).is_ok();
    let bytes = read_bounded(&path);
    let text = bytes
        .as_deref()
        .map(|b| String::from_utf8_lossy(b).to_string())
        .unwrap_or_default();
    let hash_present = folder.join(format!(".moai-{name}.sha256")).exists();
    let (kind, evidence, reason) = if !exists {
        // Absence comes before every pin: a hash file for a hook that is not there names a
        // leftover, never a kept or edited hook.
        (Kind::Absent, "", "")
    } else if hash_present {
        // The pin is authoritative: it matches the bytes read back, so the hook is the
        // Go-generation one; it does not, so somebody edited the hook after the pin and the
        // hook is the user's now.
        if hash_file_matches(folder, name, bytes.as_deref()) {
            (Kind::GoGeneration, "hash file", "")
        } else {
            (
                Kind::User,
                "",
                "the hash file does not match the hook; the hook was edited after it was installed",
            )
        }
    } else if go_proof(name, &text) {
        (Kind::GoGeneration, "header", "")
    } else if bytes.as_deref() == Some(text_of(name).as_bytes()) {
        (Kind::Current, "", "")
    } else if bytes
        .as_deref()
        .is_some_and(|b| older_texts(name).iter().any(|t| t.as_bytes() == b))
    {
        (Kind::Older, "older text", "")
    } else if bytes.is_none() {
        (
            Kind::User,
            "",
            "the hook cannot be read, so the feature never touches it",
        )
    } else if calls_moai_gate(&text) {
        (Kind::User, "", KEPT_CALLS_MOAI_GATE)
    } else {
        (
            Kind::User,
            "",
            "no proof of MoAI ownership the feature recognises",
        )
    };
    Found {
        kind,
        evidence,
        reason,
        bytes,
        hash_present,
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ` -> `YYYYMMDDTHHMMSSZ`, or `None` when `now` is not that shape.
fn compact_utc(now: &str) -> Option<String> {
    let b = now.as_bytes();
    let shape = b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    shape.then(|| now.chars().filter(|c| c.is_ascii_alphanumeric()).collect())
}

/// `YYYYMMDDTHHMMSSZ`: the stamp a retire folder carries.
fn stamp_ok(stamp: &str) -> bool {
    let b = stamp.as_bytes();
    b.len() == 16
        && b.iter().enumerate().all(|(i, c)| match i {
            8 => *c == b'T',
            15 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
}

/// The preview of one repository's hooks folder. Writes nothing.
///
/// The facts the token covers are the per-hook kind, evidence, byte digest and hash-file
/// presence, so any change to any hook invalidates the preview.
///
/// This is [`plan_with_guard`] for a repository where the guard cannot act: the guard hook is
/// recognised and reported but never installed.
pub fn plan(repo_root: &Path) -> Result<Value> {
    plan_with_guard(repo_root, false)
}

/// [`plan`] with the answer of the caller to one question this module cannot read for itself
/// (it is compiled by path from a test, so it has no profile): can the guard act in this
/// repository, that is, does the profile name an integration branch or does the guard record
/// already exist. Only then is a free `reference-transaction` installed, and then with or without
/// a Go-generation hook to retire; for any other repository the retire of a Go hook installs the
/// two other free names and nothing else, as before. The plan and the apply must be given the
/// same answer, or their confirm tokens differ.
pub fn plan_with_guard(repo_root: &Path, guard: bool) -> Result<Value> {
    let folder = hooks_folder(repo_root)?;
    // `core.hooksPath` moves where git reads hooks (`/moai project` step 9): a folder other
    // than the repository's own `.git/hooks` gets no install, only the reason step 9 prints
    // (SPEC-20261204-git-hooks-common-folder REQ-2).
    let hooks_path_hold = configured_hooks_path(repo_root).and_then(|value| {
        let resolved = resolve_hooks_path(repo_root, &value);
        let own = repo_root.join(".git").join("hooks");
        let same =
            resolved == own || fs::canonicalize(&resolved).ok() == fs::canonicalize(&own).ok();
        (!same).then_some(value)
    });
    let mut go_hooks = Vec::new();
    let mut older_hooks = Vec::new();
    let mut kept = Vec::new();
    let mut install: Vec<&str> = Vec::new();
    let mut current_hooks = Vec::new();
    let mut hash_leftovers = Vec::new();
    let mut facts = Vec::new();
    // SPEC-20261121-go-path-removal: a commit message hook carrying the product's marker is
    // named as unmanaged, so a stranded one is never silent in the preview.
    let mut unmanaged = Vec::new();
    let marker_msg = folder.join("commit-msg");
    if fs::symlink_metadata(&marker_msg).is_ok() {
        let text = read_bounded(&marker_msg)
            .map(|b| String::from_utf8_lossy(&b).to_string())
            .unwrap_or_default();
        let header: String = text
            .lines()
            .take(HEADER_LINES)
            .collect::<Vec<_>>()
            .join("\n");
        if header.contains("MoAI") && header.contains("(Rust") {
            unmanaged.push(json!({
                "name": "commit-msg",
                "note": "a commit message hook is not managed; its scan belongs to the repositories that own the rule",
            }));
        }
    }
    for name in MANAGED {
        let found = recognize(&folder, name);
        let digest = found
            .bytes
            .as_ref()
            .map(|b| hex_of(b))
            .unwrap_or_else(|| "absent".to_string());
        facts.push(json!({
            "name": name,
            "kind": match found.kind {
                Kind::GoGeneration => "go",
                Kind::Current => "current",
                Kind::Older => "older",
                Kind::User => "user",
                Kind::Absent => "absent",
            },
            "evidence": found.evidence,
            "sha256": digest,
            "hash_file": found.hash_present,
        }));
        match found.kind {
            Kind::GoGeneration => {
                go_hooks.push(json!({"name": name, "evidence": found.evidence}));
                install.push(name);
            }
            Kind::Older => {
                older_hooks.push(json!({"name": name, "evidence": found.evidence}));
                install.push(name);
            }
            Kind::Current => {
                current_hooks.push(json!({"name": name, "action": "already current"}));
            }
            Kind::User => {
                kept.push(json!({"name": name, "reason": found.reason}));
            }
            Kind::Absent => {}
        }
    }
    // The run changes a hook when it retires a Go hook or replaces an older text of its own;
    // then the free managed names join the install, and a hash file without a Go hook behind
    // it is a leftover to clean with the same revert record.
    let changes = !go_hooks.is_empty() || !older_hooks.is_empty();
    if changes {
        for name in MANAGED {
            if install.contains(&name) || (name == GUARD_HOOK && !guard) {
                continue;
            }
            if recognize(&folder, name).kind == Kind::Absent {
                install.push(name);
            }
        }
        // A hash file whose hook is absent is a leftover, whether or not the name is then
        // installed; a hash file beside a hook the user edited stays that hook's pin.
        for name in MANAGED {
            if recognize(&folder, name).kind == Kind::Absent
                && folder.join(format!(".moai-{name}.sha256")).exists()
            {
                hash_leftovers.push(json!({"name": name}));
            }
        }
    }
    // The guard hook needs no Go hook to retire: where the guard can act, a free name is installed
    // on its own.
    if guard
        && !install.contains(&GUARD_HOOK)
        && recognize(&folder, GUARD_HOOK).kind == Kind::Absent
    {
        install.push(GUARD_HOOK);
    }
    if hooks_path_hold.is_some() {
        install.clear();
    }
    let writes = !install.is_empty();
    let token = if writes {
        // The answer about the guard is part of what was reviewed, but only when it is yes: a
        // repository the guard cannot act in keeps the token it always had.
        let reviewed = if guard {
            json!({ "facts": facts, "guard": true })
        } else {
            json!({ "facts": facts })
        };
        Some(format!(
            "{PREFIX}{}",
            &hex_of(reviewed.to_string().as_bytes())[..16]
        ))
    } else {
        None
    };
    Ok(json!({
        "hooks_folder": folder.display().to_string(),
        "reason": hooks_path_hold
            .as_ref()
            .map(|v| format!("not applied: git runs hooks from {v}")),
        "hooks_path": hooks_path_hold.as_ref().map(|v| {
            // The folder is named absolute even when the command is given the project as `.`:
            // git reads it through the repository, not through the command's spelling.
            let base = fs::canonicalize(repo_root).unwrap_or_else(|_| repo_root.to_path_buf());
            resolve_hooks_path(&base, v).display().to_string()
        }),
        "go_hooks": go_hooks,
        "older_hooks": older_hooks,
        "current_hooks": current_hooks,
        "kept": kept,
        "hash_leftovers": hash_leftovers,
        "unmanaged": unmanaged,
        "install": install,
        "writes": writes,
        "confirm_token": token,
        "apply_flag": token.as_ref().map(|t| format!("--confirm-git-hooks {t}")),
        "saved_record": writes.then_some("moai-retired-<stamp>"),
    }))
}

/// Apply the previewed change: retire the Go hooks into `moai-retired-<stamp>/`, install the
/// managed names that are free, and report what was kept. Every condition the preview names is
/// checked before the first write; a name that fills during the run is refused and the error
/// names the revert command.
pub fn apply(repo_root: &Path, token: &str, now: &str) -> Result<Value> {
    apply_with_pause(repo_root, token, now, &mut || {})
}

/// [`apply`] given the same answer about the guard that the preview was given
/// ([`plan_with_guard`]).
pub fn apply_with_guard(repo_root: &Path, token: &str, now: &str, guard: bool) -> Result<Value> {
    apply_inner(repo_root, token, now, guard, &mut || {})
}

/// [`apply`] with a seam: `pause` runs after the retire moves and before the first install, the
/// one moment a name can fill between the preview and the write. Production passes a no-op; a
/// test fills the name there to prove the apply refuses and tells how to undo.
pub fn apply_with_pause(
    repo_root: &Path,
    token: &str,
    now: &str,
    pause: &mut dyn FnMut(),
) -> Result<Value> {
    apply_inner(repo_root, token, now, false, pause)
}

fn apply_inner(
    repo_root: &Path,
    token: &str,
    now: &str,
    guard: bool,
    pause: &mut dyn FnMut(),
) -> Result<Value> {
    let stamp = compact_utc(now)
        .ok_or("the clock is not a UTC time (YYYY-MM-DDTHH:MM:SSZ); nothing written")?;
    let fresh = plan_with_guard(repo_root, guard)?;
    if fresh["confirm_token"].as_str() != Some(token) {
        return Err(NOT_REVIEWED.into());
    }
    if !fresh["writes"].as_bool().unwrap_or(false) {
        return Err(
            "nothing to apply: the hooks are already in the shape the preview describes".into(),
        );
    }
    // The preview's hold holds for the apply too: while `core.hooksPath` names a folder other
    // than the repository's own `.git/hooks`, git would never run the installed hooks
    // (SPEC-20261204-git-hooks-common-folder REQ-2).
    if let Some(value) = configured_hooks_path(repo_root) {
        let resolved = resolve_hooks_path(repo_root, &value);
        let own = repo_root.join(".git").join("hooks");
        let same =
            resolved == own || fs::canonicalize(&resolved).ok() == fs::canonicalize(&own).ok();
        if !same {
            return Err(format!(
                "not applied: git runs hooks from {value}; nothing written"
            ));
        }
    }
    let folder = hooks_folder(repo_root)?;
    let retire = folder.join(format!("moai-retired-{stamp}"));
    // Every check, before any write.
    if !absent(&retire) {
        return Err(format!(
            "{} already exists; nothing written",
            retire.display()
        ));
    }
    let go_rows = fresh["go_hooks"].as_array().cloned().unwrap_or_default();
    let mut save_names: Vec<&str> = Vec::new();
    for row in &go_rows {
        let name = row["name"].as_str().ok_or("the preview is malformed")?;
        if recognize(&folder, name).kind != Kind::GoGeneration {
            return Err(format!(
                "{name} is not a Go-generation hook any more; nothing written, preview again"
            ));
        }
        save_names.push(name);
    }
    // An older text of this feature's own hook is saved and replaced the same way.
    let older_rows = fresh["older_hooks"].as_array().cloned().unwrap_or_default();
    for row in &older_rows {
        let name = row["name"].as_str().ok_or("the preview is malformed")?;
        if recognize(&folder, name).kind != Kind::Older {
            return Err(format!(
                "{name} is not an older text of this hook any more; nothing written, preview again"
            ));
        }
        save_names.push(name);
    }
    // The first write: the retire folder, then one saved copy per retired hook.
    fs::create_dir(&retire)
        .map_err(|e| format!("creating {}: {e}; nothing written", retire.display()))?;
    let mut retired = Vec::new();
    let mut hash_moved = Vec::new();
    for name in save_names {
        let source = folder.join(name);
        if !absent(&source) {
            let mode = mode_of(&source);
            let bytes = fs::read(&source).map_err(|e| {
                format!(
                    "reading {name}: {e}; the retire folder is {}",
                    retire.display()
                )
            })?;
            let saved_path = retire.join(name);
            create_new_mode(&saved_path, &bytes, mode).map_err(|e| {
                format!(
                    "saving {}: {e}; the retire folder is {}",
                    saved_path.display(),
                    retire.display()
                )
            })?;
            if read_bounded(&saved_path).as_deref() != Some(bytes.as_slice()) {
                let _ = fs::remove_file(&saved_path);
                return Err(format!(
                    "the saved copy {} did not read back equal; nothing retired",
                    saved_path.display()
                ));
            }
            fs::remove_file(&source).map_err(|e| {
                format!(
                    "removing {name}: {e}; the saved copy is {}",
                    saved_path.display()
                )
            })?;
            retired.push(json!({"name": name}));
        }
        let hash = folder.join(format!(".moai-{name}.sha256"));
        if hash.exists() {
            let hash_mode = mode_of(&hash);
            let hash_bytes = fs::read(&hash).map_err(|e| {
                format!(
                    "reading the hash file of {name}: {e}; the saved hook is {}",
                    retire.join(name).display()
                )
            })?;
            let hash_saved = retire.join(format!(".moai-{name}.sha256"));
            create_new_mode(&hash_saved, &hash_bytes, hash_mode)
                .map_err(|e| format!("saving {}: {e}", hash_saved.display()))?;
            fs::remove_file(&hash).map_err(|e| {
                format!(
                    "removing the hash file of {name}: {e}; the saved copy is {}",
                    hash_saved.display()
                )
            })?;
            hash_moved.push(json!({"name": name}));
        }
    }
    let leftover_rows = fresh["hash_leftovers"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for row in &leftover_rows {
        let name = row["name"].as_str().ok_or("the preview is malformed")?;
        let hash = folder.join(format!(".moai-{name}.sha256"));
        if hash.exists() {
            let hash_mode = mode_of(&hash);
            let hash_bytes =
                fs::read(&hash).map_err(|e| format!("reading the hash file of {name}: {e}"))?;
            let hash_saved = retire.join(format!(".moai-{name}.sha256"));
            create_new_mode(&hash_saved, &hash_bytes, hash_mode)
                .map_err(|e| format!("saving {}: {e}", hash_saved.display()))?;
            fs::remove_file(&hash).map_err(|e| {
                format!(
                    "removing the hash file of {name}: {e}; the saved copy is {}",
                    hash_saved.display()
                )
            })?;
            hash_moved.push(json!({"name": name}));
        }
    }
    pause();
    let install_rows = fresh["install"].as_array().cloned().unwrap_or_default();
    let mut installed = Vec::new();
    for row in &install_rows {
        let name = row.as_str().ok_or("the preview is malformed")?;
        let target = folder.join(name);
        if !absent(&target) {
            return Err(format!(
                "{name} appeared after the preview and was left as it is; the retired hooks are saved in {} (undo with moai git-hooks-revert {stamp}), preview again",
                retire.display()
            ));
        }
        create_new(&target, text_of(name).as_bytes()).map_err(|e| {
            format!(
                "installing {name}: {e}; the saved copies are in {}",
                retire.display()
            )
        })?;
        if read_bounded(&target).as_deref() != Some(text_of(name).as_bytes()) {
            return Err(format!(
                "{} did not read back as the shipped text",
                target.display()
            ));
        }
        installed.push(json!({"name": name}));
    }
    Ok(json!({
        "state": "applied",
        "stamp": stamp,
        "retired": retired,
        "hash_files_moved": hash_moved,
        "installed": installed,
        "kept": fresh["kept"],
        "folder": retire.display().to_string(),
        "revert": format!("moai git-hooks-revert {stamp}"),
    }))
}

/// Put the retired hooks back: only over hooks this feature installed (byte-equal to its own
/// texts) or that were absent, by rename, with every condition checked before the first move.
pub fn revert(repo_root: &Path, stamp: &str) -> Result<Value> {
    if !stamp_ok(stamp) {
        return Err("the stamp must look like 20261121T194000Z; nothing changed".into());
    }
    let folder = hooks_folder(repo_root)?;
    let retire = folder.join(format!("moai-retired-{stamp}"));
    let meta = fs::symlink_metadata(&retire)
        .map_err(|_| format!("no saved copy {} here; nothing changed", retire.display()))?;
    if !meta.is_dir() {
        return Err(format!(
            "{} is not a folder; nothing changed",
            retire.display()
        ));
    }
    // What the folder holds: hook files by their managed names, hash files by theirs.
    let mut saved_hooks: Vec<String> = Vec::new();
    let mut saved_hashes: Vec<String> = Vec::new();
    // A commit-msg hook an earlier generation of this feature retired: it goes back only to an
    // absent name; a name that holds anything now keeps its entry and the saved copy stays.
    let mut saved_legacy: Vec<String> = Vec::new();
    for entry in fs::read_dir(&retire).map_err(|e| format!("reading {}: {e}", retire.display()))? {
        let entry = entry.map_err(|e| format!("reading {}: {e}", retire.display()))?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(".moai-") && name.ends_with(".sha256") {
            saved_hashes.push(name);
        } else if MANAGED.contains(&name.as_str()) {
            saved_hooks.push(name);
        } else if name == "commit-msg" {
            saved_legacy.push(name);
        } else {
            return Err(format!(
                "{} holds a file this feature did not save ({name}); nothing changed",
                retire.display()
            ));
        }
    }
    // Every check, before any move. A retired name the user has since replaced blocks only its
    // own restore when their bytes are readable — the saved copy stays in the folder beside the
    // report — and bytes the feature cannot read block the whole revert: nothing is deleted
    // unread.
    let mut blocked = Vec::new();
    for name in &saved_hooks {
        let target = folder.join(name);
        match read_bounded(&target) {
            None if absent(&target) => {}
            None => {
                return Err(format!(
                    "the hook at {} cannot be read; nothing moved, nothing deleted",
                    target.display()
                ))
            }
            Some(bytes) if bytes == text_of(name).as_bytes() => {}
            Some(_) => blocked.push(json!({
                "name": name,
                "reason": "the name now holds the user's own hook; the saved copy stays in the folder",
            })),
        }
    }
    for name in &saved_legacy {
        if !absent(&folder.join(name)) {
            blocked.push(json!({
                "name": name,
                "reason": "the name now holds a hook; the saved copy stays in the folder",
            }));
        }
    }
    for name in &saved_hashes {
        let target = folder.join(name);
        if !absent(&target) {
            return Err(format!(
                "{} already exists; nothing changed",
                target.display()
            ));
        }
    }
    // The installed hooks with no saved counterpart go away while they carry this feature's
    // bytes; a hook the user holds or edited stays exactly as it is.
    let mut removed = Vec::new();
    let mut kept_hooks = Vec::new();
    for name in MANAGED {
        if saved_hooks.iter().any(|s| s == name) {
            continue;
        }
        let target = folder.join(name);
        match read_bounded(&target) {
            None => {}
            Some(bytes) if bytes == text_of(name).as_bytes() => {
                removed.push(json!({"name": name}));
            }
            Some(_) => kept_hooks.push(json!({"name": name})),
        }
    }
    // The moves. A blocked name keeps the user's file and its saved copy both.
    for name in &saved_hooks {
        if blocked.iter().any(|b| b["name"] == json!(name)) {
            continue;
        }
        let target = folder.join(name);
        if target.exists() {
            fs::remove_file(&target).map_err(|e| format!("making room for {name}: {e}"))?;
        }
        fs::rename(retire.join(name), &target).map_err(|e| format!("putting {name} back: {e}"))?;
    }
    for name in &saved_legacy {
        if blocked.iter().any(|b| b["name"] == json!(name)) {
            continue;
        }
        fs::rename(retire.join(name), folder.join(name))
            .map_err(|e| format!("putting {name} back: {e}"))?;
    }
    for name in &saved_hashes {
        let target = folder.join(name);
        if blocked.is_empty() {
            fs::rename(retire.join(name), &target)
                .map_err(|e| format!("putting {name} back: {e}"))?;
        }
    }
    for row in &removed {
        let name = row["name"].as_str().unwrap_or_default();
        fs::remove_file(folder.join(name)).map_err(|e| format!("removing {name}: {e}"))?;
    }
    if blocked.is_empty() {
        fs::remove_dir(&retire).map_err(|e| format!("removing {}: {e}", retire.display()))?;
    }
    Ok(json!({
        "state": "reverted",
        "stamp": stamp,
        "restored": saved_hooks
            .iter()
            .chain(saved_legacy.iter())
            .filter(|n| !blocked.iter().any(|b| b["name"] == json!(n)))
            .collect::<Vec<_>>(),
        "hash_files_restored": if blocked.is_empty() { saved_hashes.clone() } else { Vec::new() },
        "removed": removed,
        "kept": kept_hooks,
        "blocked": blocked,
        "folder": retire.display().to_string(),
    }))
}
