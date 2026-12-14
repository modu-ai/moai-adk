//! The command names in an installed version folder (#2791 AC-1, design #2725 R2).
//!
//! The current layout installs a build at `<home>/<state folder>/versions/<v>/bin/moai`
//! (`moai.exe` on Windows), where the state folder is `.moai-cli` or `.moai` (`versions_dir_of`
//! accepts either name); a folder that holds only `bin/moai` is `unchanged`. A folder an
//! earlier release made holds `bin/moai-cli`: it keeps being judged as before, and applying its
//! plan makes `bin/moai` as a hard link to `bin/moai-cli`, so the two names are one file and
//! the installation keeps the one identity `install::identity_exe` gives it.
//!
//! Plan → apply with a plan digest and a caller-supplied permission reference. Only this
//! binary's version folder is touched; PATH, shell files and any other `moai` (the Go one
//! included) are never written. Nothing is deleted: a separate `moai` copy of this build is
//! moved aside to `moai.replaced-<UTC>` before the link is made. A name that is a link to the
//! other, regular name is also an installed layout and is written to nothing.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, String>;

/// The file names in a version folder's `bin/` (with `.exe` on Windows).
fn exe_names() -> (String, String) {
    let ext = std::env::consts::EXE_SUFFIX;
    (
        format!("{}{ext}", crate::install::PRODUCT),
        format!("moai{ext}"),
    )
}

/// What the plan found; the apply acts only on `create` and `replace_copy`.
#[derive(Debug, Clone)]
pub struct Plan {
    /// `outside_layout`, `create`, `unchanged`, `replace_copy` or `blocked`.
    pub state: &'static str,
    /// Why nothing will be written, for `outside_layout` and `blocked`.
    pub reason: Option<String>,
    /// `bin/moai-cli` of this build's version folder.
    pub canonical: Option<PathBuf>,
    /// `bin/moai` beside it.
    pub alias: Option<PathBuf>,
    /// The sha256 of `bin/moai-cli`; the apply refuses when it changed.
    pub canonical_sha256: Option<String>,
    /// The sha256 of an existing `bin/moai`, if any.
    pub alias_sha256: Option<String>,
    /// Earlier `moai-cli` names the plan found and leaves as they are: `bin/moai-cli` of this
    /// version folder and a `moai-cli` in the link folder (`<state>/path/`), judged by their own
    /// metadata. Listed so the reader knows what an earlier install left; never written or
    /// removed (SPEC-20261127-installed-binary-name-moai REQ-8).
    pub left_in_place: Vec<PathBuf>,
    /// The command link an earlier install made at `<state home>/bin/moai`, judged by its own
    /// metadata; `None` when this binary is outside the version folder layout
    /// (SPEC-20261214-install-old-bin-link REQ-9).
    pub earlier_link: Option<EarlierLink>,
    pub plan_digest: String,
}

/// The earlier command link `<state home>/bin/moai`: a MoAI link to an older version is `stale`
/// and is repointed by the apply; anything else a person put there is `kept`.
#[derive(Debug, Clone)]
pub struct EarlierLink {
    /// `absent`, `current`, `stale` or `kept`.
    pub state: &'static str,
    /// `<state home>/bin/moai`.
    pub path: PathBuf,
    /// `none`, `link`, `file`, `folder` or `other`, by the entry's own metadata.
    pub kind: &'static str,
    /// Where a link leads, as written.
    pub target: Option<String>,
    /// The version folder name a MoAI version link leads into.
    pub found_version: Option<String>,
    /// The version folder this binary runs from.
    pub this_version: String,
    /// This build's `bin/moai`, which a stale link is repointed to.
    pub to: PathBuf,
    /// Why a `kept` entry is left as it is.
    pub reason: Option<String>,
}

