//! The whole-file targets of the routing layer: `rules/moai.md`, `rules/moai-flow.md` and
//! `rules/moai-language.md` inside
//! the default Claude config folder `~/.claude`, and the removal of the earlier `moai-routing`
//! block from that folder's `CLAUDE.md` (SPEC-20261122-claude-md-home-routing,
//! SPEC-20261122-claude-md-flow-rule). Any other folder is a consumer row that writes nothing.
//!
//! A rules file is moai's own only while it holds the bytes moai last wrote, the way the style
//! file is (`home_style`): the record is one state file for the default folder (older receipts and
//! state files may name other folders),
//! `home-routing/rules-<12 hex of the sha256 of the folder path>.json`, holding both files'
//! last-written digests. Anything else is a `conflict` and is kept. A link on the way (the
//! config folder, `rules` or the file itself) and a file that is not UTF-8 are
//! conflicts too; only a refused `CLAUDE_CONFIG_DIR` (or an unreadable state file) blocks the
//! layer. The earlier block stays in the user's `CLAUDE.md` until the removal is picked; the
//! removal needs the routing file in place and moai's own, and the block bytes equal to the
//! baseline the earlier version recorded in `home-routing/claude.json`.
//!
//! Nothing here is public: `home_routing` plans, applies and reverts through these functions.

use super::*;
use crate::host_home::{place_in, Host};

/// The routing text: at most this many lines.
pub(super) const ROUTING_LINES: usize = 12;
/// The flow text: at most this many lines and bytes.
pub(super) const FLOW_LINES: usize = 80;
pub(super) const FLOW_BYTES: usize = 5 * 1024;

/// The routing source, checked: the checks of the block source plus the line limit and the
/// `paths` key.
pub(super) fn routing_source(package: &Path) -> Result<String> {
    let text = source(package)?;
    if text.lines().count() > ROUTING_LINES {
        return Err(format!("{SOURCE} must be at most {ROUTING_LINES} lines"));
    }
    if frontmatter_has_paths(&text) {
        return Err(format!("{SOURCE} must not carry a paths key"));
    }
    Ok(text)
}

/// The flow source, checked; `None` when the package has none (a package from before it).
pub(super) fn flow_source(package: &Path) -> Result<Option<String>> {
    let path = package.join(FLOW_SOURCE);
    let text = match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => {
            fs::read_to_string(&path).map_err(|_| format!("{FLOW_SOURCE} is not readable UTF-8"))?
        }
        Ok(_) => return Err(format!("{FLOW_SOURCE} is not a regular file")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(format!("{FLOW_SOURCE} is unreadable")),
    };
    if text.starts_with("---") {
        return Err(format!(
            "{FLOW_SOURCE} must not start with frontmatter (the rule carries no paths key)"
        ));
    }
    if text.lines().count() > FLOW_LINES {
        return Err(format!("{FLOW_SOURCE} must be at most {FLOW_LINES} lines"));
    }
    if text.len() > FLOW_BYTES {
        return Err(format!("{FLOW_SOURCE} must be at most 5 KiB"));
    }
    if text.is_empty() || !text.ends_with('\n') {
        return Err(format!("{FLOW_SOURCE} must end with a newline"));
    }
    Ok(Some(text))
}

/// The language rule source, checked like the flow source; `None` when the package has none
/// (a package from before C-1064). The same line and byte bounds keep the rule short.
pub(super) fn language_source(package: &Path) -> Result<Option<String>> {
    let path = package.join(super::LANGUAGE_SOURCE);
    let text = match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => fs::read_to_string(&path)
            .map_err(|_| format!("{} is not readable UTF-8", super::LANGUAGE_SOURCE))?,
        Ok(_) => return Err(format!("{} is not a regular file", super::LANGUAGE_SOURCE)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(format!("{} is unreadable", super::LANGUAGE_SOURCE)),
    };
    if text.starts_with("---") {
        return Err(format!(
            "{} must not start with frontmatter (the rule carries no paths key)",
            super::LANGUAGE_SOURCE
        ));
    }
    if text.lines().count() > FLOW_LINES {
        return Err(format!(
            "{} must be at most {FLOW_LINES} lines",
            super::LANGUAGE_SOURCE
        ));
    }
    if text.len() > FLOW_BYTES {
        return Err(format!("{} must be at most 5 KiB", super::LANGUAGE_SOURCE));
    }
    if text.is_empty() || !text.ends_with('\n') {
        return Err(format!(
            "{} must end with a newline",
            super::LANGUAGE_SOURCE
        ));
    }
    Ok(Some(text))
}

fn frontmatter_has_paths(text: &str) -> bool {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return false;
    }
    lines
        .take_while(|l| l.trim_end() != "---")
        .any(|l| l.trim_start().starts_with("paths") && l.contains(':'))
}

/// The 12 hex digits that name a config folder's state file.
pub(super) fn folder_id(dir: &Path) -> Result<String> {
    let s = dir.to_str().ok_or("the config folder path is not UTF-8")?;
    let digest = sha(s.as_bytes());
    let hex = digest.strip_prefix("sha256:").unwrap_or(&digest);
    Ok(hex[..12].to_string())
}

/// The files of one config folder moai last wrote.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct RulesState {
    schema_version: u32,
    routing_sha256: Option<String>,
    flow_sha256: Option<String>,
    /// The language rule's last-written digest (C-1064); absent in state files an earlier
    /// build wrote, and absent means not ours.
    #[serde(default)]
    language_sha256: Option<String>,
}

