//! The read-only tidy plan (SPEC-20261124-home-tidy-slice2, REQ-5 to REQ-8). It names each
//! candidate with an action, the rule that made it one and the reason, offers only what the
//! rules reach, and gives the digest of its candidate list, which `tidy-apply` confirms.
//!
//! What needs git proof (worktrees, build folders, evidence landed, receipt trees) is kept with
//! `proof_pending`; what no one is known to write (`logs`) is kept as unknown; another product
//! and every protected entry are kept as listed; the Go-era names of `rules::KEPT_GO_DATA` are
//! kept. The only `delete` is an empty folder of the retired-tool class.

use super::inventory::{Entry, Item, KindRow, Scan};
use super::rules::{Measure, Thresholds};
use serde_json::{json, Value};
use std::collections::BTreeMap;

struct Planned {
    path: String,
    kind: String,
    action: &'static str,
    rule: &'static str,
    reason: String,
    bytes: u64,
    newest: u64,
    /// The project a reports item belongs to (REQ-8): its first path segment under the
    /// reports folder; `None` for every other kind and for a file directly in the folder.
    project: Option<String>,
}

impl Planned {
    fn json(&self) -> Value {
        let mut v = json!({
            "path": self.path,
            "kind": self.kind,
            "action": self.action,
            "rule": self.rule,
            "reason": self.reason,
            "bytes": self.bytes,
            "newest": self.newest,
        });
        if let Some(project) = &self.project {
            v["project"] = json!(project);
        }
        v
    }
}

fn keep(
    path: &str,
    kind: &str,
    rule: &'static str,
    reason: String,
    bytes: u64,
    newest: u64,
) -> Planned {
    Planned {
        path: path.to_string(),
        kind: kind.to_string(),
        action: "keep",
        rule,
        reason,
        bytes,
        newest,
        project: None,
    }
}

/// The plan over a scan. `thresholds` are the ones the scan's kind rows were computed with.
pub fn build(scan: &Scan, thresholds: &Thresholds) -> (Vec<Value>, String) {
    let mut top: Vec<Planned> = Vec::new();
    let mut by_kind: Vec<Planned> = Vec::new();
    for e in &scan.entries {
        match e.kind {
            Some(kind) if e.file_type == "dir" && !e.unreadable && kind != "logs" => {
                let row = scan.kinds.iter().find(|r| r.kind == kind);
                kind_items(e, kind, row, thresholds, scan.now, &mut by_kind);
            }
            _ => top.push(entry_item(e)),
        }
    }
    // Oldest first inside each kind; the kinds keep the table order.
    by_kind.sort_by(|a, b| {
        (kind_order(&a.kind), a.newest, &a.path).cmp(&(kind_order(&b.kind), b.newest, &b.path))
    });
    let mut all = top;
    all.extend(by_kind);
    let mut text = String::new();
    for p in all.iter().filter(|p| p.action != "keep") {
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            p.path, p.action, p.rule, p.bytes, p.newest
        ));
    }
    let digest = crate::digest(text.as_bytes());
    (all.iter().map(Planned::json).collect(), digest)
}

fn kind_order(kind: &str) -> usize {
    super::rules::KINDS
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(usize::MAX)
}