impl EarlierLink {
    /// The preview lines for the `command names` block; nothing when the name is absent.
    /// A stale link names both versions, a kept one gives its reason and the PATH-order
    /// guidance (REQ-10, REQ-11).
    pub fn summary(&self) -> String {
        let shown = self.path.display();
        match self.state {
            "stale" => format!(
                "  earlier link: stale {shown} (version {} -> {})\n",
                self.found_version.as_deref().unwrap_or("unknown"),
                self.this_version
            ),
            "current" => format!("  earlier link: current {shown}\n"),
            "kept" => {
                let link_folder = self
                    .path
                    .parent()
                    .and_then(Path::parent)
                    .map(|state| state.join("path"));
                let mut text = format!(
                    "  earlier link: kept {shown}: {}\n",
                    self.reason.as_deref().unwrap_or("left as it is")
                );
                if let Some(folder) = link_folder {
                    text.push_str(&format!(
                        "    if the shell finds it first, put {} first on PATH (this command does not edit PATH)\n",
                        folder.display()
                    ));
                }
                text
            }
            _ => String::new(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "state": self.state,
            "path": self.path.to_string_lossy(),
            "kind": self.kind,
            "target": self.target,
            "found_version": self.found_version,
            "this_version": self.this_version,
            "to": self.to.to_string_lossy(),
            "reason": self.reason,
        })
    }
}

impl Plan {
    pub fn writes(&self) -> bool {
        matches!(self.state, "create" | "replace_copy") || self.earlier_stale()
    }

    /// Whether the earlier command link is a MoAI link to an older version.
    pub fn earlier_stale(&self) -> bool {
        self.earlier_link
            .as_ref()
            .is_some_and(|e| e.state == "stale")
    }

    pub fn to_json(&self) -> Value {
        let text = |p: &Option<PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned());
        json!({
            "state": self.state,
            "reason": self.reason,
            "canonical": text(&self.canonical),
            "alias": text(&self.alias),
            "canonical_sha256": self.canonical_sha256,
            "alias_sha256": self.alias_sha256,
            "left_in_place": self.left_in_place.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
            "earlier_link": self.earlier_link.as_ref().map(EarlierLink::to_json),
            "plan_digest": self.plan_digest,
        })
    }
}

/// The digest of a plan body, set last so it covers every field.
fn seal(mut plan: Plan) -> Result<Plan> {
    let mut body = plan.to_json();
    body.as_object_mut().expect("object").remove("plan_digest");
    plan.plan_digest = crate::digest(&serde_json::to_vec(&body).map_err(|_| "encode failed")?);
    Ok(plan)
}

/// The `moai-cli` names an earlier install left, to be listed and never touched: `bin/moai-cli`
/// of this version folder and `<state>/path/moai-cli` of the link folder. A name counts when it
/// exists by its own metadata (a file, a link, even a dangling one).
fn left_in_place_of(bin: &Path) -> Vec<PathBuf> {
    let name = format!(
        "{}{}",
        crate::install::PRODUCT,
        std::env::consts::EXE_SUFFIX
    );
    let mut found = vec![bin.join(&name)];
    if let Some(state) = bin.parent().and_then(Path::parent).and_then(Path::parent) {
        found.push(state.join("path").join(&name));
    }
    found.retain(|p| fs::symlink_metadata(p).is_ok());
    found
}

fn finish(
    state: &'static str,
    reason: Option<String>,
    canonical: Option<PathBuf>,
    alias: Option<PathBuf>,
    canonical_sha256: Option<String>,
    alias_sha256: Option<String>,
) -> Result<Plan> {
    seal(Plan {
        state,
        reason,
        canonical,
        alias,
        canonical_sha256,
        alias_sha256,
        left_in_place: Vec::new(),
        earlier_link: None,
        plan_digest: String::new(),
    })
}