fn state_file(home: &Path, id: &str) -> PathBuf {
    state_root(home).join(format!("rules-{id}.json"))
}

pub(super) fn read_rules_state(home: &Path, id: &str) -> Result<RulesState> {
    plain_dir_or_absent(&crate::home_root::path(home))?;
    plain_dir_or_absent(&state_root(home))?;
    match read_opt(&state_file(home, id))? {
        None => Ok(RulesState {
            schema_version: SCHEMA_VERSION,
            ..RulesState::default()
        }),
        Some(bytes) => {
            let state: RulesState = serde_json::from_slice(&bytes).map_err(|_| {
                "routing state of the config folder is unreadable; inspect it first"
            })?;
            if state.schema_version != SCHEMA_VERSION {
                return Err("routing state of the config folder has an unknown schema".into());
            }
            Ok(state)
        }
    }
}

fn update_rules_state(home: &Path, id: &str, kind: &str, owned: Option<String>) -> Result<()> {
    let mut state = read_rules_state(home, id)?;
    match kind {
        "routing" => state.routing_sha256 = owned,
        "language" => state.language_sha256 = owned,
        _ => state.flow_sha256 = owned,
    }
    write_json(&state_file(home, id), &state)
}

/// What a target holds.
pub(super) enum Cur {
    Absent,
    Bytes(Vec<u8>),
    /// A link on the way, a file that is not regular or not UTF-8, an unreadable file.
    Conflict(String),
}

/// The folder (the config folder or the one a followed link leads to) under which `rel` lies.
fn base_of(home: &Path, dir: &Path, rel: &str) -> Result<PathBuf> {
    Ok(place_in(Host::Claude, home, dir, rel)?.base)
}

/// `base` and every folder from it down to the parent of `rel` must be plain or absent.
fn chain_plain(base: &Path, rel: &str) -> Result<()> {
    plain_dir_or_absent(base)?;
    let mut d = base.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        d.push(part);
        plain_dir_or_absent(&d)?;
    }
    Ok(())
}

fn read_target(base: &Path, rel: &str) -> Cur {
    if let Err(e) = chain_plain(base, rel) {
        return Cur::Conflict(e);
    }
    let path = base.join(rel);
    match current_file(&path) {
        Err(e) => Cur::Conflict(e),
        Ok(None) => Cur::Absent,
        Ok(Some(b)) if std::str::from_utf8(&b).is_err() => {
            Cur::Conflict(format!("{} is not valid UTF-8; kept", path.display()))
        }
        Ok(Some(b)) => Cur::Bytes(b),
    }
}

/// The file's path and what it holds; a refused place is a conflict, never a block.
fn target(home: &Path, dir: &Path, rel: &str) -> (PathBuf, Cur) {
    match base_of(home, dir, rel) {
        Ok(base) => {
            let cur = read_target(&base, rel);
            (base.join(rel), cur)
        }
        Err(e) => (dir.join(rel), Cur::Conflict(e)),
    }
}

fn is_write(action: &str) -> bool {
    action == "create" || action == "merge"
}

/// The three-way plan of a whole file: ours only while it holds the bytes we last wrote.
fn whole_file_plan(path: &Path, cur: &Cur, owned: Option<&str>, rendered: &str) -> FilePlan {
    let mut p = FilePlan {
        path: path.to_string_lossy().into_owned(),
        action: String::new(),
        tracked_by_default: false,
        expected_sha256: None,
        section_id: None,
        baseline_sha256: owned.map(str::to_string),
        rendered_sha256: Some(sha(rendered.as_bytes())),
        detail: None,
    };
    let action = match cur {
        Cur::Conflict(why) => {
            p.detail = Some(why.clone());
            "conflict"
        }
        Cur::Absent => "create",
        Cur::Bytes(b) => {
            let digest = sha(b);
            p.expected_sha256 = Some(digest.clone());
            if b.as_slice() == rendered.as_bytes() {
                if owned == Some(digest.as_str()) {
                    "unchanged"
                } else {
                    p.detail =
                        Some("the file equals the current text; recorded as MoAI's own".into());
                    "merge"
                }
            } else if owned == Some(digest.as_str()) {
                "merge"
            } else {
                p.detail = Some(
                    "the file is not the one MoAI last wrote (edited or someone else's); preserve and review"
                        .into(),
                );
                "conflict"
            }
        }
    };
    p.action = action.into();
    p
}

/// `begin` … `end` in `text`: the start of the begin line and the end of the end line's
/// newline; `None` without markers, an error when they are doubled or out of order.
fn find_block(text: &str, begin: &str, end: &str) -> Result<Option<(usize, usize)>> {
    let mut starts = text.match_indices(begin).map(|(i, _)| i);
    let mut ends = text.match_indices(end).map(|(i, _)| i);
    let (start, finish) = match (starts.next(), ends.next()) {
        (None, None) => return Ok(None),
        (Some(s), Some(e)) if e > s && starts.next().is_none() && ends.next().is_none() => (s, e),
        _ => return Err("malformed managed markers".into()),
    };
    let after_end = finish + end.len();
    let block_end = match text[after_end..].find('\n') {
        Some(n) => after_end + n + 1,
        None => text.len(),
    };
    Ok(Some((start, block_end)))
}

const OLD_BLOCK_WARNING: &str = "a session of a profile that imports this CLAUDE.md may lose the routing text, because such a profile reads no rules folder";