/// A top-level entry that is not a kind folder with items of its own.
fn entry_item(e: &Entry) -> Planned {
    let (bytes, newest) = (e.stats.bytes, e.stats.newest);
    let name = e.name.to_ascii_lowercase();
    if e.class != "protected" && super::rules::KEPT_GO_DATA.contains(&name.as_str()) {
        return keep(
            &e.name,
            &e.class,
            "keep_go_run_data",
            "go_run_data_kept: the update cleanup never archives this Go-era data either".into(),
            bytes,
            newest,
        );
    }
    match e.class.as_str() {
        "retired_tool" if e.empty_dir => Planned {
            path: e.name.clone(),
            kind: "retired_tool".into(),
            action: "delete",
            rule: "retired_tool_empty",
            reason: "an empty folder of a retired tool; nothing in it is lost".into(),
            bytes,
            newest,
            project: None,
        },
        "retired_tool" if !e.unreadable && !e.over_limit => Planned {
            path: e.name.clone(),
            kind: "retired_tool".into(),
            action: "archive",
            rule: "retired_tool_archive",
            reason: format!(
                "left by a retired tool ({}); archived before any delete",
                e.reason
            ),
            bytes,
            newest,
            project: None,
        },
        "retired_tool" => keep(
            &e.name,
            "retired_tool",
            "keep_unknown",
            format!(
                "unknown: the entry could not be read in full ({})",
                e.reason
            ),
            bytes,
            newest,
        ),
        "other_product" => keep(
            &e.name,
            "other_product",
            "keep_other_product",
            "other_product: listed, never changed".into(),
            bytes,
            newest,
        ),
        "protected" => keep(
            &e.name,
            "protected",
            "keep_protected",
            format!("protected: never opened, followed or hashed ({})", e.reason),
            bytes,
            newest,
        ),
        "unknown" => keep(
            &e.name,
            "unknown",
            "keep_unknown",
            format!("unknown: {}", e.reason),
            bytes,
            newest,
        ),
        _ => keep(
            &e.name,
            "owned",
            "keep_no_rule",
            "no tidy rule for this folder in this slice".into(),
            bytes,
            newest,
        ),
    }
}

/// The project of a reports item (D-1): its first path segment under the reports folder
/// (`reports/<project>/<file>`); `None` for a file directly in the folder.
fn project_of(path: &str) -> Option<&str> {
    project_split(path, std::path::is_separator)
}

/// [`project_of`] with the separator test given: a plan names its paths with the platform's own
/// separator, so on Windows `reports\<project>\<file>` splits like the `/` spelling does.
fn project_split(path: &str, separator: fn(char) -> bool) -> Option<&str> {
    let (kind, rest) = path.split_once(separator)?;
    if kind != "reports" {
        return None;
    }
    let (project, rest) = rest.split_once(separator)?;
    if project.is_empty() || rest.is_empty() {
        None
    } else {
        Some(project)
    }
}

/// Whether each project's own measure is over a reports threshold (D-1): the items grouped by
/// `project_of`, keyed `""` for the files directly in the folder. A reports folder of an older
/// shape, with no project folders, has every item in the one `""` group and so measures the
/// whole folder, as before.
fn reports_over<'a>(e: &'a Entry, thresholds: &Thresholds) -> BTreeMap<&'a str, bool> {
    let mut groups: BTreeMap<&str, Measure> = BTreeMap::new();
    for it in &e.items {
        let project = project_of(&it.path).unwrap_or("");
        let m = groups.entry(project).or_default();
        m.count += 1;
        m.bytes += it.bytes;
        m.largest_item = m.largest_item.max(it.bytes);
    }
    groups
        .into_iter()
        .map(|(project, m)| (project, !thresholds.passed("reports", &m).is_empty()))
        .collect()
}

/// The items of one folder kind: only `reports` has an age rule here; the rest wait for proof.
fn kind_items(
    e: &Entry,
    kind: &str,
    row: Option<&KindRow>,
    thresholds: &Thresholds,
    now: u64,
    out: &mut Vec<Planned>,
) {
    let over = row.is_some_and(|r| !r.passed.is_empty());
    // D-1: each project's own measure decides its candidacy, never another project's size.
    let groups = if kind == "reports" {
        Some(reports_over(e, thresholds))
    } else {
        None
    };
    for it in &e.items {
        out.push(match kind {
            "reports" => {
                let project = project_of(&it.path).unwrap_or("");
                let project_over = groups
                    .as_ref()
                    .and_then(|g| g.get(project).copied())
                    .unwrap_or(false);
                report_item(it, project_over, thresholds, now)
            }
            _ => keep(
                &it.path,
                kind,
                if over { "keep_proof_pending" } else { "keep_under_threshold" },
                if over {
                    "proof_pending: the proof that this is safe to remove comes with the worktree and landing rules".into()
                } else {
                    "under_threshold: the kind is under every threshold".into()
                },
                it.bytes,
                it.newest,
            ),
        });
    }
}