/// The `versions` folder a binary's `bin/` folder sits in, when it sits exactly in the layout
/// `<home>/<state folder>/versions/<v>/bin/`. The state folder is the one the HOME resolves to
/// ([`crate::home_root::path`]) or either of the two names ([`crate::home_root::MOAI_DIR`],
/// [`crate::home_state_retire::EARLIER_HOME_STATE`]): a binary in a version folder under the earlier name is in the
/// layout all the same as one under `~/.moai/versions` (SPEC-20261123-update-adopt-unowned
/// REQ-9). Only the folder the binary really sits in is accepted; nothing else under either
/// name is read. Both paths are canonical.
pub(crate) fn versions_dir_of(canonical_home: &Path, bin: &Path) -> Option<PathBuf> {
    if bin.file_name()? != "bin" {
        return None;
    }
    let versions = bin.parent()?.parent()?;
    let state = versions.parent()?;
    let under_a_state_folder = versions.file_name()? == "versions"
        && state.parent()? == canonical_home
        && crate::home_root::is_state_dir_name(state.file_name()?);
    (under_a_state_folder || versions == crate::home_root::path(canonical_home).join("versions"))
        .then(|| versions.to_path_buf())
}

/// The version folder's `bin/` this executable runs from, when it sits exactly in the
/// layout `<home>/<state folder>/versions/<v>/bin/` under either name ([`versions_dir_of`]).
fn layout_bin(home: &Path, exe: &Path) -> Option<PathBuf> {
    let canonical_home = fs::canonicalize(home).ok()?;
    let canonical_exe = fs::canonicalize(exe).ok()?;
    let bin = canonical_exe.parent()?;
    versions_dir_of(&canonical_home, bin).map(|_| bin.to_path_buf())
}

/// Whether `link` is a symbolic link that resolves to the regular file `file` beside it
/// (SPEC-20261127-launcher-bin-layout). Judged by the resolved path and the file kind only,
/// never by the bytes; a link that cannot be resolved is no such link.
fn links_to_sibling(link: &Path, file: &Path) -> bool {
    let kind = |p: &Path| fs::symlink_metadata(p).map(|m| m.file_type());
    kind(link).is_ok_and(|t| t.is_symlink())
        && kind(file).is_ok_and(|t| t.is_file())
        && matches!(
            (fs::canonicalize(link), fs::canonicalize(file)),
            (Ok(a), Ok(b)) if a == b
        )
}

/// Whether a `--version` first line names this very build under either binary name: the
/// signature (`<version> (rust)`) comes after `moai` or after the earlier name `moai-cli`, so
/// the check holds before and after the printed name changes (SPEC-20261121-moai-name REQ-1).
fn is_this_build(first_line: Option<&str>) -> bool {
    first_line
        .and_then(|l| l.split_once(' '))
        .is_some_and(|(name, rest)| {
            matches!(name, "moai" | "moai-cli") && rest == crate::VERSION_SIGNATURE
        })
}