/// The earlier block in the folder's `CLAUDE.md`: offered, removed on the pick, kept with its
/// reason, or waiting for the routing file. `None` when there is nothing to offer.
fn old_block_plan(
    home: &Path,
    dir: &Path,
    baseline: Option<&str>,
    pick: bool,
    routing_in_place: bool,
) -> Option<OldBlockPlan> {
    let (path, cur) = target(home, dir, "CLAUDE.md");
    let mut plan = OldBlockPlan {
        path: path.to_string_lossy().into_owned(),
        action: String::new(),
        expected_sha256: None,
        baseline_sha256: baseline.map(str::to_string),
        detail: None,
    };
    let keep = |mut p: OldBlockPlan, why: String| {
        p.action = "kept".into();
        p.detail = Some(why);
        Some(p)
    };
    let bytes = match cur {
        Cur::Absent => return None,
        Cur::Conflict(why) => return pick.then(|| keep(plan, why)).flatten(),
        Cur::Bytes(b) => b,
    };
    let text = std::str::from_utf8(&bytes).expect("checked UTF-8");
    let (begin, end) = markers(SECTION, "html");
    let (s, e) = match find_block(text, &begin, &end) {
        Ok(None) => return None,
        Ok(Some(range)) => range,
        Err(why) => return pick.then(|| keep(plan, why)).flatten(),
    };
    plan.expected_sha256 = Some(sha(&bytes));
    let Some(base) = baseline else {
        return keep(
            plan,
            "no record of what moai wrote there; the block is kept".into(),
        );
    };
    if sha(&text.as_bytes()[s..e]) != base {
        return keep(
            plan,
            "the block was edited after moai wrote it; it is kept".into(),
        );
    }
    if !routing_in_place {
        plan.action = "waiting".into();
        plan.detail = Some(format!(
            "the block stays until {RULES_FILE} is in place and moai's own; run again after it is written"
        ));
        return Some(plan);
    }
    plan.action = if pick { "remove" } else { "offered" }.into();
    plan.detail = Some(format!(
        "the block is the same text as {RULES_FILE}; removing it is a separate pick: {OLD_BLOCK_WARNING}"
    ));
    Some(plan)
}

/// One config folder's plan, with the plans the apply works from.
pub(super) struct Folder {
    pub row: HostPlan,
    dir: Option<PathBuf>,
    id: String,
    routing: Option<FilePlan>,
    flow: Option<FilePlan>,
    language: Option<FilePlan>,
    old: Option<OldBlockPlan>,
}

impl Folder {
    /// The rules files (`RULES_FILE`, `FLOW_FILE`) of this folder that a confirmed offer token in
    /// `replace` replaces; empty when the folder has no offer or its token is not in the list.
    pub fn replacing(&self, replace: &[String]) -> Vec<&'static str> {
        let Some(offer) = self
            .row
            .conflict_replace
            .as_ref()
            .filter(|o| self.row.preflight == "ok" && replace.contains(&o.confirm_token))
        else {
            return Vec::new();
        };
        [RULES_FILE, FLOW_FILE, LANGUAGE_FILE]
            .into_iter()
            .filter(|rel| offer.files.iter().any(|c| c.path == *rel))
            .collect()
    }

    pub fn writes(&self) -> bool {
        self.row.preflight == "ok"
            && (self.routing.iter().any(|p| is_write(&p.action))
                || self.flow.iter().any(|p| is_write(&p.action))
                || self.language.iter().any(|p| is_write(&p.action))
                || self.old.iter().any(|p| p.action == "remove")
                || self.row.legacy_flow.is_some())
    }
}

/// The sha256 values the earlier routing receipts recorded for the flow rule at its earlier path
/// (`rules/moai/flow.md`, entries of kind `flow`) in the config folder `dir`.
fn recorded_legacy_flow_digests(home: &Path, dir: &Path) -> Vec<String> {
    const MAX_RECEIPTS: usize = 256;
    let receipts = state_root(home).join("receipts");
    let Ok(entries) = fs::read_dir(&receipts) else {
        return Vec::new();
    };
    let mut digests = Vec::new();
    for entry in entries.flatten().take(MAX_RECEIPTS) {
        let file = entry.path().join("receipt.json");
        if !fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let Ok(bytes) = fs::read(&file) else { continue };
        let Ok(receipt) = serde_json::from_slice::<Receipt>(&bytes) else {
            continue;
        };
        for e in receipt.entries.iter().filter(|e| {
            e.kind.as_deref() == Some("flow")
                && e.config_dir
                    .as_deref()
                    .is_none_or(|d| same_folder(Path::new(d), dir))
        }) {
            digests.push(e.after_sha256.clone());
        }
    }
    digests
}

/// REQ-14: the earlier flow rule file is offered for removal only when it is a plain file whose
/// digest an earlier routing receipt recorded for that path; any other bytes are the user's.
fn legacy_flow_plan(
    home: &Path,
    dir: &Path,
    backup_root: &std::result::Result<PathBuf, String>,
) -> (Option<LegacyFlowPlan>, Option<crate::update::BackupBlocked>) {
    let none = (None, None);
    let Ok(base) = base_of(home, dir, LEGACY_FLOW_FILE) else {
        return none;
    };
    let Cur::Bytes(bytes) = read_target(&base, LEGACY_FLOW_FILE) else {
        return none;
    };
    let digest = sha(&bytes);
    if !recorded_legacy_flow_digests(home, dir).contains(&digest) {
        return none;
    }
    // REQ-19: the removal needs its backup; with no usable backup folder the file stays.
    let backup_root = match backup_root {
        Ok(root) => root,
        Err(why) => {
            return (
                None,
                Some(crate::update::BackupBlocked {
                    step: "flow-rule-removal".into(),
                    reason: why.clone(),
                }),
            )
        }
    };
    (
        Some(LegacyFlowPlan {
            path: base.join(LEGACY_FLOW_FILE).to_string_lossy().into_owned(),
            action: "remove".into(),
            sha256: digest,
            backup_root: backup_root.to_string_lossy().into_owned(),
            backup_layout: format!(
                "<apply UTC>-claude-flow-rule/{LEGACY_FLOW_FILE} (a copy of the file, taken \
                 before it is removed; a second run in the same second uses \
                 <apply UTC>.2-claude-flow-rule)"
            ),
        }),
        None,
    )
}

