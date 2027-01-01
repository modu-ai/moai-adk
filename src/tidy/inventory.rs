//! The one bounded walk of the home moai folder (SPEC-20261124-home-tidy-slice2, REQ-1 to
//! REQ-3). It reads directory entries and their own metadata only: a regular file is never
//! opened, a link is never followed, and an entry that is secret-shaped, a secret folder of the
//! HOME name table (the key vault among them), a link or a special file is not even listed below
//! (it is `protected`). Nothing is written.
//!
//! The walk has two uses ([`View`]). The plan's walk decides what may be archived or deleted and
//! does not change with what the inventory reports. The inventory's walk says in addition whether
//! it read an entry whole, what the entry is for and which files under `reports` do not belong.

use super::rules::{self, Class, ItemMode, Measure, Thresholds};
use crate::home_layout;
use serde_json::{json, Value};
use std::fs::{self, Metadata};
#[cfg(unix)]
use std::os::unix::fs::FileTypeExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The limits of one walk.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Nodes visited below one top-level entry.
    pub entries: usize,
    /// Seconds for the whole run.
    pub seconds: u64,
}

/// What a walk is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// `tidy-plan`, `tidy-apply` and the update step: candidates and digest come from this walk.
    Plan,
    /// `tidy-inventory`. It enters no secret folder at any depth. With `measure` every folder is
    /// walked to its full depth and the time limit is shared between them.
    Inventory { measure: bool },
}

/// What a subtree adds up to.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub bytes: u64,
    pub files: u64,
    pub newest: u64,
}

/// One item of a folder kind (a report file, a build folder, a worktree …).
#[derive(Clone, Debug)]
pub struct Item {
    pub path: String,
    pub bytes: u64,
    pub newest: u64,
}

/// How many files of one group were found, with the first few paths.
#[derive(Clone, Default, Debug)]
pub struct Group {
    pub count: u64,
    pub examples: Vec<String>,
}

const EXAMPLES: usize = 5;

impl Group {
    fn add(&mut self, path: &str) {
        self.count += 1;
        if self.examples.len() < EXAMPLES {
            self.examples.push(path.to_string());
        }
    }

    fn json(&self) -> Value {
        json!({"count": self.count, "examples": self.examples})
    }
}

/// The files under `reports` that do not belong there, judged by name, place and size only.
/// Reports and their images are all that belongs under `reports/<project>/`.
#[derive(Clone, Default, Debug)]
pub struct Findings {
    /// A run log larger than this is a large one.
    log_limit: u64,
    pub code: Group,
    pub key_like: Group,
    pub large_log: Group,
    pub outside_project: Group,
}

const CODE_EXTENSIONS: &[&str] = &[
    "bash", "bat", "c", "cjs", "cmd", "cpp", "cs", "go", "h", "hpp", "java", "js", "jsx", "kt",
    "lua", "mjs", "php", "pl", "ps1", "py", "rb", "rs", "sh", "sql", "swift", "ts", "tsx", "zsh",
];
const LOG_EXTENSIONS: &[&str] = &["err", "jsonl", "log", "ndjson", "out", "trace"];