/// Whether `path` is known not to exist (its own metadata, never through a link). Only a
/// `NotFound` answer counts: any other read error (a denied folder, a name below a file) leaves
/// the state unknown, which the caller treats as the closed side, never as "nothing there".
pub fn path_is_absent(path: &Path) -> bool {
    matches!(
        fs::symlink_metadata(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound
    )
}

/// Preview the two names for the executable `exe` (the running binary in the CLI). Reads
/// only; an existing `bin/moai` that is not the same bytes is run once with `--version`.
pub fn plan_for(home: &Path, exe: &Path) -> Result<Plan> {
    let plan = plan_names(home, exe)?;
    let Some(bin) = layout_bin(home, exe) else {
        return Ok(plan);
    };
    seal(Plan {
        left_in_place: left_in_place_of(&bin),
        earlier_link: earlier_link_of(&bin, plan.state),
        ..plan
    })
}

/// The `<version>/bin/<name>` a link target leads to, as the version folder name: the target is
/// read below `versions`, whose folder is canonical (a link's folder part is canonicalized so a
/// HOME that sits behind a link reads the same). The name is `moai`, or `moai-cli` of an earlier
/// release; anything else is no MoAI version file.
fn version_of_target(versions: &Path, target: &Path) -> Option<String> {
    let folder = fs::canonicalize(target.parent()?).ok()?;
    let rest = folder.strip_prefix(versions).ok()?;
    let mut parts = rest.components();
    let version = parts.next()?.as_os_str().to_str()?.to_string();
    (parts.next()?.as_os_str() == "bin" && parts.next().is_none()).then_some(())?;
    let (cli, alias) = exe_names();
    let name = target.file_name()?.to_str()?;
    (name == cli || name == alias).then_some(version)
}

/// Judge `<state home>/bin/moai` against this build's `bin/moai`
/// (SPEC-20261214-install-old-bin-link REQ-9 to REQ-11). Only a link into a version folder of
/// this state home is MoAI's: an older version is `stale`, the very version is `current`, and
/// everything else (a file, a folder, a link elsewhere, a newer or unreadable version, a name
/// whose target is gone) is `kept`. Reads only.
fn earlier_link_of(bin: &Path, main_state: &str) -> Option<EarlierLink> {
    let version_dir = bin.parent()?;
    let versions = version_dir.parent()?;
    let state = versions.parent()?;
    let this_version = version_dir.file_name()?.to_str()?.to_string();
    let (_, alias_name) = exe_names();
    let path = state.join("bin").join(&alias_name);
    let to = bin.join(&alias_name);
    let mut found = EarlierLink {
        state: "absent",
        path: path.clone(),
        kind: "none",
        target: None,
        found_version: None,
        this_version: this_version.clone(),
        to,
        reason: None,
    };
    let meta = match fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(found),
        Err(e) => {
            found.state = "kept";
            found.kind = "other";
            found.reason = Some(format!("it cannot be read ({e}); left as it is"));
            return Some(found);
        }
    };
    let kind = meta.file_type();
    if !kind.is_symlink() {
        found.state = "kept";
        found.kind = if kind.is_dir() {
            "folder"
        } else if kind.is_file() {
            "file"
        } else {
            "other"
        };
        found.reason = Some(format!(
            "it is a {}, not a link MoAI made; left as it is",
            if kind.is_dir() {
                "folder"
            } else if kind.is_file() {
                "regular file"
            } else {
                "special file"
            }
        ));
        return Some(found);
    }
    found.kind = "link";
    let Ok(raw) = fs::read_link(&path) else {
        found.state = "kept";
        found.reason = Some("the link cannot be read; left as it is".into());
        return Some(found);
    };
    found.target = Some(raw.to_string_lossy().into_owned());
    let target = if raw.is_absolute() {
        raw
    } else {
        path.parent().unwrap_or(state).join(raw)
    };
    let Some(version) = version_of_target(versions, &target) else {
        found.state = "kept";
        found.reason = Some(format!(
            "it leads to {}, not a version file MoAI placed; left as it is",
            target.display()
        ));
        return Some(found);
    };
    found.found_version = Some(version.clone());
    if version == this_version {
        found.state = "current";
    } else if main_state == "blocked" {
        found.state = "kept";
        found.reason = Some(format!(
            "bin/moai of version {this_version} is blocked, so the link is not moved to it"
        ));
    } else if crate::headver::is_newer(&this_version, &version) {
        found.state = "stale";
    } else {
        found.state = "kept";
        found.reason = Some(format!(
            "it leads to version {version}, which is not older than {this_version}; left as it is"
        ));
    }
    Some(found)
}