/// REQ-15: copies the earlier flow rule file into a new backup folder, then removes it. The file
/// is read again first and must still have the planned digest; a failed copy leaves it in place.
/// The copy is the way back, so the removal has no receipt entry.
fn remove_legacy_flow(
    j: &mut Journal,
    dir: &Path,
    plan: &LegacyFlowPlan,
) -> Result<serde_json::Value> {
    let changed = || format!("{} changed since the plan; re-preview required", plan.path);
    let base = base_of(j.home, dir, LEGACY_FLOW_FILE)?;
    let Cur::Bytes(before) = read_target(&base, LEGACY_FLOW_FILE) else {
        return Err(changed());
    };
    if sha(&before) != plan.sha256 {
        return Err(changed());
    }
    crate::update::test_fault("flow_rule_backup")?;
    let backups = crate::home_root::backup_root(j.home)?;
    crate::update::refuse_backup_roots(j.home, &backups)?;
    fs::create_dir_all(&backups).map_err(|_| "backup directory unavailable")?;
    crate::update::refuse_state_symlinks(&backups, "backup")?;
    let backup = crate::update::create_backup_dir(
        &backups,
        &crate::update::compact_stamp(),
        "claude-flow-rule",
    )?;
    let copy = backup.join(LEGACY_FLOW_FILE);
    publish_exclusive(&copy, &before)?;
    if read_opt(&copy)?.map(|b| sha(&b)) != Some(plan.sha256.clone()) {
        return Err("the flow rule backup copy does not match its source".into());
    }
    let target = base.join(LEGACY_FLOW_FILE);
    match read_target(&base, LEGACY_FLOW_FILE) {
        Cur::Bytes(now) if sha(&now) == plan.sha256 => {}
        _ => return Err(changed()),
    }
    fs::remove_file(&target).map_err(|_| format!("{} not removed", target.display()))?;
    let mut done = serde_json::json!({
        "path": target.to_string_lossy(),
        "backup": backup.to_string_lossy(),
    });
    // REQ-22: the folder that held the file goes too when nothing else is in it. One
    // `remove_dir` (never recursive) refuses a folder with any entry, so another file, a link or
    // a subfolder keeps it; a folder that is itself a link is never removed.
    if let Some(folder) = target.parent() {
        let plain = fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir());
        if plain && fs::remove_dir(folder).is_ok() {
            done["folder_removed"] = serde_json::json!(folder.to_string_lossy());
        }
    }
    Ok(done)
}

/// Two paths name the same folder: equal real paths, or equal as written when either cannot be
/// resolved.
pub(super) fn same_folder(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// `path` with every link resolved as far as it exists, and the part that does not exist yet
/// appended as written; `None` when that part holds `..` or anything but plain names.
fn resolved_loosely(path: &Path) -> Option<PathBuf> {
    let mut rest = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        match fs::canonicalize(&cur) {
            Ok(mut real) => {
                real.extend(rest.iter().rev());
                return Some(real);
            }
            Err(_) => {
                rest.push(cur.file_name()?.to_os_string());
                cur = cur.parent()?.to_path_buf();
            }
        }
    }
}

/// Why a folder other than the default one does not read the default folder's `rules`; `None`
/// when its `rules` is a link to it, also while that folder does not exist yet.
fn not_reaching(dir: &Path, default_rules: &Path) -> Option<String> {
    let rules = dir.join("rules");
    match fs::symlink_metadata(&rules) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Some(format!("{} does not exist", rules.display()))
        }
        Err(_) => Some(format!("{} is unreadable", rules.display())),
        Ok(m) if m.file_type().is_symlink() => {
            let target = fs::read_link(&rules).ok()?;
            let target = if target.is_absolute() {
                target
            } else {
                dir.join(target)
            };
            match (resolved_loosely(&target), resolved_loosely(default_rules)) {
                (Some(a), Some(b)) if a == b => None,
                _ => Some(format!(
                    "{} is a link to {}, not to {}",
                    rules.display(),
                    target.display(),
                    default_rules.display()
                )),
            }
        }
        Ok(_) => Some(format!(
            "{} is a real folder or file, not a link",
            rules.display()
        )),
    }
}