impl Findings {
    /// Judges one node below `reports`. `path` is relative to the home moai folder, `depth` its
    /// distance from `reports`.
    fn note(&mut self, path: &str, name: &str, md: &Metadata, depth: usize) {
        if secret_name(name) {
            self.key_like.add(path);
        }
        if !md.file_type().is_file() {
            return;
        }
        if depth == 1 {
            self.outside_project.add(path);
        }
        let Some((_, ext)) = name.rsplit_once('.') else {
            return;
        };
        let ext = ext.to_ascii_lowercase();
        if CODE_EXTENSIONS.contains(&ext.as_str()) {
            self.code.add(path);
        }
        if LOG_EXTENSIONS.contains(&ext.as_str()) && md.len() > self.log_limit {
            self.large_log.add(path);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.code.count + self.key_like.count + self.large_log.count + self.outside_project.count
            == 0
    }

    /// `measured` is false when `reports` was not read whole: the counts are of what was read.
    pub fn json(&self, measured: bool) -> Value {
        json!({
            "measured": measured,
            "large_log_over_bytes": self.log_limit,
            "code": self.code.json(),
            "key_like": self.key_like.json(),
            "large_log": self.large_log.json(),
            "outside_project": self.outside_project.json(),
        })
    }
}

/// One top-level entry with everything the plan needs.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub class: String,
    pub reason: String,
    pub file_type: &'static str,
    pub stats: Stats,
    pub over_limit: bool,
    /// The walk read all of the entry, so `stats` is its size and not only what was seen.
    pub measured: bool,
    /// The entry is a folder with nothing in it.
    pub empty_dir: bool,
    /// A fact could not be read: the plan keeps the entry.
    pub unreadable: bool,
    /// A secret folder below the entry was not entered (the inventory's walk).
    pub skipped: bool,
    pub items: Vec<Item>,
    pub kind: Option<&'static str>,
    /// Set for the `reports` folder in the inventory's walk.
    pub findings: Option<Findings>,
}

/// One row per folder kind that exists (REQ-3).
#[derive(Clone, Debug)]
pub struct KindRow {
    pub kind: &'static str,
    pub count: u64,
    pub bytes: u64,
    pub oldest: Option<u64>,
    pub newest: Option<u64>,
    pub passed: Vec<&'static str>,
}

pub struct Scan {
    pub moai: PathBuf,
    pub now: u64,
    pub entries: Vec<Entry>,
    pub kinds: Vec<KindRow>,
    /// The walk stopped at its limit before it saw everything (SPEC-20261204-update-progress-tidy
    /// REQ-4): at least one entry's walk hit the entry or time limit.
    pub partial: bool,
}

/// The kinds whose whole subtree the walk visits, in the front group of the visit order
/// (SPEC-20261204-update-progress-tidy REQ-3): their items are the plan's candidates. They are
/// all kinds of [`crate::tidy::rules::KINDS`]; the remaining kinds (`worktrees`, `build`) and
/// every non-kind entry are visited at their top level only — their subtrees are the big ones
/// the 30-second budget used to die in before the candidates were reached. Only the inventory,
/// asked to measure, walks those further.
const FULL_WALK_KINDS: &[&str] = &["reports", "logs", "evidence", "receipts"];

fn full_walk(name: &str) -> bool {
    FULL_WALK_KINDS.contains(&name)
}

/// A name the HOME name table marks as a secret (the key vault among them). Only the secret
/// rows are matched: this runs for every file below `reports`.
fn secret_row(name: &str) -> bool {
    home_layout::HOME_TABLE.iter().any(|row| {
        row.rule == home_layout::Rule::SecretRenameOnly && home_layout::matches(row.name, name)
    })
}

/// A secret by its shape or by the HOME name table.
fn secret_name(name: &str) -> bool {
    secret_row(name) || rules::class_of_name(name).0 == Class::Protected
}

fn secs(t: std::io::Result<SystemTime>) -> u64 {
    t.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file_type_name(md: &Metadata) -> &'static str {
    let t = md.file_type();
    if t.is_symlink() {
        "symlink"
    } else if t.is_dir() {
        "dir"
    } else if t.is_file() {
        "file"
    } else {
        special_type_name(&t)
    }
}

#[cfg(unix)]
fn special_type_name(t: &fs::FileType) -> &'static str {
    if t.is_fifo() {
        "fifo"
    } else if t.is_socket() {
        "socket"
    } else {
        "device"
    }
}

#[cfg(not(unix))]
fn special_type_name(_: &fs::FileType) -> &'static str {
    "device"
}

