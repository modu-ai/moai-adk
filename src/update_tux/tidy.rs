//! The tidy lines of the `moai update` screens (SPEC-20261128-home-tidy-update-step revision 2):
//! the check row, the candidates with the pick command, and the result of the tidy step. A line
//! with a path or a command is never wrapped or cut, so it can be copied whole.

use super::{count, row, w, Mark, Out, Row, W};
use crate::ui::{visible, Token};
use crate::ui_text::Lang;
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
pub(super) fn check_row(v: &Value, lang: Lang) -> Option<Row> {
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
    let scope = if lang == Lang::Ko {
        "~/.moai (모든 프로젝트)"
    } else {
        "~/.moai (all projects)"
    };
    let mut text = if lang == Lang::Ko {
        format!(
            "{scope}: 보관 {} · 삭제 {} · 보류 {} · 유지 {}",
            count(lang, archive),
            count(lang, delete),
            count(lang, held),
            count(lang, kept)
        )
    } else {
        format!("{scope}: {archive} to archive · {delete} to delete · {held} held · {kept} kept")
    };
    // REQ-4 (SPEC-20261204-update-progress-tidy): the scan stopped at its limit, so the
    // counts are what the walk reached; the row says so instead of passing them off as the
    // whole state folder.
    if t["partial"].as_bool() == Some(true) {
        text.push_str(if lang == Lang::Ko {
            " · 일부만 훑었어요"
        } else {
            " · partly scanned"
        });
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
        let ko = self.lang() == Lang::Ko;
        self.blank();
        self.info(if ko {
            "tidy가 보관하거나 지울 수 있는 항목:"
        } else {
            "what tidy can archive or delete:"
        });
        // REQ-5 (SPEC-20261204-update-progress-tidy): the first few candidates as rows, then
        // one per-project totals line for the rest, never every candidate.
        let rest = candidates.len().saturating_sub(SHOWN_CANDIDATES);
        for i in &candidates[..candidates.len() - rest] {
            let mut line = format!(
                "  {} · {} · {} B",
                visible(i["path"].as_str().unwrap_or("")),
                visible(i["action"].as_str().unwrap_or("")),
                i["bytes"].as_u64().unwrap_or(0)
            );
            // REQ-8: the candidate's row names the project its file belongs to.
            if let Some(project) = item_project(i) {
                let label = if ko {
                    format!(" · 프로젝트 {project}")
                } else {
                    format!(" · project {project}")
                };
                line.push_str(&label);
            }
            if i["held"].is_string() {
                line.push_str(if ko {
                    " · 24시간 안에 바뀜"
                } else {
                    " · changed in the last 24 hours"
                });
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
            let head = crate::ui_text::fill(
                crate::ui_text::Msg::MoreRows,
                self.lang(),
                &[("ellipsis", ellipsis), ("count", &rest.to_string())],
            );
            let parts: Vec<String> = groups
                .into_iter()
                .map(|(label, (is_project, n, bytes))| {
                    let name = if is_project && ko {
                        format!("프로젝트 {label}")
                    } else if is_project {
                        format!("project {label}")
                    } else {
                        label
                    };
                    format!("{} {} · {} B", name, count(self.lang(), n), bytes)
                })
                .collect();
            let line = format!("  {head}: {}\n", parts.join(", "));
            self.buf.push_str(&line);
        }
        let Some(command) = t["confirm_with"]
            .as_str()
            .filter(|_| candidates.iter().any(|i| !i["held"].is_string()))
        else {
            // REQ-5 (SPEC-20261207-update-tidy-stable): a partial walk has no digest to
            // confirm, so the reason stands where the command would be.
            if t["partial"].as_bool() == Some(true) {
                self.info(if ko {
                    "일부만 훑어서 이 목록은 확인할 수 없어요. 기계가 한가할 때 미리보기를 다시 해 주세요."
                } else {
                    "the walk reached only part of the folder, so this list cannot be confirmed; preview again when the machine is idle."
                });
            }
            return;
        };
        self.info(if ko {
            "고른 항목만 따로 실행해요(항목마다 --tidy-pick 하나씩):"
        } else {
            "the items you pick are run on their own (one --tidy-pick each):"
        });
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
        let ko = lang == Lang::Ko;
        let (mark, head) = match r["state"].as_str() {
            Some("committed") => (Mark::Ok, if ko { "tidy 완료" } else { "Tidy done" }),
            Some("partial") => (
                Mark::Warn,
                if ko {
                    "tidy 일부만 완료"
                } else {
                    "Tidy partly done"
                },
            ),
            _ => (
                Mark::Error,
                if ko {
                    "tidy 실패"
                } else {
                    "Tidy did not finish"
                },
            ),
        };
        self.blank();
        self.status(mark, head);
        // A message can name a path: its own line, never wrapped.
        if let Some(message) = r["message"].as_str() {
            self.buf.push_str(&format!("  {}\n", visible(message)));
        }
        for i in items(r) {
            let mut line = format!(
                "  {} · {}",
                visible(i["path"].as_str().unwrap_or("")),
                visible(i["state"].as_str().unwrap_or(""))
            );
            if let Some(reason) = i["reason"].as_str() {
                line.push_str(&format!(" · {}", visible(reason)));
            }
            self.buf.push_str(&line);
            self.buf.push('\n');
        }
        if r["receipt"].as_str() == Some("not_written") {
            self.status(
                Mark::Warn,
                if ko {
                    "tidy receipt 파일을 쓰지 못했어요"
                } else {
                    "The tidy receipt file was not written"
                },
            );
        }
        let Some(command) = v["revert"]["tidy"].as_str().filter(|_| with_revert) else {
            return;
        };
        let command = command.replace("<HOME>", &self.v.home);
        let line = format!(
            "  {} {}\n",
            self.p()
                .paint(Token::Muted, &format!("{}:", w(lang, W::Revert))),
            self.p().paint(Token::Code, &visible(&command))
        );
        self.buf.push_str(&line);
        if command.contains("<reference>") {
            self.muted(w(lang, W::ReferenceNote));
        }
    }

    /// One line of the information mark and a sentence of ours.
    fn info(&mut self, text: &str) {
        let line = format!("{} {text}\n", self.p().mark(Token::Info));
        self.buf.push_str(&line);
    }
}
