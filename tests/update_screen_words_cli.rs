//! SPEC-20261202-update-install-inspect-output: the approved `moai update` screen wording,
//! pinned in English and Korean before the screen layer changes. Every test draws the screen
//! from a saved preview fixture (`tests/fixtures/update_tux/*.json`) edited in memory — the
//! saved files are never rewritten — and asserts the wording listed in the SPEC's Plan (step 3).

use moai_cli::ui::Painter;
use moai_cli::ui_text::Lang;
use moai_cli::update_tux::{question, screen, Asked, View};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The saved preview fixture `name` with `edit` applied to it, in memory only.
fn preview(name: &str, edit: impl FnOnce(&mut Value)) -> Value {
    let p = root().join(format!("tests/fixtures/update_tux/{name}.json"));
    let mut v: Value = serde_json::from_str(&fs::read_to_string(p).unwrap()).unwrap();
    edit(&mut v);
    v
}

/// The no-color UTF-8 view of the golden screens, `width` cells wide.
fn view(lang: Lang, width: usize) -> View {
    View {
        painter: Painter {
            color: false,
            unicode: true,
            lang,
        },
        width,
        home: "/home/u".into(),
        project: None,
    }
}

/// SPEC-20261202-update-install-inspect-output AC-1 (REQ-1, REQ-2, REQ-10): when the state
/// folder's execution link names a version different from the running build, the preview header
/// names that side with the link word, never with the installed word, in both languages; the
/// equal case (no `installed_version` key, the link absent) keeps today's wording. The JSON
/// value itself stays as it is.
#[test]
fn a_stale_link_version_is_named_as_the_link_not_installed() {
    let target = "2026.11.0-rc.1";
    let stale = "4.2649.68";
    for lang in [Lang::En, Lang::Ko] {
        let (link, installed) = match lang {
            Lang::En => ("link", "installed"),
            Lang::Ko => ("링크", "설치본"),
        };
        let r = preview("preview-latest", |v| v["installed_version"] = json!(stale));
        let text = screen(&r, Asked::NotAsked, &view(lang, 100));
        // The header is the only line that carries both versions.
        let line = text
            .lines()
            .find(|l| l.contains(stale) && l.contains(target))
            .unwrap_or_else(|| panic!("{lang:?}: no header line: {text}"));
        assert!(line.contains(link), "{lang:?}: {line}");
        assert!(!line.contains(installed), "{lang:?}: {line}");

        // The equal case — the key absent, the link's version missing — keeps today's wording.
        let r = preview("preview-latest", |_| {});
        let text = screen(&r, Asked::NotAsked, &view(lang, 100));
        let line = text
            .lines()
            .find(|l| l.contains(installed))
            .unwrap_or_else(|| panic!("{lang:?}: no header line: {text}"));
        assert!(
            line.contains(&format!("{installed} {target} = ")),
            "{lang:?}: {line}"
        );
    }
    // The envelope keeps the value the drawing read (AC-7).
    let r = preview("preview-latest", |v| v["installed_version"] = json!(stale));
    assert_eq!(r["installed_version"], json!(stale));
}