struct Ctx<'a> {
    left: usize,
    deadline: Instant,
    /// Where the time comes from; a test gives its own.
    clock: &'a dyn Fn() -> Instant,
    /// Whether the deadline stops this walk. A candidate kind's walk is stopped by the entry
    /// limit alone (SPEC-20261207-update-tidy-stable REQ-1): the items that decide the plan
    /// digest must not depend on the clock or the load of the machine. The inventory asked to
    /// measure decides no digest and stops every walk at its share of the time.
    clocked: bool,
    over: bool,
    /// The deadline, not the entry limit, stopped the walk.
    timed_out: bool,
    partial: bool,
    mode: Option<ItemMode>,
    items: Vec<Item>,
    root: PathBuf,
    /// How deep the walk may go below the top-level entry: `0` is unbounded (a candidate
    /// kind), `1` stops after the direct entries (REQ-3).
    max_depth: usize,
    /// A folder was left unread because of `max_depth`.
    cut: bool,
    /// Secret folders below the entry are not entered (the inventory).
    guard_secrets: bool,
    /// A secret folder was left unread.
    skipped: bool,
    findings: Option<Findings>,
}

impl Ctx<'_> {
    fn spend(&mut self) -> bool {
        let late = self.clocked && (self.clock)() > self.deadline;
        if self.left == 0 || late {
            self.over = true;
            self.timed_out |= late;
            return false;
        }
        self.left -= 1;
        true
    }
}

fn merge(a: &mut Stats, b: Stats) {
    a.bytes += b.bytes;
    a.files += b.files;
    a.newest = a.newest.max(b.newest);
}

/// The paths of one folder's listing. A name the system could not give leaves a hole, so with
/// `mark` (the inventory) the folder is not read whole. The plan's walk does not change with it.
fn listed(
    listing: impl Iterator<Item = std::io::Result<PathBuf>>,
    mark: bool,
    partial: &mut bool,
) -> Vec<PathBuf> {
    let mut kids = Vec::new();
    for kid in listing {
        match kid {
            Ok(path) => kids.push(path),
            Err(_) => *partial |= mark,
        }
    }
    kids
}

/// Adds the subtree at `path` (already known as `md`) and returns its stats. `depth` is the
/// distance from the top-level entry.
fn walk(path: &Path, md: &Metadata, depth: usize, ctx: &mut Ctx) -> Stats {
    let mut st = Stats {
        newest: secs(md.modified()),
        ..Stats::default()
    };
    let t = md.file_type();
    // Only the inventory reads a name below the top level; the plan's walk does not.
    let name = (ctx.guard_secrets && depth > 0)
        .then(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .flatten();
    if let (Some(findings), Some(name)) = (ctx.findings.as_mut(), name.as_deref()) {
        let rel = path.strip_prefix(&ctx.root).unwrap_or(path);
        findings.note(&rel.display().to_string(), name, md, depth);
    }
    if t.is_file() {
        st.bytes = md.len();
        st.files = 1;
    } else if t.is_dir() {
        if name.as_deref().is_some_and(secret_name) {
            ctx.skipped = true;
        } else if ctx.max_depth != 0 && depth >= ctx.max_depth {
            ctx.cut = true;
        } else {
            match fs::read_dir(path) {
                Ok(rd) => {
                    let listing = rd.map(|e| e.map(|e| e.path()));
                    let mut kids = listed(listing, ctx.guard_secrets, &mut ctx.partial);
                    kids.sort();
                    for kid in kids {
                        if !ctx.spend() {
                            break;
                        }
                        let Ok(kmd) = fs::symlink_metadata(&kid) else {
                            ctx.partial = true;
                            continue;
                        };
                        let s = walk(&kid, &kmd, depth + 1, ctx);
                        merge(&mut st, s);
                    }
                }
                Err(_) => ctx.partial = true,
            }
        }
    }
    if let Some(mode) = ctx.mode {
        let is_item = match mode {
            ItemMode::Files => t.is_file(),
            ItemMode::Depth(d) => depth == d || (t.is_file() && depth < d && depth > 0),
        };
        if is_item && depth > 0 {
            let rel = path.strip_prefix(&ctx.root).unwrap_or(path);
            ctx.items.push(Item {
                path: rel.display().to_string(),
                bytes: st.bytes,
                newest: st.newest,
            });
        }
    }
    st
}

/// A top-level entry that is walked: a file or a folder that is not protected.
struct Target {
    /// Its place in the entry list.
    at: usize,
    name: String,
    path: PathBuf,
    md: Metadata,
    class: Class,
    why: &'static str,
}

/// What every walk of one run shares.
struct Run<'a> {
    moai: &'a Path,
    now: u64,
    limits: Limits,
    view: View,
    log_limit: u64,
    clock: &'a dyn Fn() -> Instant,
}