/// A folder other than the default one (the one `CLAUDE_CONFIG_DIR` names, or one the user
/// picked) holds no copy: its row says `linked` when its `rules` is a link to the default
/// folder's (the file is the one planned there, a conflict there stays a conflict) and
/// `not_linked` with the way to read the one copy otherwise. Nothing is written and no state is
/// kept for it; making the link is the user's.
pub(super) fn consumer_folder(dir: &Path, default: &Folder) -> Folder {
    let row = |preflight: &str, reason: Option<String>, section, flow, language| HostPlan {
        host: "claude".into(),
        config_dir: dir.to_string_lossy().into_owned(),
        file: dir.join(RULES_FILE).to_string_lossy().into_owned(),
        preflight: preflight.into(),
        blocked_reason: reason,
        section,
        flow,
        language,
        old_block: None,
        legacy_flow: None,
        backup_blocked: Vec::new(),
        conflict_replace: None,
    };
    let folder = |row: HostPlan,
                  routing: Option<FilePlan>,
                  flow: Option<FilePlan>,
                  language: Option<FilePlan>| Folder {
        row,
        dir: None,
        id: String::new(),
        routing,
        flow,
        language,
        old: None,
    };
    let Some(default_dir) = default.dir.as_deref() else {
        let why = default
            .row
            .blocked_reason
            .clone()
            .unwrap_or_else(|| "the default folder is blocked".into());
        return folder(
            row(
                "blocked",
                Some(format!(
                    "the default folder {} is blocked: {why}",
                    default.row.config_dir
                )),
                None,
                None,
                None,
            ),
            None,
            None,
            None,
        );
    };
    let default_rules = default_dir.join("rules");
    let why = not_reaching(dir, &default_rules);
    let consume = |rel: &str, theirs: &Option<FilePlan>| -> Option<FilePlan> {
        let t = theirs.as_ref()?;
        let mut p = t.clone();
        match &why {
            // A file the run would write, or one already current, is the one planned in the
            // default folder: the profile reads it through the link and no second copy is
            // written. A conflict and a held file keep their state (D-3), so the screen folds
            // the conflict into the default row and shows a held file as held, never as fine
            // through a link.
            None if t.action == "unchanged" || is_write(&t.action) => {
                p.action = "linked".into();
                p.detail = Some(format!(
                    "reached through a link: the file is the one planned for {}; no second copy",
                    default.row.config_dir
                ));
            }
            None => {}
            Some(why) => {
                p.path = dir.join(rel).to_string_lossy().into_owned();
                p.action = "not_linked".into();
                p.expected_sha256 = None;
                p.baseline_sha256 = None;
                p.detail = Some(format!(
                    "moai keeps the one copy in {}; it writes none here. {why}; to read it here, link {} to {} or import its files from this folder's CLAUDE.md (moai makes no link and changes nothing here)",
                    default.row.config_dir,
                    dir.join("rules").display(),
                    default_rules.display()
                ));
            }
        }
        Some(p)
    };
    let routing = consume(RULES_FILE, &default.routing);
    let flow = consume(FLOW_FILE, &default.flow);
    let language = consume(LANGUAGE_FILE, &default.language);
    folder(
        row("ok", None, routing.clone(), flow.clone(), language.clone()),
        routing,
        flow,
        language,
    )
}