fn report_item(it: &Item, over: bool, thresholds: &Thresholds, now: u64) -> Planned {
    let limit = thresholds.get("reports", "archive_after_days");
    let age_days = now.saturating_sub(it.newest) / 86_400;
    let project = project_of(&it.path).map(str::to_string);
    if !over {
        return keep(
            &it.path,
            "reports",
            "keep_under_threshold",
            "under_threshold: reports are under every threshold".into(),
            it.bytes,
            it.newest,
        );
    }
    if age_days as f64 > limit {
        Planned {
            path: it.path.clone(),
            kind: "reports".into(),
            action: "archive",
            rule: "reports_age",
            reason: format!(
                "{age_days} days old, past {limit} days, while reports are over a threshold"
            ),
            bytes: it.bytes,
            newest: it.newest,
            project,
        }
    } else {
        keep(
            &it.path,
            "reports",
            "keep_not_old_enough",
            format!("not_old_enough: {age_days} days old, the rule needs more than {limit}"),
            it.bytes,
            it.newest,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{project_of, project_split};
    use crate::tidy::{run_plan, Options, DEFAULT_ENTRY_LIMIT, DEFAULT_TIME_LIMIT_SECS};
    use std::fs;
    use std::time::{Duration, SystemTime};

    /// The project of a report path reads the platform's own separator, so a plan spelled
    /// `reports\<project>\<file>` on Windows groups by project like the `/` spelling does.
    #[test]
    fn the_project_of_a_report_reads_the_separator_of_the_platform() {
        let windows = |c: char| c == '/' || c == '\\';
        let unix = |c: char| c == '/';
        assert_eq!(project_split(r"reports\big\a.md", windows), Some("big"));
        assert_eq!(project_split("reports/big/a.md", windows), Some("big"));
        assert_eq!(project_split(r"reports\a.md", windows), None);
        assert_eq!(project_split(r"other\big\a.md", windows), None);
        // A backslash is an ordinary name character where it is no separator.
        assert_eq!(project_split("reports/big/a.md", unix), Some("big"));
        assert_eq!(project_split(r"reports\big\a.md", unix), None);
        assert_eq!(project_of("reports/small/n.md"), Some("small"));
    }

    /// SPEC-20261203-update-screen-cleanup AC-1 (REQ-1, D-1): the reports thresholds measure
    /// each project (the first path segment under the folder) apart, so one project over a
    /// threshold puts only its own files among the archive candidates and a smaller project's
    /// files, under every threshold of their own group, are never candidates.
    ///
    /// @cc:later: EXPECTED_RED on the unmodified base, where the measure sums every project's
    /// items into one and the selection reaches across projects; the green step makes it pass.
    #[test]
    fn the_reports_threshold_measures_each_project_apart() {
        let home = tempfile::tempdir().unwrap();
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        let old = SystemTime::now() - Duration::from_secs(100 * 24 * 60 * 60);
        let put = |dir: &std::path::Path, name: &str| {
            fs::create_dir_all(dir).unwrap();
            let file = dir.join(name);
            fs::write(&file, b"report").unwrap();
            fs::File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(old)
                .unwrap();
        };
        // `big` holds one file more than the reports `max_files` threshold; `small` holds a few
        // files of the same past-archive age under its own limit. The count comes from the
        // threshold table, so a threshold change keeps the fixture at N and N+1.
        let limit = crate::tidy::rules::Thresholds::defaults().get("reports", "max_files") as usize;
        let big = moai.join("reports").join("big");
        for i in 0..=limit {
            put(&big, &format!("day-{i:04}.md"));
        }
        let small = moai.join("reports").join("small");
        for i in 0..3 {
            put(&small, &format!("note-{i}.md"));
        }

        let opts = Options::new(
            &[],
            Vec::new(),
            DEFAULT_ENTRY_LIMIT,
            DEFAULT_TIME_LIMIT_SECS,
        )
        .unwrap();
        let plan = run_plan(home.path(), &opts).unwrap();
        let archive: Vec<String> = plan["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["action"].as_str() == Some("archive"))
            .filter_map(|i| i["path"].as_str().map(str::to_string))
            .collect();
        // The plan names paths with the platform's own separator; the prefixes are built the
        // same way, so the judgment reads the same spelling it is matched against.
        let big_prefix = format!(
            "{}{}",
            std::path::Path::new("reports").join("big").display(),
            std::path::MAIN_SEPARATOR
        );
        let small_prefix = format!(
            "{}{}",
            std::path::Path::new("reports").join("small").display(),
            std::path::MAIN_SEPARATOR
        );
        // The premise: `big` is over the threshold and its old files are candidates.
        assert!(
            archive.iter().any(|p| p.starts_with(&big_prefix)),
            "big's old files should be archive candidates, got {} of them",
            archive.len()
        );
        // The criterion: only `big`'s files may be candidates; `small`'s files, measured in
        // their own project, stay under every threshold.
        assert!(
            archive.iter().all(|p| p.starts_with(&big_prefix)),
            "only big's files may be candidates; another project's leaked in: {archive:?}"
        );
        // And `small`'s files are still in the plan, listed as kept.
        let kept_small = plan["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["path"].as_str().unwrap_or("").starts_with(&small_prefix))
            .count();
        assert_eq!(kept_small, 3, "small's files stay in the plan");
    }

    /// SPEC-20261203-update-screen-cleanup Risks: an older reports shape with no project
    /// folders — every file directly in the folder — measures the whole folder as one group, so
    /// a folder over a threshold offers its old files exactly as the whole-folder measure did,
    /// and the plan names no project on them.
    #[test]
    fn the_reports_folder_without_projects_measures_the_whole_folder() {
        let home = tempfile::tempdir().unwrap();
        let moai = home.path().join(crate::home_root::MOAI_DIR);
        let old = SystemTime::now() - Duration::from_secs(100 * 24 * 60 * 60);
        let reports = moai.join("reports");
        fs::create_dir_all(&reports).unwrap();
        // One file more than the reports `max_files` threshold, straight in the folder.
        let limit = crate::tidy::rules::Thresholds::defaults().get("reports", "max_files") as usize;
        for i in 0..=limit {
            let file = reports.join(format!("day-{i:04}.md"));
            fs::write(&file, b"report").unwrap();
            fs::File::options()
                .write(true)
                .open(&file)
                .unwrap()
                .set_modified(old)
                .unwrap();
        }

        let opts = Options::new(
            &[],
            Vec::new(),
            DEFAULT_ENTRY_LIMIT,
            DEFAULT_TIME_LIMIT_SECS,
        )
        .unwrap();
        let plan = run_plan(home.path(), &opts).unwrap();
        let items = plan["items"].as_array().unwrap();
        let archive: Vec<&str> = items
            .iter()
            .filter(|i| i["action"].as_str() == Some("archive"))
            .filter_map(|i| i["path"].as_str())
            .collect();
        assert_eq!(
            archive.len(),
            limit + 1,
            "every old file of the folder is a candidate: {archive:?}"
        );
        // The plan names paths with the platform's own separator; one separator is one level.
        assert!(
            archive
                .iter()
                .all(|p| p.matches(std::path::MAIN_SEPARATOR).count() == 1),
            "the candidates sit directly in the reports folder: {archive:?}"
        );
        let named = items.iter().filter(|i| i["project"].is_string()).count();
        assert_eq!(named, 0, "the fallback shape names no project");
    }
}