/// SPEC-20261202-update-install-inspect-output AC-2 (REQ-3, REQ-10): when a linked profile pick
/// clones the default row's file plan and that plan is a conflict, the routing row shows one
/// conflict part per real file — the file appears once — with the file's home-folded path and
/// the way to resolve it, and no raw HOME path. The routing host carries no conflict-replace
/// flag today, so the row names the manual guidance (SPEC-20261203-update-screen-cleanup D-5).
#[test]
fn one_conflict_part_per_real_file_with_a_home_path_and_a_hint() {
    let file = "/home/u/.claude/rules/moai.md";
    for lang in [Lang::En, Lang::Ko] {
        let conflict = if lang == Lang::Ko {
            "충돌"
        } else {
            "conflict"
        };
        let mut v = preview("preview-changes", |_| {});
        v["routing"]["hosts"] = json!([
            {
                "host": "claude", "config_dir": "/home/u/.claude",
                "file": file, "preflight": "ok", "blocked_reason": null,
                "section": {"path": file, "action": "conflict", "detail": null},
                "flow": null
            },
            {
                "host": "claude", "config_dir": "/home/u/.orca",
                "file": "/home/u/.orca/rules/moai.md", "preflight": "ok", "blocked_reason": null,
                "section": {"path": file, "action": "linked", "detail": "reached through a link"},
                "flow": null
            }
        ]);
        // REQ-4 covers the agents rows too: one file of the host is in conflict.
        v["agents"]["hosts"][0]["files"][0]["action"] = json!("conflict");
        // Wide enough not to wrap the row; the no-color view the golden routing tests read.
        let wide = View {
            painter: Painter {
                color: false,
                unicode: false,
                lang,
            },
            width: 400,
            home: "/home/u".into(),
            project: None,
        };
        let q = question(&v, &wide).replace('\u{a0}', " ");
        let line = q
            .lines()
            .find(|l| l.contains("moai.md"))
            .unwrap_or_else(|| panic!("{lang:?}: no routing line: {q}"));
        assert_eq!(line.matches("moai.md").count(), 1, "{lang:?}: {line}");
        assert!(line.contains("~/.claude/rules/moai.md"), "{lang:?}: {line}");
        let guidance = match lang {
            Lang::En => "to resolve, compare yours with the new file and keep one",
            Lang::Ko => "해결하려면 내 파일과 새 파일을 비교해 하나를 고르세요",
        };
        assert!(line.contains(guidance), "{lang:?}: {line}");
        assert!(!line.contains("/home/u/"), "{lang:?}: {line}");
        // SPEC-20261205-update-conflict-visibility AC-4 (REQ-4): the guidance names the new
        // file's folded path — the installed package's routing source (the envelope's
        // `package`, folded, plus the routing source's path inside it) — and a runnable compare
        // command, with no em dash. Today the row names neither.
        assert!(
            line.contains("/versions/2026.11.0-rc.1/skills/moai/references/home/routing.md")
                && line.contains(" diff ~/."),
            "{lang:?}: the guidance names the new file: {line}"
        );
        assert!(
            line.contains("diff "),
            "{lang:?}: the guidance names the compare command: {line}"
        );
        assert!(!line.contains('—'), "{lang:?}: {line}");
        // The agents row: the conflicting file's folded path in the host's agents dir and the
        // compare command. Today the row names the bare file name only.
        let agents_line = q
            .lines()
            .find(|l| l.contains("moai-audit.md") && l.contains(conflict))
            .unwrap_or_else(|| panic!("{lang:?}: no agents conflict row: {q}"));
        assert!(
            agents_line.contains("~/.claude/agents/moai-audit.md"),
            "{lang:?}: the agents row names the file's folded path: {agents_line}"
        );
        assert!(
            agents_line.contains("diff "),
            "{lang:?}: the agents row names the compare command: {agents_line}"
        );
    }
}

/// SPEC-20261202-update-install-inspect-output AC-3 (REQ-4, REQ-10): a skipped reason that
/// carries a HOME path prints that path folded to `~` on the screen, in both languages; the raw
/// `/home/u` prefix never reaches the screen. The JSON value stays as it is.
#[test]
fn reason_and_detail_paths_are_folded_to_the_home() {
    let reason = "kept your file /home/u/.claude/output-styles/MoAI-Style.md; merge it by hand";
    for lang in [Lang::En, Lang::Ko] {
        let r = preview("preview-latest", |v| {
            v["skipped"] = json!([{"part": "style", "host": "claude", "reason": reason}]);
        });
        let text = screen(&r, Asked::NotAsked, &view(lang, 100));
        assert!(text.contains("~/.claude/"), "{lang:?}: {text}");
        assert!(!text.contains("/home/u/.claude"), "{lang:?}: {text}");
        // The envelope keeps the reason as the command gave it (AC-7).
        assert_eq!(r["skipped"][0]["reason"], json!(reason));
    }
}

/// SPEC-20261202-update-install-inspect-output AC-4 (REQ-5, REQ-10): a held switch row states
/// the real reason — the running build is not inside the state folder's `versions/<v>/bin/` —
/// with the next step, in both languages, and no retired launcher name reaches the screen.
#[test]
fn the_switch_held_line_names_the_real_reason() {
    for lang in [Lang::En, Lang::Ko] {
        let (label, next) = match lang {
            Lang::En => ("moai switch script", "install"),
            Lang::Ko => ("moai 전환 스크립트", "설치"),
        };
        let r = preview("preview-latest", |v| {
            v["switch"] = json!({"action": "held"})
        });
        // Wide enough that the row stays one line.
        let text = screen(&r, Asked::NotAsked, &view(lang, 400));
        assert!(!text.contains("moai-cli"), "{lang:?}: {text}");
        let line = text
            .lines()
            .find(|l| l.contains(label))
            .unwrap_or_else(|| panic!("{lang:?}: no switch row: {text}"));
        assert!(
            line.contains("versions/") && line.contains("bin/"),
            "{lang:?}: {line}"
        );
        assert!(line.contains(next), "{lang:?}: {line}");
    }
}