impl Run<'_> {
    /// Walks one entry. The flag says the deadline stopped it; the number is how many nodes
    /// below the entry it visited.
    fn entry(&self, target: &Target, deadline: Instant) -> (Entry, bool, usize) {
        let Target {
            name,
            path,
            md,
            class,
            why,
            ..
        } = target;
        let file_type = file_type_name(md);
        let kind = rules::KINDS.iter().copied().find(|k| k == name);
        let inventory = matches!(self.view, View::Inventory { .. });
        let measure = self.view == View::Inventory { measure: true };
        let mut ctx = Ctx {
            left: self.limits.entries,
            deadline,
            clock: self.clock,
            clocked: measure || !full_walk(name),
            over: false,
            timed_out: false,
            partial: false,
            mode: kind.map(rules::item_mode),
            items: Vec::new(),
            root: self.moai.to_path_buf(),
            max_depth: if measure || full_walk(name) { 0 } else { 1 },
            cut: false,
            guard_secrets: inventory,
            skipped: false,
            findings: (inventory && name == "reports" && file_type == "dir").then(|| Findings {
                log_limit: self.log_limit,
                ..Findings::default()
            }),
        };
        let unreadable_top = file_type == "dir" && fs::read_dir(path).is_err();
        let stats = walk(path, md, 0, &mut ctx);
        let empty_dir = file_type == "dir"
            && !unreadable_top
            && fs::read_dir(path)
                .map(|mut r| r.next().is_none())
                .unwrap_or(false);
        let (class_name, reason) = if unreadable_top {
            (
                "unknown".to_string(),
                "unreadable: cannot list the folder".to_string(),
            )
        } else {
            match class {
                Class::Owned => {
                    let age_days = self.now.saturating_sub(stats.newest) / 86_400;
                    if age_days <= rules::STALE_DAYS {
                        ("owned_live".into(), format!("changed {age_days} days ago"))
                    } else {
                        (
                            "owned_stale".into(),
                            format!("no change for {age_days} days"),
                        )
                    }
                }
                Class::RetiredTool => ("retired_tool".into(), why.to_string()),
                Class::OtherProduct => ("other_product".into(), why.to_string()),
                Class::Unknown => ("unknown".into(), why.to_string()),
                Class::Protected => unreachable!("handled above"),
            }
        };
        let reason = if ctx.over {
            format!("{reason}; over_limit: the walk stopped, the size is what was seen")
        } else if ctx.partial && !unreadable_top {
            format!("{reason}; part of it is unreadable")
        } else if inventory && ctx.skipped {
            format!("{reason}; a secret folder below was not entered")
        } else if inventory && ctx.cut {
            format!("{reason}; only its top level was read")
        } else {
            reason
        };
        let entry = Entry {
            name: name.clone(),
            class: class_name,
            reason,
            file_type,
            stats,
            over_limit: ctx.over,
            measured: !(ctx.over || ctx.partial || unreadable_top || ctx.cut || ctx.skipped),
            empty_dir,
            unreadable: unreadable_top || ctx.partial,
            skipped: ctx.skipped,
            items: ctx.items,
            kind,
            findings: ctx.findings,
        };
        (entry, ctx.timed_out, self.limits.entries - ctx.left)
    }
}

/// The deadline of the next walk: an even share of the time left between the `left` walks that
/// are still to run, so that one big folder does not use up the time of those after it.
fn share(now: Instant, end: Instant, left: usize) -> Instant {
    now + end.saturating_duration_since(now) / u32::try_from(left.max(1)).unwrap_or(u32::MAX)
}

