//! The tidy lines of the `moai update` screens (SPEC-20261128-home-tidy-update-step revision 2):
//! the check row, the candidates with the pick command, and the result of the tidy step. A line
//! with a path or a command is never wrapped or cut, so it can be copied whole.

use super::{count, row, Mark, Out, Row};
use crate::screen_text::{self as tr, ScreenLang};
use crate::ui::{visible, Token};
use serde_json::Value;
use std::collections::BTreeMap;

/// How many candidates are listed before one totals line covers the rest
/// (SPEC-20261204-update-progress-tidy REQ-5).
const SHOWN_CANDIDATES: usize = 8;

/// The items of the preview's `tidy` key or of `tidy_result`.
fn items(v: &Value) -> &[Value] {
    v["items"].as_array().map_or(&[], |a| a)
}

/// The preview's `tidy` key while the run has no tidy result.
fn pending(v: &Value) -> Option<&Value> {
    Some(&v["tidy"]).filter(|t| t.is_object() && v["tidy_result"].is_null())
}

/// Whether the screen still names the pick command: the plan has a candidate to archive or
/// delete and no tidy result yet (what `tidy_next` shows).
pub(super) fn waiting(v: &Value) -> bool {
    pending(v).is_some_and(|t| {
        items(t)
            .iter()
            .any(|i| matches!(i["action"].as_str(), Some("archive" | "delete")))
    })
}

/// Whether a tidy step, when there is one, ended committed.
pub(super) fn ok(v: &Value) -> bool {
    let r = &v["tidy_result"];
    r.is_null() || r["state"].as_str() == Some("committed")
}

/// The project a report candidate belongs to (REQ-8): the item's `project` when the plan
/// names one, else the first path segment under the reports folder. `None` for a file
/// directly in the folder and for every other kind.
fn item_project(i: &Value) -> Option<String> {
    if let Some(p) = i["project"].as_str().filter(|p| !p.is_empty()) {
        return Some(p.to_string());
    }
    let path = i["path"].as_str()?;
    let mut parts = path.split('/');
    if parts.next() != Some("reports") {
        return None;
    }
    let project = parts.next().filter(|p| !p.is_empty())?;
    parts.next()?;
    Some(project.to_string())
}

/// The check row (REQ-12): what can be picked to archive and to delete, what is held and what is
/// kept, each item counted once. The row names the scope the plan measures (REQ-7, D-6).
/// Information only: its mark never counts as an open row, and the all-up-to-date screen shows
/// it too.
pub(super) fn check_row(v: &Value, lang: ScreenLang) -> Option<Row> {
    let t = pending(v)?;
    let (mut archive, mut delete, mut held, mut kept) = (0, 0, 0, 0);
    for i in items(t) {
        match i["action"].as_str() {
            // A kept item the preview summarized per folder carries its count
            // (SPEC-20261204-update-progress-tidy REQ-5); a plain one counts one.
            Some("keep") => kept += i["count"].as_u64().unwrap_or(1) as usize,
            _ if i["held"].is_string() => held += 1,
            Some("archive") => archive += 1,
            _ => delete += 1,
        }
    }
    let mut text = tr::TIDY_COUNTS.fill(
        lang,
        &[
            ("scope", tr::TIDY_SCOPE_ALL.in_lang(lang)),
            ("archive", &archive.to_string()),
            ("delete", &delete.to_string()),
            ("held", &held.to_string()),
            ("kept", &kept.to_string()),
        ],
    );
    // REQ-4 (SPEC-20261204-update-progress-tidy): the scan stopped at its limit, so the
    // counts are what the walk reached; the row says so instead of passing them off as the
    // whole state folder.
    if t["partial"].as_bool() == Some(true) {
        text.push_str(tr::TIDY_PARTLY_SCANNED.in_lang(lang));
    }
    Some(row(Mark::Skip, "tidy".into(), text))
}