/// The default folder's plan: `dir` is `~/.claude`, or the refusal of `CLAUDE_CONFIG_DIR`.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_folder(
    home: &Path,
    dir: Result<PathBuf>,
    routing_text: &str,
    flow_text: Option<&str>,
    language_text: Option<&str>,
    pick: bool,
) -> Folder {
    let blocked = |dir: &Path, reason: String| Folder {
        row: HostPlan {
            host: "claude".into(),
            config_dir: dir.to_string_lossy().into_owned(),
            file: dir.join(RULES_FILE).to_string_lossy().into_owned(),
            preflight: "blocked".into(),
            blocked_reason: Some(reason),
            section: None,
            flow: None,
            language: None,
            old_block: None,
            legacy_flow: None,
            backup_blocked: Vec::new(),
            conflict_replace: None,
        },
        dir: None,
        id: String::new(),
        routing: None,
        flow: None,
        language: None,
        old: None,
    };
    let dir = match dir {
        Ok(d) => d,
        Err(e) => return blocked(&home.join(Host::Claude.default_dir()), e),
    };
    let state = folder_id(&dir).and_then(|id| read_rules_state(home, &id).map(|s| (id, s)));
    let (id, state) = match state {
        Ok(v) => v,
        Err(e) => return blocked(&dir, e),
    };
    let (rpath, rcur) = target(home, &dir, RULES_FILE);
    let routing = whole_file_plan(&rpath, &rcur, state.routing_sha256.as_deref(), routing_text);
    let mut flow = flow_text.map(|t| {
        let (path, cur) = target(home, &dir, FLOW_FILE);
        whole_file_plan(&path, &cur, state.flow_sha256.as_deref(), t)
    });
    let mut language = language_text.map(|t| {
        let (path, cur) = target(home, &dir, LANGUAGE_FILE);
        whole_file_plan(&path, &cur, state.language_sha256.as_deref(), t)
    });
    // `update` asks the routing row alone whether anything is written, so a flow write behind a
    // routing conflict would make its "nothing to apply" untrue: the flow file waits. The detail
    // names the waiting file by its raw path so the JSON and the screen tell the same fact; the
    // screen folds the path when it prints (SPEC-20261205-update-conflict-visibility D-1).
    // The language rule waits the same way (C-1064).
    if routing.action == "conflict" {
        if let Some(f) = flow.as_mut().filter(|f| is_write(&f.action)) {
            f.action = "held".into();
            f.detail = Some(format!(
                "{RULES_FILE} is a conflict; {} waits until that is resolved",
                f.path
            ));
        }
        if let Some(f) = language.as_mut().filter(|f| is_write(&f.action)) {
            f.action = "held".into();
            f.detail = Some(format!(
                "{RULES_FILE} is a conflict; {} waits until that is resolved",
                f.path
            ));
        }
    }
    // A flow rule an earlier build wrote below `rules/moai/` is offered for removal after a backup
    // when an earlier routing receipt recorded its digest; any other bytes stay where they are and
    // the preview names the file.
    let backups = crate::home_root::backup_root(home);
    let (legacy, backup_blocked) = legacy_flow_plan(home, &dir, &backups);
    // SPEC-20261207-update-conflict-replace REQ-2, REQ-8: the rules files that are in conflict
    // (plain bytes that are not the ones moai last wrote; a link or a file that is not text has
    // no digest and stays as the preview names it) are offered for a backup and a replacement.
    // A flow file that waits behind a routing conflict is no conflict of its own.
    let conflict_file = |rel: &str, p: &FilePlan| {
        (p.action == "conflict")
            .then(|| {
                Some(crate::update::ConflictFile {
                    path: rel.to_string(),
                    current_sha256: p.expected_sha256.clone()?,
                    new_sha256: p.rendered_sha256.clone()?,
                })
            })
            .flatten()
    };
    let offered: Vec<crate::update::ConflictFile> = conflict_file(RULES_FILE, &routing)
        .into_iter()
        .chain(flow.as_ref().and_then(|f| conflict_file(FLOW_FILE, f)))
        .chain(
            language
                .as_ref()
                .and_then(|f| conflict_file(LANGUAGE_FILE, f)),
        )
        .collect();
    let (conflict_replace, conflict_blocked) =
        crate::update::layer_conflict_offer("routing", "claude", offered, &backups);
    if let Some(f) = flow.as_mut() {
        let old = dir.join(LEGACY_FLOW_FILE);
        if legacy.is_none() && backup_blocked.is_none() && fs::symlink_metadata(&old).is_ok() {
            let note = format!(
                "an earlier build wrote {}; it is left in place for you to delete",
                old.display()
            );
            f.detail = Some(match f.detail.take() {
                Some(d) => format!("{d}; {note}"),
                None => note,
            });
        }
    }
    let in_place =
        matches!(&rcur, Cur::Bytes(b) if state.routing_sha256.as_deref() == Some(sha(b).as_str()));
    // The earlier block's baseline belongs to the default folder, where moai keeps the one copy.
    let baseline = read_state(home, "claude").ok().and_then(|s| s.block_sha256);
    let old = old_block_plan(home, &dir, baseline.as_deref(), pick, in_place);
    // `update` asks the routing row alone whether anything is written: when only the flow file
    // or the language rule changes, the row carries that action so the layer still counts as a
    // write (the flow rule wins when both change; the language rule is named when it is the one).
    let mut section = routing.clone();
    if section.action == "unchanged" {
        if let Some(f) = flow.as_ref().filter(|f| is_write(&f.action)) {
            section.action = f.action.clone();
            section.detail = Some(format!(
                "{RULES_FILE} is unchanged; the flow rule file {} is {}",
                f.path, f.action
            ));
        } else if let Some(f) = language.as_ref().filter(|f| is_write(&f.action)) {
            section.action = f.action.clone();
            section.detail = Some(format!(
                "{RULES_FILE} is unchanged; the language rule file {} is {}",
                f.path, f.action
            ));
        }
    }
    Folder {
        row: HostPlan {
            host: "claude".into(),
            config_dir: dir.to_string_lossy().into_owned(),
            file: rpath.to_string_lossy().into_owned(),
            preflight: "ok".into(),
            blocked_reason: None,
            section: Some(section),
            flow: flow.clone(),
            language: language.clone(),
            old_block: old.clone(),
            legacy_flow: legacy.clone(),
            backup_blocked: backup_blocked.into_iter().chain(conflict_blocked).collect(),
            conflict_replace,
        },
        dir: Some(dir),
        id,
        routing: Some(routing),
        flow,
        language,
        old,
    }
}

/// The missing folders from `base`'s first existing ancestor down to the parent of `rel`,
/// created top down; their paths, for the receipt.
fn make_parents(base: &Path, rel: &str) -> Result<Vec<String>> {
    let mut chain = vec![base.to_path_buf()];
    let mut d = base.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    for part in &parts[..parts.len() - 1] {
        d.push(part);
        chain.push(d.clone());
    }
    let mut above = Vec::new();
    let mut up = base.parent();
    while let Some(a) = up {
        if fs::symlink_metadata(a).is_ok() {
            break;
        }
        above.push(a.to_path_buf());
        up = a.parent();
    }
    above.reverse();
    let mut created = Vec::new();
    for dir in above.into_iter().chain(chain) {
        match fs::symlink_metadata(&dir) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&dir).map_err(|_| format!("{} unavailable", dir.display()))?;
                created.push(dir.to_string_lossy().into_owned());
            }
            Err(_) => return Err(format!("{} is unreadable", dir.display())),
        }
    }
    chain_plain(base, rel)?;
    Ok(created)
}

struct Journal<'a> {
    home: &'a Path,
    receipt_dir: &'a Path,
    receipt: &'a mut Receipt,
}

impl Journal<'_> {
    fn save(&self) -> Result<()> {
        write_json(&self.receipt_dir.join("receipt.json"), &*self.receipt)
    }
}