/// Walks the home moai folder `moai`.
pub fn scan(
    moai: &Path,
    limits: Limits,
    thresholds: &Thresholds,
    view: View,
) -> Result<Scan, String> {
    scan_at(moai, limits, thresholds, view, &Instant::now)
}

/// [`scan`] with the clock its time limit is read from.
fn scan_at(
    moai: &Path,
    limits: Limits,
    thresholds: &Thresholds,
    view: View,
    clock: &dyn Fn() -> Instant,
) -> Result<Scan, String> {
    let now = secs(Ok(SystemTime::now()));
    let end = clock() + Duration::from_secs(limits.seconds);
    let measure = view == View::Inventory { measure: true };
    let mut names: Vec<(String, PathBuf)> = fs::read_dir(moai)
        .map_err(|e| format!("cannot list `{}`: {}", moai.display(), e.kind()))?
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    // Candidate kinds first, alphabetical inside each group (REQ-3), so the candidates are
    // reached before the budget dies in a big non-candidate folder.
    names.sort_by(|a, b| (!full_walk(&a.0), &a.0).cmp(&(!full_walk(&b.0), &b.0)));
    let mut entries: Vec<Option<Entry>> = Vec::new();
    let mut targets = Vec::new();
    for (name, path) in names {
        let Ok(md) = fs::symlink_metadata(&path) else {
            entries.push(Some(unreadable_entry(&name, "unreadable: no metadata")));
            continue;
        };
        let file_type = file_type_name(&md);
        let (class, why) = rules::class_of_name(&name);
        let secret = class == Class::Protected || secret_row(&name);
        // Protected by what it is, or by its name: only its own directory data is used.
        if file_type != "file" && file_type != "dir" || secret {
            let reason = if file_type != "file" && file_type != "dir" {
                format!("{file_type}_not_followed")
            } else if class == Class::Protected {
                why.to_string()
            } else {
                "secret_folder".to_string()
            };
            entries.push(Some(Entry {
                name,
                class: "protected".into(),
                reason,
                file_type,
                stats: Stats {
                    bytes: md.len(),
                    files: 0,
                    newest: secs(md.modified()),
                },
                over_limit: false,
                // The size of a folder that was not entered is not known.
                measured: file_type != "dir",
                empty_dir: false,
                unreadable: false,
                skipped: false,
                items: Vec::new(),
                kind: None,
                findings: None,
            }));
            continue;
        }
        targets.push(Target {
            at: entries.len(),
            name,
            path,
            md,
            class,
            why,
        });
        entries.push(None);
    }
    let run = Run {
        moai,
        now,
        limits,
        view,
        log_limit: (thresholds.get("logs", "file_mib") * 1_048_576.0) as u64,
        clock,
    };
    let mut late = Vec::new();
    for (done, target) in targets.iter().enumerate() {
        let deadline = if measure {
            share(clock(), end, targets.len() - done)
        } else {
            end
        };
        let (entry, timed_out, seen) = run.entry(target, deadline);
        entries[target.at] = Some(entry);
        if measure && timed_out {
            late.push((target, seen));
        }
    }
    // The time the small folders did not use goes to the ones their first share cut.
    for (done, &(target, first)) in late.iter().enumerate() {
        if clock() >= end {
            break;
        }
        let deadline = share(clock(), end, late.len() - done);
        let (again, timed_out, seen) = run.entry(target, deadline);
        // The time left can be less than the first share was: a second walk the clock stopped
        // replaces the first only when it visited more.
        if !timed_out || seen > first {
            entries[target.at] = Some(again);
        }
    }
    let entries: Vec<Entry> = entries.into_iter().flatten().collect();
    let kinds = rows(&entries, thresholds);
    let partial = entries.iter().any(|e| e.over_limit);
    Ok(Scan {
        moai: moai.to_path_buf(),
        now,
        entries,
        kinds,
        partial,
    })
}