/// The state of the two names, without the list of what an earlier install left.
fn plan_names(home: &Path, exe: &Path) -> Result<Plan> {
    let Some(bin) = layout_bin(home, exe) else {
        return finish(
            "outside_layout",
            Some(format!(
                "this binary is not in the version folder layout ~/{}/versions/<version>/bin/ \
                 or ~/.moai-cli/versions/<version>/bin/; nothing is linked",
                crate::home_root::MOAI_DIR
            )),
            None,
            None,
            None,
            None,
        );
    };
    let (cli_name, alias_name) = exe_names();
    let canonical = bin.join(cli_name);
    let alias = bin.join(alias_name);
    let canonical_ok = fs::symlink_metadata(&canonical).is_ok_and(|m| m.file_type().is_file());
    if !canonical_ok {
        // The shape of a new install: `bin/moai` is a regular file and there is no `bin/moai-cli`
        // at all. Nothing to link and nothing to write (SPEC-20261127-installed-binary-name-moai
        // REQ-5); a `moai-cli` that exists and is not a regular file is still blocked below.
        if path_is_absent(&canonical)
            && fs::symlink_metadata(&alias).is_ok_and(|m| m.file_type().is_file())
        {
            let sha = crate::install::sha256_file(&alias)?;
            return finish("unchanged", None, None, Some(alias), None, Some(sha));
        }
        if links_to_sibling(&canonical, &alias) {
            let sha = crate::install::sha256_file(&alias)?;
            return finish(
                "unchanged",
                None,
                Some(canonical),
                Some(alias),
                Some(sha.clone()),
                Some(sha),
            );
        }
        return finish(
            "blocked",
            Some("bin/moai-cli is missing or not a regular file".into()),
            Some(canonical),
            Some(alias),
            None,
            None,
        );
    }
    let canonical_sha = crate::install::sha256_file(&canonical)?;
    let Ok(meta) = fs::symlink_metadata(&alias) else {
        return finish(
            "create",
            None,
            Some(canonical),
            Some(alias),
            Some(canonical_sha),
            None,
        );
    };
    if !meta.file_type().is_file() {
        if links_to_sibling(&alias, &canonical) {
            return finish(
                "unchanged",
                None,
                Some(canonical),
                Some(alias),
                Some(canonical_sha.clone()),
                Some(canonical_sha),
            );
        }
        return finish(
            "blocked",
            Some("bin/moai is a link or a folder; it is left as it is".into()),
            Some(canonical),
            Some(alias),
            Some(canonical_sha),
            None,
        );
    }
    let alias_sha = crate::install::sha256_file(&alias)?;
    if alias_sha == canonical_sha {
        return finish(
            "unchanged",
            None,
            Some(canonical),
            Some(alias),
            Some(canonical_sha),
            Some(alias_sha),
        );
    }
    // A separate `moai` of this same build (the release bundle carries both binaries) is
    // replaced by the link; anything else is not this tool's to touch.
    let line = crate::install::probe_version(&alias);
    if is_this_build(line.as_deref()) {
        finish(
            "replace_copy",
            None,
            Some(canonical),
            Some(alias),
            Some(canonical_sha),
            Some(alias_sha),
        )
    } else {
        finish(
            "blocked",
            Some(format!(
                "bin/moai is another program (--version: {}); it is left as it is",
                line.as_deref().unwrap_or("no output")
            )),
            Some(canonical),
            Some(alias),
            Some(canonical_sha),
            Some(alias_sha),
        )
    }
}

/// Make the link the plan for `exe` previewed. `now` names the aside copy (compact UTC).
pub fn apply_for(
    home: &Path,
    exe: &Path,
    plan_digest: &str,
    permission: &str,
    now: &str,
) -> Result<Value> {
    if permission.trim().is_empty() {
        return Err("a permission reference is required; nothing was written".into());
    }
    let plan = plan_for(home, exe)?;
    if plan.plan_digest != plan_digest {
        return Err("stale or altered plan; re-preview required, nothing was written".into());
    }
    let mut result = apply_names(&plan, now)?;
    // The earlier command link is judged inside the digest, so a link that changed since the
    // preview already refused above; it is read once more just before the write
    // (SPEC-20261214-install-old-bin-link REQ-12, REQ-13). A failure here reports why and
    // leaves the link as it was; the names written above stay written.
    if let Some(earlier) = plan.earlier_link.as_ref().filter(|_| plan.earlier_stale()) {
        let note = match repoint_earlier(earlier) {
            Ok(()) => {
                if let Some(w) = result["written"].as_array_mut() {
                    w.push(json!(earlier.path.to_string_lossy()));
                } else {
                    result["written"] = json!([earlier.path.to_string_lossy()]);
                }
                json!({"state": "repointed", "path": earlier.path.to_string_lossy(),
                       "from": earlier.target, "to": earlier.to.to_string_lossy()})
            }
            Err(why) => json!({"state": "refused", "path": earlier.path.to_string_lossy(),
                               "reason": why, "written": false}),
        };
        result["earlier_link"] = note;
    }
    Ok(result)
}