/// SPEC-20261202-update-install-inspect-output AC-5 (REQ-6, REQ-10): the preview counts line
/// labels each number — the files checked and the folders — in both languages.
#[test]
fn the_counts_line_labels_what_each_number_is() {
    for lang in [Lang::En, Lang::Ko] {
        let (skill, checked, folders) = match lang {
            Lang::En => ("skills", "checked", "folders"),
            Lang::Ko => ("스킬", "검사", "폴더"),
        };
        let r = preview("preview-latest", |_| {});
        let text = screen(&r, Asked::NotAsked, &view(lang, 100));
        let line = text
            .lines()
            .find(|l| l.contains(" · ") && l.contains(skill))
            .unwrap_or_else(|| panic!("{lang:?}: no counts line: {text}"));
        assert!(line.contains(checked), "{lang:?}: {line}");
        assert!(line.contains(folders), "{lang:?}: {line}");
    }
}

/// SPEC-20261207-update-conflict-replace AC-5 (REQ-7): a conflict row of the agents or rules
/// layer whose host offers the replacement for that file shows the command with its token; a
/// conflict the offer leaves out keeps the `diff` guidance. Both languages.
#[test]
fn a_conflict_row_with_an_offer_shows_the_replace_command() {
    let offer = |token: &str, path: &str| {
        json!({
            "files": [{"path": path, "current_sha256": "sha256:aa", "new_sha256": "sha256:bb"}],
            "backup_root": format!("/home/u/{}/backups", moai_cli::home_root::MOAI_DIR),
            "backup_layout": "x",
            "confirm_token": token,
            "apply_flag": format!("--confirm-conflict-replace {token}"),
        })
    };
    let agents_token = "conflict-replace:agents:claude:0123456789abcdef";
    let routing_token = "conflict-replace:routing:claude:fedcba9876543210";
    let file = "/home/u/.claude/rules/moai.md";
    for lang in [Lang::En, Lang::Ko] {
        let mut v = preview("preview-changes", |_| {});
        v["agents"]["hosts"][0]["dir"] = json!("/home/u/.claude/agents/moai");
        // moai-impl.md is offered; moai-audit.md is a conflict the offer leaves out.
        v["agents"]["hosts"][0]["files"][0]["action"] = json!("conflict");
        v["agents"]["hosts"][0]["files"][2]["action"] = json!("conflict");
        v["agents"]["hosts"][0]["conflict_replace"] = offer(agents_token, "moai-impl.md");
        v["routing"]["hosts"] = json!([{
            "host": "claude", "config_dir": "/home/u/.claude",
            "file": file, "preflight": "ok", "blocked_reason": null,
            "section": {"path": file, "action": "conflict", "detail": null},
            "flow": null,
            "conflict_replace": offer(routing_token, "rules/moai.md")
        }]);
        let wide = View {
            painter: Painter {
                color: false,
                unicode: false,
                lang,
            },
            width: 400,
            home: "/home/u".into(),
            project: None,
        };
        let q = question(&v, &wide).replace('\u{a0}', " ");
        // A row names its conflicts as parts joined by ` · `: one part per file.
        let line_of = |name: &str| {
            q.lines()
                .flat_map(|l| l.split(" · "))
                .find(|p| p.contains(name))
                .unwrap_or_else(|| panic!("{lang:?}: no part for {name}: {q}"))
                .to_string()
        };
        let plan_id = v["plan_digest"].as_str().unwrap();
        let impl_line = line_of("moai-impl.md");
        assert!(
            impl_line.contains(&format!(
                "moai update --confirm {plan_id} --confirm-conflict-replace {agents_token}"
            )),
            "{lang:?}: {impl_line}"
        );
        let audit_line = line_of("moai-audit.md");
        assert!(audit_line.contains("diff "), "{lang:?}: {audit_line}");
        assert!(
            !audit_line.contains("--confirm-conflict-replace"),
            "{lang:?}: {audit_line}"
        );
        let rules_line = line_of("moai.md");
        assert!(
            rules_line.contains(&format!("--confirm-conflict-replace {routing_token}")),
            "{lang:?}: {rules_line}"
        );
    }
}