fn write_rules_file(
    j: &mut Journal,
    dir: &Path,
    id: &str,
    kind: &str,
    rel: &str,
    plan: &FilePlan,
    text: &str,
) -> Result<()> {
    let base = base_of(j.home, dir, rel)?;
    let before = match read_target(&base, rel) {
        Cur::Absent => None,
        Cur::Bytes(b) => Some(b),
        Cur::Conflict(why) => return Err(why),
    };
    if before.as_deref().map(sha) != plan.expected_sha256 {
        return Err(format!(
            "{} changed since the plan; re-preview required",
            plan.path
        ));
    }
    let target = base.join(rel);
    let created = make_parents(&base, rel)?;
    if let Some(b) = &before {
        publish_exclusive(&j.receipt_dir.join(format!("{kind}-{id}.before")), b)?;
    }
    match &before {
        Some(b) => publish_replace(&target, Some(b), text.as_bytes())?,
        None => publish_exclusive(&target, text.as_bytes())?,
    }
    j.receipt.entries.push(ReceiptEntry {
        host: "claude".into(),
        kind: Some(kind.into()),
        config_dir: Some(dir.to_string_lossy().into_owned()),
        action: plan.action.clone(),
        before_sha256: before.as_deref().map(sha),
        after_sha256: sha(text.as_bytes()),
        baseline_before: plan.baseline_sha256.clone(),
        created_dirs: created,
    });
    j.save()?;
    update_rules_state(j.home, id, kind, Some(sha(text.as_bytes())))
}

fn remove_old_block(j: &mut Journal, dir: &Path, id: &str, plan: &OldBlockPlan) -> Result<()> {
    let base = base_of(j.home, dir, "CLAUDE.md")?;
    let Cur::Bytes(before) = read_target(&base, "CLAUDE.md") else {
        return Err(format!(
            "{} changed since the plan; re-preview required",
            plan.path
        ));
    };
    if Some(sha(&before)) != plan.expected_sha256 {
        return Err(format!(
            "{} changed since the plan; re-preview required",
            plan.path
        ));
    }
    let text = std::str::from_utf8(&before).map_err(|_| "target is not UTF-8")?;
    let (begin, end) = markers(SECTION, "html");
    let (s, e) = find_block(text, &begin, &end)?.ok_or("the block is gone; re-preview required")?;
    if Some(sha(&text.as_bytes()[s..e])) != plan.baseline_sha256 {
        return Err("the block changed since the plan; re-preview required".into());
    }
    let out = format!("{}{}", &text[..s], &text[e..]);
    publish_exclusive(
        &j.receipt_dir.join(format!("old_block-{id}.before")),
        &before,
    )?;
    let target = base.join("CLAUDE.md");
    publish_replace(&target, Some(&before), out.as_bytes())?;
    j.receipt.entries.push(ReceiptEntry {
        host: "claude".into(),
        kind: Some("old_block".into()),
        config_dir: Some(dir.to_string_lossy().into_owned()),
        action: "remove".into(),
        before_sha256: Some(sha(&before)),
        after_sha256: sha(out.as_bytes()),
        baseline_before: plan.baseline_sha256.clone(),
        created_dirs: Vec::new(),
    });
    j.save()?;
    write_json(
        &state_root(j.home).join("claude.json"),
        &HostState {
            schema_version: SCHEMA_VERSION,
            block_sha256: None,
        },
    )
}

/// Writes one folder's files, the routing file, the flow file, then the removal of the earlier
/// block; the paths written. `replace` holds the confirmed conflict replacement tokens.
#[allow(clippy::too_many_arguments)]
pub(super) fn apply_folder(
    home: &Path,
    receipt_dir: &Path,
    receipt: &mut Receipt,
    f: &Folder,
    routing_text: &str,
    flow_text: Option<&str>,
    language_text: Option<&str>,
    removed: &mut Vec<serde_json::Value>,
    replace: &[String],
) -> Result<Vec<String>> {
    let (Some(dir), true) = (&f.dir, f.row.preflight == "ok") else {
        return Ok(Vec::new());
    };
    let plan_digest = receipt.plan_digest.clone();
    let mut j = Journal {
        home,
        receipt_dir,
        receipt,
    };
    let mut written = Vec::new();
    // SPEC-20261207-update-conflict-replace REQ-3, REQ-4: a confirmed replacement copies the
    // conflicting files into a backup folder before the first write; a copy that fails stops
    // the folder with nothing written. The files are then written like a merge.
    let replaced = f.replacing(replace);
    if let Some(offer) = f
        .row
        .conflict_replace
        .as_ref()
        .filter(|_| !replaced.is_empty())
    {
        let named: Vec<crate::update::AdoptFile> = offer
            .files
            .iter()
            .map(|c| crate::update::AdoptFile {
                path: c.path.clone(),
                sha256: c.current_sha256.clone(),
                matched: "conflict".into(),
            })
            .collect();
        let base = base_of(j.home, dir, RULES_FILE)?;
        crate::update::adopt_backup(
            j.home,
            "claude",
            &base,
            &named,
            "routing-conflict",
            &plan_digest,
        )
        .map_err(|e| format!("conflict backup failed; nothing written: {e}"))?;
    }
    let as_write = |p: &FilePlan, rel: &str| {
        let mut p = p.clone();
        if replaced.contains(&rel) {
            p.action = "merge".into();
        }
        p
    };
    if let Some(p) = f
        .routing
        .as_ref()
        .map(|p| as_write(p, RULES_FILE))
        .filter(|p| is_write(&p.action))
    {
        write_rules_file(&mut j, dir, &f.id, "routing", RULES_FILE, &p, routing_text)?;
        written.push(p.path.clone());
    }
    if let (Some(p), Some(text)) = (
        f.flow
            .as_ref()
            .map(|p| as_write(p, FLOW_FILE))
            .filter(|p| is_write(&p.action)),
        flow_text,
    ) {
        write_rules_file(&mut j, dir, &f.id, "moai_flow", FLOW_FILE, &p, text)?;
        written.push(p.path.clone());
    }
    if let (Some(p), Some(text)) = (
        f.language
            .as_ref()
            .map(|p| as_write(p, LANGUAGE_FILE))
            .filter(|p| is_write(&p.action)),
        language_text,
    ) {
        write_rules_file(&mut j, dir, &f.id, "language", LANGUAGE_FILE, &p, text)?;
        written.push(p.path.clone());
    }
    if let Some(p) = f.row.legacy_flow.as_ref().filter(|p| p.action == "remove") {
        removed.push(remove_legacy_flow(&mut j, dir, p)?);
        written.push(p.path.clone());
    }
    if let Some(p) = f.old.as_ref().filter(|p| p.action == "remove") {
        remove_old_block(&mut j, dir, &f.id, p)?;
        written.push(p.path.clone());
    }
    Ok(written)
}