impl Out<'_> {
    /// The candidates of a run that applied no tidy item (REQ-13), then the command that picks
    /// among them, unless every one is held.
    pub(super) fn tidy_next(&mut self, v: &Value) {
        let Some(t) = pending(v) else {
            return;
        };
        let candidates: Vec<&Value> = items(t)
            .iter()
            .filter(|i| matches!(i["action"].as_str(), Some("archive" | "delete")))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let lang = self.lang();
        self.blank();
        self.said(Token::Info, tr::TIDY_CANDIDATES.in_lang(lang));
        // REQ-5 (SPEC-20261204-update-progress-tidy): the first few candidates as rows, then
        // one per-project totals line for the rest, never every candidate.
        let rest = candidates.len().saturating_sub(SHOWN_CANDIDATES);
        for i in &candidates[..candidates.len() - rest] {
            let mut line = format!(
                "  {} · {} · {} B",
                visible(i["path"].as_str().unwrap_or("")),
                visible(&action_word(i["action"].as_str().unwrap_or(""), lang)),
                i["bytes"].as_u64().unwrap_or(0)
            );
            // REQ-8: the candidate's row names the project its file belongs to.
            if let Some(project) = item_project(i) {
                line.push_str(&tr::TIDY_PROJECT_TAG.fill(lang, &[("project", &project)]));
            }
            if i["held"].is_string() {
                line.push_str(tr::TIDY_RECENT.in_lang(lang));
            }
            self.buf.push_str(&line);
            self.buf.push('\n');
        }
        if rest > 0 {
            let mut groups: BTreeMap<String, (bool, usize, u64)> = BTreeMap::new();
            for i in &candidates[candidates.len() - rest..] {
                // A report candidate totals under its project (REQ-8); one without a project
                // (a retired tool's folder) totals under its kind.
                let (label, is_project) = match item_project(i) {
                    Some(project) => (project, true),
                    None => (i["kind"].as_str().unwrap_or("").to_string(), false),
                };
                let g = groups.entry(label).or_insert((is_project, 0, 0));
                g.1 += 1;
                g.2 += i["bytes"].as_u64().unwrap_or(0);
            }
            let ellipsis = if self.p().unicode { "…" } else { "..." };
            let head = tr::MORE_ROWS.fill(
                lang,
                &[("ellipsis", ellipsis), ("count", &rest.to_string())],
            );
            let parts: Vec<String> = groups
                .into_iter()
                .map(|(label, (is_project, n, bytes))| {
                    let name = if is_project {
                        tr::TIDY_PROJECT_GROUP.fill(lang, &[("label", &label)])
                    } else {
                        label
                    };
                    format!("{} {} · {} B", name, count(lang, n), bytes)
                })
                .collect();
            self.indented(&format!("{head}: {}", parts.join(", ")));
        }
        let Some(command) = t["confirm_with"]
            .as_str()
            .filter(|_| candidates.iter().any(|i| !i["held"].is_string()))
        else {
            // REQ-5 (SPEC-20261207-update-tidy-stable): a partial walk has no digest to
            // confirm, so the reason stands where the command would be.
            if t["partial"].as_bool() == Some(true) {
                self.said(Token::Info, tr::TIDY_UNCONFIRMABLE.in_lang(lang));
            }
            return;
        };
        self.said(Token::Info, tr::TIDY_PICK.in_lang(lang));
        let line = format!("  {}\n", self.p().paint(Token::Code, &visible(command)));
        self.buf.push_str(&line);
    }

    /// The result of a tidy step (REQ-14): its end state, the failure message, each picked item
    /// and a receipt that was not written. `with_revert` adds the restore command (REQ-15); the
    /// applied screen prints it with the other revert commands instead.
    pub(super) fn tidy_done(&mut self, v: &Value, with_revert: bool) {
        let r = &v["tidy_result"];
        if r.is_null() {
            return;
        }
        let lang = self.lang();
        let (mark, head) = match r["state"].as_str() {
            Some("committed") => (Mark::Ok, tr::TIDY_DONE),
            Some("partial") => (Mark::Warn, tr::TIDY_PARTLY_DONE),
            _ => (Mark::Error, tr::TIDY_NOT_FINISHED),
        };
        self.blank();
        self.status(mark, head.in_lang(lang));
        // A message can name a path: its own line, never wrapped.
        if let Some(message) = r["message"].as_str() {
            self.buf.push_str(&format!("  {}\n", visible(message)));
        }
        for i in items(r) {
            let mut line = format!(
                "  {} · {}",
                visible(i["path"].as_str().unwrap_or("")),
                visible(&state_word(i["state"].as_str().unwrap_or(""), lang))
            );
            if let Some(reason) = i["reason"].as_str() {
                // A failed or partly removed item names an error, which stays as written (D-2).
                let reason = match i["state"].as_str() {
                    Some("skipped" | "kept") => tr::tidy_reason(reason, lang),
                    _ => reason.to_string(),
                };
                line.push_str(&format!(" · {}", visible(&reason)));
            }
            self.buf.push_str(&line);
            self.buf.push('\n');
        }
        if r["receipt"].as_str() == Some("not_written") {
            self.status(Mark::Warn, tr::TIDY_NO_RECEIPT.in_lang(lang));
        }
        let Some(command) = v["revert"]["tidy"].as_str().filter(|_| with_revert) else {
            return;
        };
        let command = command.replace("<HOME>", &self.v.home);
        let line = format!(
            "  {} {}\n",
            self.p()
                .paint(Token::Muted, &format!("{}:", tr::REVERT.in_lang(lang))),
            self.p().paint(Token::Code, &visible(&command))
        );
        self.buf.push_str(&line);
        if command.contains("<reference>") {
            self.muted(tr::REFERENCE_NOTE.in_lang(lang));
        }
    }
}

/// The word of a candidate's action; an unrecognised one stays as it is.
fn action_word(action: &str, lang: ScreenLang) -> String {
    let word = match action {
        "archive" => tr::TIDY_ARCHIVE,
        "delete" => tr::TIDY_DELETE,
        other => return other.to_string(),
    };
    word.in_lang(lang).to_string()
}

/// The word of a result item's state; an unrecognised one stays as it is.
fn state_word(state: &str, lang: ScreenLang) -> String {
    let word = match state {
        "archived" => tr::TIDY_ARCHIVED,
        "deleted" => tr::TIDY_DELETED,
        "skipped" => tr::SKIPPED,
        "kept" => tr::KEEP,
        "failed" => tr::TIDY_ITEM_FAILED,
        "partly_removed" => tr::TIDY_PARTLY_REMOVED,
        other => return other.to_string(),
    };
    word.in_lang(lang).to_string()
}