fn unreadable_entry(name: &str, reason: &str) -> Entry {
    Entry {
        name: name.to_string(),
        class: "unknown".into(),
        reason: reason.to_string(),
        file_type: "file",
        stats: Stats::default(),
        over_limit: false,
        measured: false,
        empty_dir: false,
        unreadable: true,
        skipped: false,
        items: Vec::new(),
        kind: None,
        findings: None,
    }
}

fn rows(entries: &[Entry], thresholds: &Thresholds) -> Vec<KindRow> {
    let mut out = Vec::new();
    for kind in rules::KINDS {
        let Some(e) = entries
            .iter()
            .find(|e| e.kind == Some(*kind) && e.file_type == "dir")
        else {
            continue;
        };
        let m = Measure {
            count: e.items.len() as u64,
            bytes: e.items.iter().map(|i| i.bytes).sum(),
            largest_item: e.items.iter().map(|i| i.bytes).max().unwrap_or(0),
        };
        out.push(KindRow {
            kind,
            count: m.count,
            bytes: m.bytes,
            oldest: e.items.iter().map(|i| i.newest).min(),
            newest: e.items.iter().map(|i| i.newest).max(),
            passed: thresholds.passed(kind, &m),
        });
    }
    out
}

fn class_word(class: home_layout::Class) -> &'static str {
    use home_layout::Class as C;
    match class {
        C::Rust => "rust",
        C::ToolAsset => "tool_asset",
        C::ConfigGuide => "config_guide",
        C::Secret => "secret",
        C::UserData => "user_data",
        C::Unknown => "unknown",
    }
}

fn rule_word(rule: home_layout::Rule) -> &'static str {
    use home_layout::Rule as R;
    match rule {
        R::RustName => "rust_name",
        R::GoRetires => "go_retires",
        R::UserDataKeep => "user_data_keep",
        R::SecretRenameOnly => "secret_rename_only",
        R::UnknownKeep => "unknown_keep",
    }
}

/// What the HOME name table says the name is for; the table is only read.
fn layout_json(name: &str) -> Value {
    match home_layout::lookup(name) {
        Some(row) => json!({
            "in_table": true,
            "name": row.name,
            "class": class_word(row.class),
            "rule": rule_word(row.rule),
            "why": row.why,
        }),
        None => json!({"in_table": false}),
    }
}

/// One row of the inventory. `bytes` is empty unless the entry was measured; what was read of an
/// unmeasured one stands in `seen_bytes`, and `files` counts the files that were read. Its
/// newest change is the newest of what was read, which `newest_seen_only` says.
pub fn entry_json(e: &Entry) -> Value {
    let mut v = json!({
        "name": e.name,
        "class": e.class,
        "reason": e.reason,
        "type": e.file_type,
        "bytes": e.measured.then_some(e.stats.bytes),
        "measured": e.measured,
        "newest": e.stats.newest,
        "newest_date": crate::hygiene::utc_date(e.stats.newest),
        "over_limit": e.over_limit,
        "layout": layout_json(&e.name),
    });
    if e.class != "protected" {
        v["files"] = json!(e.stats.files);
        if !e.measured {
            v["seen_bytes"] = json!(e.stats.bytes);
            v["newest_seen_only"] = json!(true);
            v["reason"] = json!(format!(
                "{}; its newest change is of what was read",
                e.reason
            ));
        }
    }
    v
}

pub fn kind_json(r: &KindRow, thresholds: &Thresholds) -> Value {
    json!({
        "kind": r.kind,
        "count": r.count,
        "bytes": r.bytes,
        "oldest": r.oldest,
        "newest": r.newest,
        "thresholds": thresholds.json(r.kind),
        "passed": r.passed,
    })
}