/// One entry of a receipt undone: `Ok(Ok(path))` when restored, `Ok(Err(skipped))` when left
/// as it is, with the entry's file named.
pub(super) fn revert_entry(
    home: &Path,
    receipt_dir: &Path,
    e: &ReceiptEntry,
) -> Result<std::result::Result<String, serde_json::Value>> {
    let kind = e.kind.as_deref().unwrap_or("old_block");
    let rel = match kind {
        "routing" => RULES_FILE,
        // An entry of kind `flow` is the earlier layout's (`rules/moai/flow.md`).
        "moai_flow" => FLOW_FILE,
        "language" => LANGUAGE_FILE,
        "flow" => LEGACY_FLOW_FILE,
        "old_block" => "CLAUDE.md",
        _ => return Err("routing receipt names an unknown entry kind".into()),
    };
    let skip = |path: &Path, reason: String| {
        Ok(Err(serde_json::json!({
            "host": e.host, "kind": kind, "path": path.to_string_lossy(), "reason": reason,
        })))
    };
    let dir = match &e.config_dir {
        Some(d) if !Path::new(d).is_absolute() => {
            return Err("routing receipt names a relative config folder".into())
        }
        Some(d) => PathBuf::from(d),
        None => match crate::host_home::resolve_named(&e.host, home) {
            Ok(d) => d,
            Err(why) => {
                return skip(&home.join(rel), format!("host_folder_not_plain: {why}"));
            }
        },
    };
    let base = match base_of(home, &dir, rel).and_then(|b| chain_plain(&b, rel).map(|()| b)) {
        Ok(b) => b,
        Err(why) => return skip(&dir.join(rel), format!("host_folder_not_plain: {why}")),
    };
    let target = base.join(rel);
    let current = match current_file(&target) {
        Ok(c) => c,
        Err(why) => return skip(&target, format!("file_not_plain: {why}")),
    };
    // SPEC-20261125-flow-receipt-revert-slot REQ-1: a current apply copies the earlier layout's
    // flow rule file to a backup folder and removes it, with no receipt entry. An entry of that
    // kind that created its file (`before_sha256` null) and finds it gone has nothing left to
    // undo: it counts as reverted and goes on to give the slot back. An absent file of any other
    // entry, or of one that replaced earlier bytes (REQ-3), stays a skip.
    let gone = kind == "flow" && e.before_sha256.is_none() && current.is_none();
    if !gone && current.as_deref().map(sha) != Some(e.after_sha256.clone()) {
        return skip(&target, "user_changed_since_apply".into());
    }
    match (&e.before_sha256, current) {
        // Only reachable when `gone`: the check above skipped every other absent file.
        (_, None) => {}
        (None, Some(_)) => {
            fs::remove_file(&target).map_err(|_| format!("{} not removed", target.display()))?;
            for d in e.created_dirs.iter().rev() {
                // Only a real, empty folder this apply made goes; `remove_dir` refuses the rest.
                if fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) {
                    let _ = fs::remove_dir(d);
                }
            }
        }
        (Some(before_sha), Some(current)) => {
            let name = if e.kind.is_some() {
                format!("{kind}-{}.before", folder_id(&dir)?)
            } else {
                format!("{}.before", e.host)
            };
            let before = read_opt(&receipt_dir.join(name))?
                .ok_or("before bytes missing from the receipt")?;
            if &sha(&before) != before_sha {
                return Err("before bytes do not match the receipt".into());
            }
            publish_replace(&target, Some(&current), &before)?;
        }
    }
    if kind == "old_block" {
        let mut state = read_state(home, &e.host)?;
        state.block_sha256 = e.baseline_before.clone();
        write_json(&state_root(home).join(format!("{}.json", e.host)), &state)?;
    } else {
        let id = folder_id(&dir)?;
        // The earlier layout's entry shares the flow slot with the current file: while that file
        // still holds the recorded digest the slot is its, not this entry's.
        if !(kind == "flow" && current_flow_holds_slot(home, &dir, &id)?) {
            update_rules_state(home, &id, kind, e.baseline_before.clone())?;
        }
    }
    Ok(Ok(target.to_string_lossy().into_owned()))
}

/// `true` when `rules/moai-flow.md` of the config folder is a plain file holding the bytes whose
/// digest the state's `flow_sha256` records (SPEC-20261124-flow-receipt-slots); any other case,
/// a link or an unreadable file included, is `false`.
fn current_flow_holds_slot(home: &Path, dir: &Path, id: &str) -> Result<bool> {
    let Some(slot) = read_rules_state(home, id)?.flow_sha256 else {
        return Ok(false);
    };
    let Ok(base) =
        base_of(home, dir, FLOW_FILE).and_then(|b| chain_plain(&b, FLOW_FILE).map(|()| b))
    else {
        return Ok(false);
    };
    Ok(matches!(current_file(&base.join(FLOW_FILE)), Ok(Some(b)) if sha(&b) == slot))
}