/// Point `<state home>/bin/moai` at this build's `bin/moai`: a link made under a temporary name
/// beside it and renamed over the old one, so the name never goes missing. The link is read again
/// first; one that is no longer the previewed link is not touched.
#[cfg(unix)]
fn repoint_earlier(e: &EarlierLink) -> std::result::Result<(), String> {
    let now_target = fs::read_link(&e.path)
        .map_err(|err| format!("the earlier link cannot be read ({err}); nothing was written"))?;
    if Some(now_target.to_string_lossy().as_ref()) != e.target.as_deref() {
        return Err("the earlier link changed since the preview; nothing was written".into());
    }
    let tmp = e
        .path
        .with_file_name(format!(".moai.update-{}", std::process::id()));
    if fs::symlink_metadata(&tmp).is_ok() {
        return Err(format!(
            "{} already exists; nothing was written",
            tmp.display()
        ));
    }
    std::os::unix::fs::symlink(&e.to, &tmp)
        .map_err(|err| format!("could not make the new link ({err}); nothing was written"))?;
    if let Err(err) = fs::rename(&tmp, &e.path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!(
            "could not replace the earlier link ({err}); it still leads to {}",
            now_target.display()
        ));
    }
    Ok(())
}

/// A copy on Windows is judged `kept`, so no repoint is planned there; this is never reached.
#[cfg(not(unix))]
fn repoint_earlier(_e: &EarlierLink) -> std::result::Result<(), String> {
    Err("an earlier link is not repointed on this system; nothing was written".into())
}

/// The two names of this version folder, as the plan previewed them.
fn apply_names(plan: &Plan, now: &str) -> Result<Value> {
    let (Some(canonical), Some(alias)) = (plan.canonical.clone(), plan.alias.clone()) else {
        return Ok(json!({"state": plan.state, "plan_digest": plan.plan_digest, "written": []}));
    };
    let mut aside = None;
    match plan.state {
        "create" => {}
        "replace_copy" => {
            let stamp: String = now.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            let target = alias.with_file_name(format!(
                "moai.replaced-{stamp}{}",
                std::env::consts::EXE_SUFFIX
            ));
            if fs::symlink_metadata(&target).is_ok() {
                return Err(format!(
                    "{} already exists; nothing was written",
                    target.display()
                ));
            }
            fs::rename(&alias, &target).map_err(|e| {
                format!("could not move the separate bin/moai aside ({e}); nothing was written")
            })?;
            aside = Some(target);
        }
        _ => {
            return Ok(json!({
                "state": plan.state,
                "reason": plan.reason,
                "plan_digest": plan.plan_digest,
                "written": [],
            }))
        }
    }
    if let Err(e) = fs::hard_link(&canonical, &alias) {
        if let Some(a) = &aside {
            let back = fs::rename(a, &alias);
            return Err(format!(
                "could not link bin/moai ({e}); the separate copy is {}",
                if back.is_ok() {
                    "back in place".to_string()
                } else {
                    format!("at {}", a.display())
                }
            ));
        }
        return Err(format!(
            "could not link bin/moai ({e}); nothing was written"
        ));
    }
    let linked = crate::install::sha256_file(&alias)?;
    if Some(&linked) != plan.canonical_sha256.as_ref() {
        return Err("bin/moai does not hold bin/moai-cli's bytes after linking".into());
    }
    Ok(json!({
        "state": "applied",
        "plan_digest": plan.plan_digest,
        "linked": alias.to_string_lossy(),
        "to": canonical.to_string_lossy(),
        "moved_aside": aside.map(|a| a.to_string_lossy().into_owned()),
        "written": [alias.to_string_lossy()],
    }))
}