/// The inventory's kind row: a folder that was not read whole has no size, no count and no
/// dates; what was read stands under `seen_`. A threshold it passes on what was read stays
/// passed.
pub fn inventory_kind_json(r: &KindRow, scan: &Scan, thresholds: &Thresholds) -> Value {
    let measured = scan
        .entries
        .iter()
        .any(|e| e.kind == Some(r.kind) && e.measured);
    let mut v = kind_json(r, thresholds);
    v["measured"] = json!(measured);
    if !measured {
        v["seen_bytes"] = v["bytes"].take();
        v["seen_count"] = v["count"].take();
        v["seen_oldest"] = v["oldest"].take();
        v["seen_newest"] = v["newest"].take();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::{listed, scan_at, share, Entry, Limits, Scan, Thresholds, View};
    use std::cell::Cell;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    /// A measuring walk of folders with `files` files each, under a clock that moves one second
    /// each time it is read, so that which walk the time limit stops does not depend on the machine.
    fn measured_by_ticks(folders: &[(&str, usize)], seconds: u64) -> Scan {
        let tmp = tempfile::tempdir().unwrap();
        for (folder, files) in folders {
            let dir = tmp.path().join(folder);
            fs::create_dir(&dir).unwrap();
            for n in 0..*files {
                fs::write(dir.join(format!("f{n:02}")), b"x").unwrap();
            }
        }
        let start = Instant::now();
        let ticks = Cell::new(0_u64);
        let clock = move || {
            let tick = ticks.get();
            ticks.set(tick + 1);
            start + Duration::from_secs(tick)
        };
        let limits = Limits {
            entries: 1_000,
            seconds,
        };
        let thresholds = Thresholds::parse(&[]).unwrap();
        let view = View::Inventory { measure: true };
        scan_at(tmp.path(), limits, &thresholds, view, &clock).unwrap()
    }

    fn named<'a>(scan: &'a Scan, name: &str) -> &'a Entry {
        scan.entries.iter().find(|e| e.name == name).unwrap()
    }

    #[test]
    fn a_big_folder_leaves_the_others_their_time_and_keeps_the_most_it_saw() {
        let scan = measured_by_ticks(&[("a-big", 30), ("b", 2), ("c", 2)], 15);
        for name in ["b", "c"] {
            let e = named(&scan, name);
            assert_eq!((e.measured, e.stats.files), (true, 2), "{name}: {e:?}");
        }
        // Its second walk had less time than its first: what the first saw stays.
        let big = named(&scan, "a-big");
        assert!(big.over_limit && !big.measured, "{big:?}");
        assert!((2..30).contains(&big.stats.files), "{big:?}");
    }

    #[test]
    fn the_folders_their_first_share_cut_split_the_time_left() {
        let folders = [
            ("a-big", 40),
            ("b-big", 40),
            ("c1", 1),
            ("c2", 1),
            ("c3", 1),
            ("c4", 1),
        ];
        let scan = measured_by_ticks(&folders, 100);
        // Each first share reads fewer than 20 files; both second walks read more, and neither
        // takes all that is left.
        for name in ["a-big", "b-big"] {
            let e = named(&scan, name);
            assert!((20..40).contains(&e.stats.files), "{name}: {e:?}");
        }
    }

    #[test]
    fn a_name_the_listing_could_not_give_leaves_the_folder_not_read_whole_in_the_inventory_only() {
        for inventory in [true, false] {
            let listing = vec![
                Ok(PathBuf::from("a")),
                Err(std::io::Error::other("lost")),
                Ok(PathBuf::from("b")),
            ];
            let mut partial = false;
            let kids = listed(listing.into_iter(), inventory, &mut partial);
            assert_eq!(kids, [PathBuf::from("a"), PathBuf::from("b")]);
            assert_eq!(partial, inventory);
        }
    }

    #[test]
    fn a_walk_gets_an_even_share_of_the_time_left() {
        let now = Instant::now();
        let end = now + Duration::from_secs(30);
        assert_eq!(share(now, end, 3), now + Duration::from_secs(10));
        assert_eq!(share(now, end, 1), end);
        // Nothing left: the walk stops at once.
        assert_eq!(share(end, now, 2), end);
    }
}
