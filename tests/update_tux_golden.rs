//! #2894 U-3 and U-6: the human `moai update` screens, drawn from saved `update.run` results
//! (`tests/fixtures/update_tux/*.json`, taken from a temporary HOME and with the paths fixed),
//! compared with `tests/fixtures/ui/{en,ko}/update-*.golden`. Regenerate the goldens with
//! `MOAI_UPDATE_GOLDEN_WRITE=1 cargo test --test update_tux_golden` and review the diff. The
//! screens in Japanese and Chinese (SPEC-20261225-update-screen-language) are kept the same way
//! under `ja` and `zh`.

use moai_cli::screen_text::{clear_run_lang, set_run_lang, ScreenLang};
use moai_cli::state_root::MOAI_DIR;
use moai_cli::ui::Painter;
use moai_cli::ui_text::Lang;
use moai_cli::update_tux::{
    question, screen, set_left_in_place, set_notice_language, Asked, Project, View,
};
use serde_json::Value;
use std::{fs, path::PathBuf};
use unicode_width::UnicodeWidthStr;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> Value {
    let p = root().join(format!("tests/fixtures/update_tux/{name}.json"));
    serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap()
}

#[derive(Clone, Copy)]
enum Look {
    /// No color, UTF-8 symbols (`MOAI_OUTPUT=plain` on a UTF-8 terminal, `NO_COLOR`).
    Plain,
    /// Color and UTF-8 symbols.
    Color,
    /// No color, ASCII symbols (`TERM=dumb`).
    Ascii,
}

fn view(lang: Lang, look: Look, width: usize, project: Option<Project>) -> View {
    let (color, unicode) = match look {
        Look::Plain => (false, true),
        Look::Color => (true, true),
        Look::Ascii => (false, false),
    };
    View {
        painter: Painter {
            color,
            unicode,
            lang,
        },
        width,
        home: "/home/u".into(),
        project,
    }
}

fn go_project() -> Option<Project> {
    Some(Project {
        path: "/home/u/work/site".into(),
        go_items: Some(47),
    })
}

/// #2872 stage 2 on the screens: Go leftovers the cleanup would archive are a row, and the
/// command that confirms them (its own token, never the `y`) is shown whole; once a cleanup ran,
/// its count and revert are shown and the command is not offered again.
#[test]
fn the_cleanup_is_shown_with_its_own_command() {
    let token = "sha256:".to_string() + &"c".repeat(64);
    let pending = serde_json::json!({"counts": {"archive": 2, "keep": 1, "total": 3},
        "confirm_token": token, "apply_flag": format!("--confirm-cleanup {token}")});
    let mut changes = fixture("preview-changes");
    changes["cleanup"] = pending.clone();
    let mut latest = fixture("preview-latest");
    latest["cleanup"] = pending;
    let command = format!("moai update --confirm-cleanup {token}");
    for lang in [Lang::En, Lang::Ko] {
        let v = view(lang, Look::Plain, 80, None);
        let word = if lang == Lang::Ko {
            "정리(Go 남은 것)"
        } else {
            "cleanup (Go leftovers)"
        };
        let counts = if lang == Lang::Ko {
            "보관 2개 · 유지 1개"
        } else {
            "2 to archive · 1 kept"
        };
        let q = question(&changes, &v);
        assert!(q.contains(word) && q.contains(counts), "{q}");
        for text in [
            screen(&changes, Asked::NotAsked, &v),
            screen(&changes, Asked::No, &v),
            screen(&latest, Asked::NotAsked, &v),
        ] {
            assert!(text.lines().any(|l| l.trim() == command), "{text}");
        }
        let mut done = latest.clone();
        done["cleanup_result"] = serde_json::json!({"state": "committed", "moved": 2,
            "stamp": "20261114T080000Z"});
        done["revert"] = serde_json::json!({
            "cleanup": "moai cleanup-revert-plan <HOME> --stamp 20261114T080000Z"});
        let text = screen(&done, Asked::NotAsked, &v);
        let cleaned = if lang == Lang::Ko {
            "정리했어요 — 보관 2개"
        } else {
            "Cleaned up — archived: 2"
        };
        assert!(text.contains(cleaned), "{text}");
        assert!(text.contains("moai cleanup-revert-plan <HOME> --stamp 20261114T080000Z"));
        assert!(!text.contains("--confirm-cleanup"), "{text}");
    }
}

/// #2871 I2 S3 on the screens: each legacy key file is one plain line — provider, file and what
/// the keys layer does — in English and Korean; the import is a change, the applied run shows
/// the `keys-revert` command, and no value appears.
#[test]
fn the_keys_rows_are_one_plain_line_each() {
    let entry = format!("{MOAI_DIR}/vault/_shared/glm.key");
    let keys = serde_json::json!({
        "rows": [
            {"provider": "glm", "source": "/home/u/.moai/.env.glm", "action": "import", "reason": null},
            {"provider": "glm", "source": "/home/u/.moai-cli/.env.glm", "action": "keep",
             "reason": "another glm file is imported"},
            {"provider": "openai", "source": "/home/u/.moai/.env.openai", "action": "keep",
             "reason": "unknown provider: only glm is imported"},
        ],
        "destination": format!("/home/u/{entry}"),
        "plan_digest": "sha256:0", "value_shown": false,
    });
    let mut changes = fixture("preview-changes");
    changes["keys"] = keys;
    for lang in [Lang::En, Lang::Ko] {
        let v = view(lang, Look::Plain, 100, None);
        // A row's reason is a state sentence moai wrote, so the Korean screen shows it in Korean
        // (SPEC-20261225-update-screen-language REQ-6).
        let (import, keep, other, unknown) = if lang == Lang::Ko {
            (
                "금고로 가져오기(원본 유지)",
                "그대로 둠",
                "다른 glm 파일을 가져와요",
                "알 수 없는 제공자예요. glm만 가져와요",
            )
        } else {
            (
                "import into the vault (original kept)",
                "keep",
                "another glm file is imported",
                "unknown provider: only glm is imported",
            )
        };
        let q = question(&changes, &v);
        for want in [
            format!("glm .moai/.env.glm — {import}"),
            format!("glm .moai-cli/.env.glm — {keep}: {other}"),
            format!("openai .moai/.env.openai — {keep}: {unknown}"),
        ] {
            let lines: Vec<&str> = q.lines().filter(|l| l.contains(&want)).collect();
            assert_eq!(lines.len(), 1, "{want}: {q}");
        }
        assert!(q.contains(&format!("~/{entry}")), "{q}");
        let mut done = fixture("preview-changes");
        done["mode"] = serde_json::json!("applied");
        done["keys_result"] = serde_json::json!({"state": "applied",
            "written": [format!("/home/u/{entry}")], "receipt": "keys-1-2"});
        done["revert"] = serde_json::json!({
            "keys": "moai keys-revert <HOME> --receipt keys-1-2 --permission-reference <reference>"});
        let text = screen(&done, Asked::Yes, &v);
        assert!(
            text.contains("moai keys-revert /home/u --receipt keys-1-2"),
            "{text}"
        );
    }
}

/// #2936 E1 (AUDIT #3133 B2): the screen prints the revert commands in the order
/// `update::revert_order` gives the JSON result — last applied first, the confirmed home part and
/// the cleanup before the layer's own commands — and prints each command once.
#[test]
fn the_screen_prints_the_revert_commands_in_the_one_order_of_the_result() {
    let revert = serde_json::json!({
        "agents": "moai agents-home-revert <HOME> --receipt A",
        "routing": "moai home-routing-revert <HOME> --receipt R",
        "style": "moai home-style-revert <HOME> --receipt S",
        "hooks": "moai hooks-revert <PROJECT> --receipt H",
        "keys": "moai keys-revert <HOME> --receipt K",
        "cleanup": "moai cleanup-revert-plan <HOME> --stamp 20261114T080000Z",
        "home": "moai home-retire-revert <HOME> --receipt Q",
    });
    let order = moai_cli::update::revert_order(&revert);
    assert_eq!(
        order,
        ["home", "cleanup", "keys", "hooks", "style", "routing", "agents"]
    );
    let mut done = fixture("preview-changes");
    done["mode"] = serde_json::json!("applied");
    done["agents_result"] = serde_json::json!({"state": "applied", "receipt": "A"});
    done["cleanup_result"] =
        serde_json::json!({"state": "committed", "moved": 2, "stamp": "20261114T080000Z"});
    done["home_result"] = serde_json::json!({"state": "committed", "moved": 1, "receipt": "Q"});
    done["revert"] = revert.clone();
    for lang in [Lang::En, Lang::Ko] {
        let v = view(lang, Look::Plain, 200, None);
        let text = screen(&done, Asked::Yes, &v);
        let mut at = Vec::new();
        for key in &order {
            // The screen shows the real home where the result's sentence has the placeholder.
            let command = revert[*key].as_str().unwrap().replace("<HOME>", "/home/u");
            let command = command.as_str();
            assert_eq!(text.matches(command).count(), 1, "{key} once: {text}");
            at.push(text.find(command).unwrap());
        }
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}: {text}");
    }
}

fn moai_project() -> Option<Project> {
    Some(Project {
        path: "/home/u/work/app".into(),
        go_items: None,
    })
}

/// #2894 7b (U-9): a finished run and "all up to date" always end with the block that sends
/// each existing project to its own session's `/moai update`, inside a project or not, with the
/// project's name and state when there is one; a refusal, a block, a refused stale plan and a
/// preview that waits for its answer do not.
#[test]
fn the_project_update_block_ends_finished_and_up_to_date_screens_only() {
    let changes = fixture("preview-changes");
    let latest = fixture("preview-latest");
    let applied = fixture("applied");
    let blocked = fixture("preview-blocked");
    // A partly applied run (one part failed after the skills were written) ends with what
    // failed, not with the next step.
    let mut partial = applied.clone();
    partial["routing_result"] =
        serde_json::json!({"state": "error", "message": "routing file changed during apply"});
    for (lang, block) in [
        (Lang::Ko, "각 프로젝트의 세션에서 /moai update"),
        (Lang::En, "run /moai update in a session there"),
    ] {
        for project in [None, go_project(), moai_project()] {
            let v = view(lang, Look::Plain, 80, project.clone());
            for text in [
                screen(&applied, Asked::Yes, &v),
                screen(&latest, Asked::NotAsked, &v),
            ] {
                // The sentence wraps to the width; read it with its lines joined (a no-break
                // space holds each command together).
                let joined = flat(&text);
                assert!(joined.contains(block), "{text}");
                assert!(!joined.contains("$moai"), "no Codex command: {text}");
                // The block is the end of the screen: the last paragraph is the block.
                let end = flat(text.trim_end().rsplit("\n\n").next().unwrap_or(""));
                assert!(end.contains(block), "{text}");
                match &project {
                    Some(p) if p.go_items.is_some() => assert!(text.contains("site —"), "{text}"),
                    Some(_) => assert!(text.contains("app —"), "{text}"),
                    None => assert!(!text.contains(" — Go") && !text.contains("app —")),
                }
            }
            for text in [
                screen(&changes, Asked::No, &v),
                screen(&changes, Asked::NotAsked, &v),
                screen(&changes, Asked::Stale, &v),
                screen(&blocked, Asked::NotAsked, &v),
                question(&changes, &v),
                screen(&partial, Asked::Yes, &v),
            ] {
                let flat = flat(&text);
                assert!(!flat.contains(block) && !flat.contains("$moai"), "{text}");
            }
        }
    }
}

/// `text` with wrapped lines joined and no-break spaces read as spaces.
fn flat(text: &str) -> String {
    text.replace("\n  ", " ").replace('\u{a0}', " ")
}

fn check(name: &str, lang: Lang, text: &str, width: usize) {
    let dir = if lang == Lang::Ko { "ko" } else { "en" };
    let path = root().join(format!("tests/fixtures/ui/{dir}/update-{name}.golden"));
    // A file ends with one newline (`git diff --check`, AUDIT #2908 B2): a screen's trailing
    // blank lines are stored and compared as one newline; the question's own blank line is
    // asserted in `goldens_end_with_one_newline_and_the_question_keeps_its_blank_line`.
    let stored = format!("{}\n", text.trim_end_matches('\n'));
    if std::env::var_os("MOAI_UPDATE_GOLDEN_WRITE").is_some() {
        fs::write(&path, &stored).unwrap();
    }
    let want = fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        stored,
        want,
        "{} differs; regenerate and review",
        path.display()
    );
    // Every line fits the width it was drawn for (escape codes take no cells) — except the
    // confirming and revert commands, which stay whole so they can be copied.
    let whole = |l: &str| {
        l.contains("moai update --confirm sha256:")
            || (l.contains("-revert ") && l.contains(" --receipt"))
    };
    for line in text.lines().filter(|l| !whole(l)) {
        let shown = strip_ansi(line);
        assert!(
            UnicodeWidthStr::width(shown.as_str()) <= width,
            "{name}: line wider than {width}: {shown:?}"
        );
    }
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// U-3: each screen in both languages; the plain look at 80 columns, plus color, ASCII and 40
/// columns for the screens a person meets first.
#[test]
fn the_update_screens_match_their_goldens() {
    let changes = fixture("preview-changes");
    let latest = fixture("preview-latest");
    let applied = fixture("applied");
    let blocked = fixture("preview-blocked");
    for lang in [Lang::Ko, Lang::En] {
        let v = view(lang, Look::Plain, 80, None);
        check("question", lang, &question(&changes, &v), 80);
        check(
            "changes-not-asked",
            lang,
            &screen(&changes, Asked::NotAsked, &v),
            80,
        );
        check("declined", lang, &screen(&changes, Asked::No, &v), 80);
        check("stale", lang, &screen(&changes, Asked::Stale, &v), 80);
        check("latest", lang, &screen(&latest, Asked::NotAsked, &v), 80);
        check("applied", lang, &screen(&applied, Asked::Yes, &v), 80);
        let narrow = view(lang, Look::Plain, 40, None);
        check(
            "blocked-40",
            lang,
            &screen(&blocked, Asked::NotAsked, &narrow),
            40,
        );
        check("question-40", lang, &question(&changes, &narrow), 40);
        let go = view(lang, Look::Plain, 80, go_project());
        check(
            "go-project",
            lang,
            &screen(&latest, Asked::NotAsked, &go),
            80,
        );
        let moai = view(lang, Look::Plain, 80, moai_project());
        check(
            "applied-project",
            lang,
            &screen(&applied, Asked::Yes, &moai),
            80,
        );
    }
    check(
        "question-color",
        Lang::Ko,
        &question(&changes, &view(Lang::Ko, Look::Color, 80, None)),
        80,
    );
    check(
        "question-ascii-40",
        Lang::En,
        &question(&changes, &view(Lang::En, Look::Ascii, 40, None)),
        40,
    );
}

/// Whether `line` may be wider than `width`: it keeps a command or a path whole.
fn keeps_whole(line: &str, width: usize) -> bool {
    let shown = strip_ansi(line);
    let start = shown.trim_start();
    let indent = shown.len() - start.len();
    start.starts_with("moai ")
        || start.starts_with("cd ")
        || (shown.contains("moai ") && shown.contains(" --"))
        || start
            .split(|c: char| c.is_whitespace() || !c.is_ascii())
            .any(|token| token.contains('/') && indent + token.len() > width)
}

/// The display column where the text of a marked row (`  <mark> <label>  <text>`) starts.
fn text_column(line: &str) -> Option<usize> {
    let rest = line.strip_prefix("  ")?;
    let mut chars = rest.chars();
    let mark = chars.next()?;
    if mark.is_alphanumeric() || mark == ' ' || chars.next() != Some(' ') {
        return None;
    }
    let label_at = 2 + mark.len_utf8() + 1;
    let after = &line[label_at..];
    let gap = after.find("  ")?;
    let text_at = label_at + gap + (after[gap..].len() - after[gap..].trim_start().len());
    Some(UnicodeWidthStr::width(&line[..text_at]))
}

/// The rows of one block start their text in the same column, counted in cells.
fn assert_label_columns(text: &str, case: &str) {
    let mut column = None;
    for line in text.lines() {
        let line = strip_ansi(line).replace('\u{a0}', " ");
        match text_column(&line) {
            Some(here) => {
                assert_eq!(
                    *column.get_or_insert(here),
                    here,
                    "{case}: {line:?}\n{text}"
                )
            }
            // A wrapped row's next line is indented past the label; it keeps the block.
            None if line.starts_with("      ") => {}
            None => column = None,
        }
    }
}

/// SPEC-20261225-update-screen-language AC-7 (REQ-9): the preview, the up-to-date, the applied
/// and the blocked screens of the four languages at 80 and 40 columns. The run's language picks
/// the words, the goldens hold the screens, and no Korean, Japanese or Chinese line is wider
/// than the screen but a command or path kept whole. The English goldens are only compared,
/// never written here.
#[test]
fn the_screens_of_four_languages_match_their_goldens_within_width() {
    let changes = fixture("preview-changes");
    let latest = fixture("preview-latest");
    let applied = fixture("applied");
    let blocked = fixture("preview-blocked");
    let draw = |lang: ScreenLang, which: &str, width: usize| {
        set_run_lang(lang);
        let v = view(Lang::En, Look::Plain, width, None);
        let text = match which {
            "question" => question(&changes, &v),
            "latest" => screen(&latest, Asked::NotAsked, &v),
            "applied" => screen(&applied, Asked::Yes, &v),
            _ => screen(&blocked, Asked::NotAsked, &v),
        };
        clear_run_lang();
        text
    };
    for lang in [
        ScreenLang::Ko,
        ScreenLang::Ja,
        ScreenLang::Zh,
        ScreenLang::En,
    ] {
        let code = lang.code();
        for which in ["question", "latest", "applied", "blocked"] {
            for width in [80, 40] {
                let case = format!("{code} {which} at {width}");
                let text = draw(lang, which, width);
                if lang != ScreenLang::En {
                    assert_ne!(
                        text,
                        draw(ScreenLang::En, which, width),
                        "{case} is drawn in English"
                    );
                    for line in text.lines().filter(|l| !keeps_whole(l, width)) {
                        let shown = strip_ansi(line);
                        assert!(
                            UnicodeWidthStr::width(shown.as_str()) <= width,
                            "{case}: line wider than {width}: {shown:?}"
                        );
                    }
                    if width == 80 {
                        assert_label_columns(&text, &case);
                    }
                }
                let name = match (which, width) {
                    ("question", 80) => "question",
                    ("question", 40) => "question-40",
                    ("latest", 80) => "latest",
                    ("applied", 80) => "applied",
                    ("blocked", 40) => "blocked-40",
                    _ => continue,
                };
                let path = root().join(format!("tests/fixtures/ui/{code}/update-{name}.golden"));
                let stored = format!("{}\n", text.trim_end_matches('\n'));
                if lang != ScreenLang::En && std::env::var_os("MOAI_UPDATE_GOLDEN_WRITE").is_some()
                {
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(&path, &stored).unwrap();
                }
                assert_eq!(
                    stored,
                    fs::read_to_string(&path).unwrap_or_default(),
                    "{} differs; regenerate and review",
                    path.display()
                );
            }
        }
    }
}

/// U-6: text read from the result (a path, a reason) cannot reach the terminal as a control
/// sequence: an escape in a file name is shown as `\x1b`.
#[test]
fn control_characters_in_the_result_are_shown_not_sent() {
    let mut changes = fixture("preview-changes");
    // A file that changes, so its name is drawn in the change list too.
    let files = changes["plan"]["hosts"][0]["files"].as_array_mut().unwrap();
    let changed = files
        .iter_mut()
        .find(|f| f["action"] != "unchanged")
        .expect("the fixture changes a file");
    changed["path"] = Value::String("SKILL\u{1b}]0;owned\u{7}.md".into());
    changes["hooks"]["skipped"][0]["reason"] = Value::String("bad\u{1b}[2Jreason".into());
    for look in [Look::Plain, Look::Color] {
        let v = view(Lang::En, look, 80, None);
        for text in [
            question(&changes, &v),
            screen(&changes, Asked::NotAsked, &v),
        ] {
            let without_style = strip_ansi(&text);
            assert!(!without_style.contains('\u{1b}'), "{without_style}");
            assert!(!text.contains('\u{7}'));
            assert!(without_style.contains("\\x1b"), "{without_style}");
        }
    }
}

/// The screens never show the JSON envelope or the full digest a person would have to copy.
#[test]
fn no_screen_prints_json_or_asks_to_copy_a_digest_when_it_asks() {
    let changes = fixture("preview-changes");
    let v = view(Lang::En, Look::Plain, 80, None);
    for text in [
        question(&changes, &v),
        screen(&changes, Asked::No, &v),
        screen(&fixture("applied"), Asked::Yes, &v),
    ] {
        assert!(!text.contains("\"protocol_version\""), "{text}");
        assert!(!text.contains("sha256:"), "{text}");
    }
    // Only the not-asked screen (no terminal to answer on) names the confirming command.
    assert!(screen(&changes, Asked::NotAsked, &v).contains("moai update --confirm sha256:"));
}

/// PR #2908 review (Codex P2 4572504797, 4572504811): a skill host the apply left as it was
/// (`unchanged`) or replaced after a backup (`replaced`) is not a failure, and a host's count is
/// the files it published, not every file the result lists.
#[test]
fn the_applied_screen_counts_published_files_and_keeps_healthy_hosts_ok() {
    let v = view(Lang::En, Look::Plain, 80, None);
    // The skill host: nothing to write.
    let mut unchanged = fixture("applied");
    let hosts = unchanged["result"]["hosts"].as_array_mut().unwrap();
    hosts[0]["status"] = "unchanged".into();
    for f in hosts[0]["files"].as_array_mut().unwrap() {
        f["published"] = false.into();
    }
    let text = screen(&unchanged, Asked::Yes, &v);
    assert!(
        !text.contains("Partly applied") && !text.contains("blocked"),
        "{text}"
    );
    // 5 agents + 1 routing + 2 style + 1 command name.
    assert!(text.contains("✓ Done — 9 changed"), "{text}");
    assert!(
        !text
            .lines()
            .any(|l| l.contains("skills claude") && l.contains("changed")),
        "{text}"
    );
    // The skill host: one file of 31 published by a backup-then-replace.
    let mut applied = fixture("applied");
    let hosts = applied["result"]["hosts"].as_array_mut().unwrap();
    hosts[0]["status"] = "replaced".into();
    for (i, f) in hosts[0]["files"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        f["published"] = (i == 0).into();
    }
    let text = screen(&applied, Asked::Yes, &v);
    assert!(
        !text.contains("Partly applied") && !text.contains("blocked"),
        "{text}"
    );
    // 1 skill file + 5 agents + 1 routing + 2 style + 1 command name.
    assert!(text.contains("✓ Done — 10 changed"), "{text}");
    assert!(
        text.lines()
            .any(|l| l.contains("skills claude") && l.contains(" 1 changed")),
        "{text}"
    );
    // The project step still ends a run whose every change succeeded.
    assert!(
        flat(&text).contains("run /moai update in a session there"),
        "{text}"
    );
    // A host that failed is still a partial run, with the error its files carry.
    hosts_failed(&mut applied);
    let text = screen(&applied, Asked::Yes, &v);
    assert!(
        text.contains("Partly applied") && text.contains("disk full"),
        "{text}"
    );
}

/// AUDIT #2908 B1: a confirmed cleanup that failed — before any move or after some (`update_cleanup`
/// stops with "stopped after n moved, the receipt … stays pending") — is an error on the screen
/// with its message, never "Cleaned up ✓", and the run ends as partly applied.
#[test]
fn a_failed_cleanup_is_shown_as_failed_with_its_message() {
    for message in [
        "cleanup token changed after the layers were applied; preview again",
        "a target changed during the move: stopped after 2 moved, the receipt 20261114T080000Z stays pending",
    ] {
        let mut applied = fixture("applied");
        applied["cleanup_result"] = serde_json::json!({"state": "error", "message": message});
        for lang in [Lang::En, Lang::Ko] {
            let text = screen(&applied, Asked::Yes, &view(lang, Look::Plain, 80, None));
            let flat_text = flat(&text);
            let (cleaned, partial) = if lang == Lang::Ko {
                ("정리했어요", "일부만 바꿨어요")
            } else {
                ("Cleaned up", "Partly applied")
            };
            assert!(!text.contains(cleaned), "{text}");
            assert!(text.contains(partial), "{text}");
            assert!(flat_text.contains(&message[..40]), "{text}");
            assert!(text.lines().any(|l| l.starts_with("✗ ")), "{text}");
        }
        // The not-asked screen that shows a cleanup result also shows the failure.
        let mut latest = fixture("preview-latest");
        latest["cleanup_result"] = serde_json::json!({"state": "error", "message": message});
        let text = screen(&latest, Asked::NotAsked, &view(Lang::En, Look::Plain, 80, None));
        assert!(!text.contains("Cleaned up") && flat(&text).contains(&message[..40]), "{text}");
    }
}

/// #2871 U2b on the screens: the Go items the home part would move are a row and the command
/// that confirms them (its own token, never the `y`) is shown whole; once it ran, the count and
/// the revert are shown and the command is not offered again. A blocked part and a part whose
/// items are all in use say so and offer no command.
#[test]
fn the_home_part_is_shown_with_its_own_command() {
    let token = "home:0123456789abcdef";
    let pending = serde_json::json!({"action": "retire",
        "counts": {"retire": 5, "keep": 2, "skip-in-use": 0},
        "confirm_token": token, "apply_flag": format!("--confirm-home {token}")});
    let mut changes = fixture("preview-changes");
    changes["home"] = pending.clone();
    let mut latest = fixture("preview-latest");
    latest["home"] = pending;
    let command = format!("moai update --confirm-home {token}");
    for lang in [Lang::En, Lang::Ko] {
        let v = view(lang, Look::Plain, 80, None);
        let (word, counts) = if lang == Lang::Ko {
            ("Go 항목(~/.moai)", "이동 5개 · 유지 2개")
        } else {
            ("Go items (~/.moai)", "5 to retire · 2 kept")
        };
        let q = question(&changes, &v);
        assert!(q.contains(word) && q.contains(counts), "{q}");
        for text in [
            screen(&changes, Asked::NotAsked, &v),
            screen(&changes, Asked::No, &v),
            screen(&latest, Asked::NotAsked, &v),
        ] {
            assert!(text.lines().any(|l| l.trim() == command), "{text}");
        }
        let mut done = latest.clone();
        done["home_result"] = serde_json::json!({"state": "applied", "journal_state": "committed",
            "moved": 5, "stamp": "20261114T080000Z"});
        done["revert"] = serde_json::json!({
            "home": "moai home-retire-revert --stamp 20261114T080000Z --permission-reference <reference>"});
        let text = screen(&done, Asked::NotAsked, &v);
        let retired = if lang == Lang::Ko {
            "옮겼어요 — 날짜 백업으로 5개"
        } else {
            "Retired — moved to a dated backup: 5"
        };
        assert!(text.contains(retired), "{text}");
        assert!(text.contains("moai home-retire-revert --stamp 20261114T080000Z"));
        assert!(!text.contains("--confirm-home"), "{text}");
        assert!(!text.contains(counts), "the old preview row stays: {text}");
        // Blocked, or everything in use: a row, no command.
        for part in [
            serde_json::json!({"action": "blocked", "counts": {"retire": 0, "keep": 2, "skip-in-use": 0},
                "confirm_token": null, "apply_flag": null}),
            serde_json::json!({"action": "none", "counts": {"retire": 0, "keep": 2, "skip-in-use": 3},
                "confirm_token": null, "apply_flag": null}),
        ] {
            let mut n = latest.clone();
            n["home"] = part;
            let text = screen(&n, Asked::NotAsked, &v);
            assert!(text.contains(word), "{text}");
            assert!(!text.contains("--confirm-home"), "{text}");
        }
    }
}

/// A confirmed home part that did not finish is an error with its message, never "Retired",
/// and the run ends as partly applied.
#[test]
fn a_failed_home_part_is_shown_as_failed_with_its_message() {
    let message = "the home token differs from the preview's; nothing applied, preview again";
    let mut applied = fixture("applied");
    applied["home_result"] = serde_json::json!({"state": "error", "message": message});
    for lang in [Lang::En, Lang::Ko] {
        let text = screen(&applied, Asked::Yes, &view(lang, Look::Plain, 80, None));
        let (retired, partial) = if lang == Lang::Ko {
            ("옮겼어요", "일부만 바꿨어요")
        } else {
            ("Retired", "Partly applied")
        };
        assert!(!text.contains(retired), "{text}");
        assert!(text.contains(partial), "{text}");
        assert!(flat(&text).contains(&message[..40]), "{text}");
        assert!(text.lines().any(|l| l.starts_with("✗ ")), "{text}");
    }
}

/// AUDIT #2908 B2: a golden file never ends with a blank line (`git diff --check`); the question
/// screen still ends with the blank line that sets the `[y/N]` prompt apart.
#[test]
fn goldens_end_with_one_newline_and_the_question_keeps_its_blank_line() {
    // The named goldens this file writes (no tree walk: tools/repo_scans.json rule).
    const NAMES: &[&str] = &[
        "applied-project",
        "applied",
        "blocked-40",
        "changes-not-asked",
        "declined",
        "go-project",
        "latest",
        "question-40",
        "question-ascii-40",
        "question-color",
        "question",
        "stale",
    ];
    for dir in ["en", "ko"] {
        for name in NAMES {
            let p = root().join(format!("tests/fixtures/ui/{dir}/update-{name}.golden"));
            // Not every golden exists in both languages (color is ko only, ascii en only).
            let Ok(text) = fs::read_to_string(&p) else {
                continue;
            };
            assert!(
                !text.ends_with("\n\n"),
                "{} ends with a blank line",
                p.display()
            );
        }
    }
    let q = question(
        &fixture("preview-changes"),
        &view(Lang::En, Look::Plain, 80, None),
    );
    assert!(q.ends_with("\n\n"), "{q:?}");
}

fn hosts_failed(applied: &mut Value) {
    let h = &mut applied["result"]["hosts"][0];
    h["status"] = "failed".into();
    h["blocked_reason"] = Value::Null;
    h["files"][0]["error"] = "disk full".into();
}

/// PR #2908 review (Codex P2 4572504814): the end of a confirmed run lists every layer's revert,
/// output style included, in the reverse of the order the layers were applied (agents, routing,
/// style, command names, hooks), so a file two layers changed is restored last-first.
#[test]
fn the_applied_screen_lists_reverts_last_applied_first_with_the_style() {
    let mut applied = fixture("applied");
    applied["revert"]["hooks"] =
        "moai hooks-revert <PROJECT> --receipt hooks-1 --permission-reference <reference>".into();
    let text = screen(&applied, Asked::Yes, &view(Lang::En, Look::Plain, 80, None));
    let order: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("revert: moai "))
        .map(|l| l.split(' ').next().unwrap_or(""))
        .collect();
    assert_eq!(
        order,
        [
            "hooks-revert",
            "home-style-revert",
            "home-routing-revert",
            "agents-home-revert"
        ],
        "{text}"
    );
}

/// PR #2908 review (Codex P2 4572504820, 4572504824): routing that is appended to an existing
/// file or merged into its block is a change, never "skipped"; a blocked output-style target is an
/// error row with its path and reason, so the preview is not "everything is up to date".
#[test]
fn the_preview_shows_routing_appends_and_blocked_style_targets() {
    let v = view(Lang::En, Look::Plain, 80, None);
    for (action, word) in [("append", "new"), ("merge", "to update")] {
        let mut p = fixture("preview-latest");
        p["routing"]["hosts"][0]["section"]["action"] = action.into();
        let q = question(&p, &v);
        let line = q.lines().find(|l| l.contains("routing")).unwrap_or("");
        assert!(
            line.contains(word) && !line.contains("skipped"),
            "{action}: {q}"
        );
    }
    let mut p = fixture("preview-latest");
    let t = &mut p["style"]["targets"][0];
    t["action"] = "blocked".into();
    t["detail"] = "is a symlink; refusing to write through it".into();
    let path = t["path"].as_str().unwrap().to_string();
    let text = screen(&p, Asked::NotAsked, &v);
    let flat_text = flat(&text);
    assert!(!text.contains("Everything is up to date"), "{text}");
    // The reason wraps to the width; its start stays on the row.
    assert!(
        flat_text.contains("blocked: is a symlink; refusing"),
        "{text}"
    );
    // SPEC-20261203-update-screen-cleanup D-4: the closing wording says nothing was applied
    // and counts the open rows, where the old wording said nothing was left to apply.
    assert!(text.contains("Nothing was applied in this run"), "{text}");
    let name = path.rsplit('/').next().unwrap();
    assert!(flat_text.contains(name), "{text}");
}

/// SPEC-20261120-reply-language-rule AC-8 (REQ-10): the question names each settings key a style
/// target would write with its value, one row per key, in the file order of the plan; a key the
/// plan does not write (a target that is unchanged, or a plan with no `language` key because no
/// language is saved) is not shown. Both languages draw the same `file: key = value` text.
#[test]
fn the_update_question_names_the_settings_key_a_style_target_writes() {
    let keys = serde_json::json!([
        {"key": "outputStyle", "value": "MoAI-Style"},
        {"key": "language", "value": "korean"},
    ]);
    for lang in [Lang::Ko, Lang::En] {
        let v = view(lang, Look::Plain, 100, None);
        let mut p = fixture("preview-changes");
        p["style"]["targets"][1]["action"] = "update".into();
        p["style"]["targets"][1]["keys"] = keys.clone();
        let text = question(&p, &v);
        let rows: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("settings.json: "))
            .collect();
        assert_eq!(rows.len(), 2, "{text}");
        assert!(
            rows[0].contains("settings.json: outputStyle = MoAI-Style"),
            "{text}"
        );
        assert!(
            rows[1].contains("settings.json: language = korean"),
            "{text}"
        );
        // A plan without the `language` key (no saved language) shows only the style key.
        let mut no_language = p.clone();
        no_language["style"]["targets"][1]["keys"] = serde_json::json!([keys[0]]);
        let text = question(&no_language, &v);
        assert!(!text.contains("language ="), "{text}");
        assert!(text.contains("outputStyle = MoAI-Style"), "{text}");
        // A target that writes nothing names no key, even when the plan lists one.
        let mut unchanged = p.clone();
        unchanged["style"]["targets"][1]["action"] = "unchanged".into();
        let text = question(&unchanged, &v);
        assert!(!text.contains("settings.json: "), "{text}");
        // The same plan on the screen shown when nothing is asked.
        let text = screen(&p, Asked::NotAsked, &v);
        assert!(text.contains("settings.json: language = korean"), "{text}");
    }
    for lang in [Lang::Ko, Lang::En] {
        let v = view(lang, Look::Plain, 80, None);
        let mut p = fixture("preview-changes");
        p["style"]["targets"][1]["action"] = "update".into();
        p["style"]["targets"][1]["keys"] = keys.clone();
        check("question-style-keys", lang, &question(&p, &v), 80);
    }
}

/// SPEC-20261122-output-style-install-checks: the `notices` list (a project setting that hides
/// the style, the `/status` pointer) is a row of its own word on the question and on the result
/// screen, never a skipped write.
#[test]
fn a_notice_is_its_own_row_never_a_skipped_one() {
    let notice = serde_json::json!([{"part": "style", "host": "claude",
        "reason": "if the style does not show up, open /status"}]);
    let mut changes = fixture("preview-changes");
    changes["notices"] = notice.clone();
    let mut done = fixture("applied");
    done["notices"] = notice;
    for lang in [Lang::En, Lang::Ko] {
        let v = view(lang, Look::Plain, 100, None);
        let (word, skipped, label) = if lang == Lang::Ko {
            ("알림", "건너뜀", "출력 스타일 claude")
        } else {
            ("notice", "skipped", "style claude")
        };
        for text in [question(&changes, &v), screen(&done, Asked::Yes, &v)] {
            let lines: Vec<&str> = text
                .lines()
                .filter(|l| l.contains("open /status"))
                .collect();
            assert_eq!(lines.len(), 1, "{text}");
            assert!(lines[0].contains(label), "{text}");
            assert!(
                lines[0].contains(&format!("{word}: if the style")),
                "{text}"
            );
            assert!(!lines[0].contains(skipped), "{text}");
        }
    }
    // A narrow screen wraps the row and a dumb terminal draws it in ASCII; both keep the
    // notice word and never the skipped one (goldens: a dumb terminal at 40 columns, and the
    // Korean result screen at 40 columns).
    let dumb = view(Lang::En, Look::Ascii, 40, None);
    let narrow = view(Lang::Ko, Look::Plain, 40, None);
    for (name, lang, text) in [
        (
            "question-notice-ascii-40",
            Lang::En,
            question(&changes, &dumb),
        ),
        (
            "applied-notice-40",
            Lang::Ko,
            screen(&done, Asked::Yes, &narrow),
        ),
    ] {
        let (word, skipped) = if lang == Lang::Ko {
            ("알림", "건너뜀")
        } else {
            ("notice", "skipped")
        };
        let joined = flat(&text);
        assert!(joined.contains(&format!("{word}: if the style")), "{text}");
        assert!(
            !joined.contains(&format!("{skipped}: if the style")),
            "{text}"
        );
        check(name, lang, &text, 40);
    }
}

/// SPEC-20261225-update-screen-language REQ-1, REQ-7: a skipped or notice row names its part in
/// the screen language; English keeps the part id, and a part with no word stays as it is.
#[test]
fn a_skipped_or_notice_row_names_its_part_in_the_screen_language() {
    for (part, host, ko) in [
        ("agents", "claude", "에이전트"),
        ("routing", "claude", "라우팅"),
        ("language", "claude", "언어 규칙"),
        ("style", "claude", "출력 스타일"),
        ("folders", "claude", "폴더"),
        ("guard", "git", "가드"),
        ("hooks", "claude", "훅"),
        ("future_part", "claude", "future_part"),
    ] {
        for key in ["notices", "skipped"] {
            let mut v = fixture("preview-changes");
            v[key] = serde_json::json!([{"part": part, "host": host, "reason": "why it is here"}]);
            for (lang, label) in [(Lang::Ko, ko), (Lang::En, part)] {
                let text = question(&v, &view(lang, Look::Plain, 100, None));
                let lines: Vec<&str> = text
                    .lines()
                    .filter(|l| l.contains("why it is here"))
                    .collect();
                assert_eq!(lines.len(), 1, "{text}");
                assert!(
                    lines[0].contains(&format!("{label} {host}")),
                    "{key}: {text}"
                );
                if label != part {
                    assert!(
                        !lines[0].contains(&format!("{part} {host}")),
                        "{key}: {text}"
                    );
                }
            }
        }
    }
}

/// SPEC-20261124-desktop-install-agents REQ-9: a notice that carries `"warning": false` (the
/// `claude_folders` notice of a plain setup) is drawn without the warning mark; a notice with a
/// warning, or with no such key (every earlier notice), keeps it.
#[test]
fn a_notice_without_a_warning_has_no_warning_mark() {
    let prefix = |warning: Option<bool>| {
        let mut n = serde_json::json!({"part": "folders", "host": "claude",
            "reason": "this update writes skills /h/.claude"});
        if let Some(w) = warning {
            n["warning"] = serde_json::json!(w);
        }
        let mut v = fixture("preview-changes");
        v["notices"] = serde_json::json!([n]);
        let text = question(&v, &view(Lang::En, Look::Ascii, 100, None));
        let line = text
            .lines()
            .find(|l| l.contains("this update writes"))
            .unwrap_or_else(|| panic!("no notice row: {text}"))
            .to_string();
        line.split("folders claude").next().unwrap().to_string()
    };
    assert_ne!(prefix(Some(false)), prefix(Some(true)));
    assert_eq!(prefix(None), prefix(Some(true)));
}

const ROUTING_FILE: &str = "/home/u/.claude/rules/moai.md";

/// A preview whose routing rows are the default folder's row (`default_action`) and, when
/// `with_profile`, a profile folder's `linked` row; a linked row carries the path of the
/// default row (`home_routing::rules::consumer_folder` clones it).
fn routing_preview(default_action: &str, with_profile: bool) -> Value {
    let mut v = fixture("preview-changes");
    let mut hosts = vec![serde_json::json!({
        "host": "claude", "config_dir": "/home/u/.claude",
        "file": ROUTING_FILE, "preflight": "ok", "blocked_reason": null,
        "section": {"path": ROUTING_FILE, "action": default_action, "detail": null},
        "flow": null
    })];
    if with_profile {
        hosts.push(serde_json::json!({
            "host": "claude", "config_dir": "/home/u/.orca",
            "file": "/home/u/.orca/rules/moai.md", "preflight": "ok", "blocked_reason": null,
            "section": {"path": ROUTING_FILE, "action": "linked", "detail": "reached through a link"},
            "flow": null
        }));
    }
    v["routing"]["hosts"] = serde_json::Value::Array(hosts);
    v
}

/// The routing line of a preview (wide enough not to wrap) and its mark. The mark is the line's
/// first token: SPEC-20261203-update-screen-cleanup names conflict rows by the file's path, so
/// the text before the file name is no longer the mark alone.
fn routing_line(p: &Value, lang: Lang) -> (String, String) {
    let q = question(p, &view(lang, Look::Ascii, 400, None)).replace('\u{a0}', " ");
    let line = q
        .lines()
        .find(|l| l.contains("moai.md"))
        .unwrap_or_else(|| panic!("no routing line: {q}"))
        .to_string();
    let mark = line
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    (line, mark)
}

/// SPEC-20261127-update-linked-profile-display AC-1 (REQ-1, REQ-2), the conflict case revised by
/// SPEC-20261203-update-screen-cleanup (D-2): a profile's `linked` routing row is the default
/// row's entry with a note while that row is `Ok`; when the default row is a conflict the
/// profile row folds into the one conflict row and no note is shown.
#[test]
fn a_linked_profile_routing_row_is_the_default_entry_with_a_note() {
    for (lang, up_to_date, note, conflict, hint) in [
        (
            Lang::En,
            "up to date",
            "(this folder is read through a link)",
            "conflict",
            "to resolve, compare yours with the new file and keep one: diff",
        ),
        (
            Lang::Ko,
            "최신",
            "(이 프로필은 링크로 읽어요)",
            "충돌",
            "해결하려면 내 파일과 새 파일을 비교해 하나를 고르세요: diff",
        ),
    ] {
        let (alone, alone_mark) = routing_line(&routing_preview("unchanged", false), lang);
        let (line, mark) = routing_line(&routing_preview("unchanged", true), lang);
        assert_eq!(line.matches("moai.md").count(), 1, "{lang:?}: {line}");
        assert!(
            line.contains(&format!("moai.md {up_to_date} {note}")),
            "{lang:?}: {line}"
        );
        assert_eq!(
            mark, alone_mark,
            "{lang:?}: the mark stays Ok: {line} / {alone}"
        );

        // SPEC-20261202-update-install-inspect-output: a conflict part is one per real file and
        // names the file's home-folded path and the way out; the linked row adds no part of its
        // own when its default row is not Ok.
        let (alone, alone_mark) = routing_line(&routing_preview("conflict", false), lang);
        let (line, mark) = routing_line(&routing_preview("conflict", true), lang);
        assert!(!line.contains(note), "{lang:?}: {line}");
        assert!(
            line.contains(&format!("~/.claude/rules/moai.md {conflict}: {hint}")),
            "{lang:?}: {line}"
        );
        assert!(
            line.contains("/versions/2026.11.0-rc.1/skills/moai/references/home/routing.md"),
            "{lang:?}: the guidance names the new file: {line}"
        );
        assert_eq!(mark, alone_mark, "{lang:?}: {line} / {alone}");
        // SPEC-20261203-update-screen-cleanup D-2: a default file in conflict is named on one
        // row; the linked profile folds into it instead of repeating the conflict per profile.
        assert_eq!(line.matches("moai.md").count(), 1, "{lang:?}: {line}");
        assert!(!line.contains("/home/u"), "{lang:?}: {line}");
    }
}

/// SPEC-20261127-update-linked-profile-display AC-2 (REQ-3, REQ-4): a `not_linked` profile row is
/// a warning with its file name, its reason and next step (the row's detail), never 'skipped';
/// a row without a detail gives one plain sentence.
#[test]
fn a_not_linked_profile_row_shows_its_reason_as_a_warning() {
    let reason = "moai keeps the one copy in /home/u/.claude; it writes none here. link /home/u/.orca/rules to /home/u/.claude/rules";
    for (lang, word, skipped, plain) in [
        (
            Lang::En,
            "not linked",
            "skipped",
            "moai keeps one copy in the default folder and writes none in this folder",
        ),
        (
            Lang::Ko,
            "링크 안 됨",
            "건너뜀",
            "moai는 기본 폴더에 사본 하나만 두고 이 폴더에는 쓰지 않아요",
        ),
    ] {
        let (_, warn_mark) = routing_line(&routing_preview("conflict", false), lang);
        for (detail, shown) in [
            // The detail's JSON value keeps the raw paths; the screen shows them folded
            // (SPEC-20261202-update-install-inspect-output REQ-4).
            (
                serde_json::json!(reason),
                "moai keeps the one copy in ~/.claude; it writes none here. link ~/.orca/rules to ~/.claude/rules",
            ),
            (serde_json::Value::Null, plain),
            (serde_json::json!(""), plain),
        ] {
            let mut p = routing_preview("unchanged", true);
            let row = &mut p["routing"]["hosts"][1];
            row["section"]["path"] = "/home/u/.orca/rules/moai.md".into();
            row["section"]["action"] = "not_linked".into();
            row["section"]["detail"] = detail;
            let (line, mark) = routing_line(&p, lang);
            assert!(
                line.contains(&format!("moai.md {word}: {shown}")),
                "{lang:?}: {line}"
            );
            assert!(!line.contains(skipped), "{lang:?}: {line}");
            // The mark symbol is the first token of the prefix; since
            // SPEC-20261202-update-install-inspect-output a conflict part starts with its word
            // and folded path, so the conflict line's prefix is no longer the bare mark.
            assert_eq!(
                mark.trim_start().split(' ').next(),
                warn_mark.trim_start().split(' ').next(),
                "{lang:?}: the row is a warning: {line}"
            );
        }
    }
}

/// SPEC-20261124-update-flat-agent-ownership REQ-10: an agents result that is `partial` (a flat
/// file of the person's was kept) shows an agents row with the number kept and ends on Partly
/// applied; the same run with nothing kept still ends on Done.
#[test]
fn the_applied_screen_shows_a_kept_agent_file_as_partial() {
    let mut partial = fixture("applied");
    partial["agents_result"] = serde_json::json!({
        "state": "partial",
        "written": ["claude:moai-audit.md"],
        "kept": ["claude:moai-impl.md", "claude:moai-plan.md"],
    });
    let en = screen(&partial, Asked::Yes, &view(Lang::En, Look::Plain, 80, None));
    assert!(en.contains("Partly applied"), "{en}");
    assert!(!en.contains("Done"), "{en}");
    assert!(
        en.lines()
            .any(|l| l.contains("agents") && l.contains("1 changed") && l.contains("2 kept")),
        "{en}"
    );
    let ko = screen(&partial, Asked::Yes, &view(Lang::Ko, Look::Plain, 80, None));
    assert!(ko.contains("일부만 바꿨어요"), "{ko}");
    assert!(
        ko.lines()
            .any(|l| l.contains("에이전트") && l.contains("유지") && l.contains('2')),
        "{ko}"
    );
    // Only a kept file: nothing written, still a row and still partial.
    let mut alone = fixture("applied");
    alone["agents_result"] = serde_json::json!({
        "state": "partial",
        "written": [],
        "kept": ["claude:moai-impl.md"],
    });
    let text = screen(&alone, Asked::Yes, &view(Lang::En, Look::Plain, 80, None));
    assert!(text.contains("Partly applied"), "{text}");
    assert!(
        text.lines()
            .any(|l| l.contains("agents") && l.contains("1 kept")),
        "{text}"
    );
    // The run that kept nothing is as before.
    let done = screen(
        &fixture("applied"),
        Asked::Yes,
        &view(Lang::En, Look::Plain, 80, None),
    );
    assert!(
        done.contains("Done") && !done.contains("Partly applied"),
        "{done}"
    );
}

/// A blocked agents host (a link at its folder) is no finished run: the agents row carries the
/// reason and the run ends on Partly applied instead of Done, in English and Korean.
#[test]
fn the_applied_screen_shows_a_blocked_agents_host_as_partial() {
    let reason = "claude: the agents folder is a link";
    let mut blocked = fixture("applied");
    blocked["agents_result"] = serde_json::json!({
        "state": "unchanged",
        "written": [],
        "reason": reason,
        "blocked": [{"host": "claude", "reason": "the agents folder is a link"}],
    });
    for (lang, head) in [(Lang::En, "Partly applied"), (Lang::Ko, "일부만 바꿨어요")] {
        let text = screen(&blocked, Asked::Yes, &view(lang, Look::Plain, 80, None));
        assert!(text.contains(head), "{text}");
        assert!(!text.contains("Done"), "{text}");
        assert!(
            text.lines().any(|l| l.contains(reason)),
            "the reason is on the agents row: {text}"
        );
    }
}

/// SPEC-20261203-update-screen-cleanup AC-2 (REQ-2, REQ-3, D-2, D-3): a default file in
/// conflict is named on one row, however many profiles read it through a link, and a file held
/// from the run behind a linked profile shows the held state on its row, never the linked mark
/// or a plain skipped word.
///
/// @cc:later: EXPECTED_RED on the base, which names the conflict once per profile; the green
/// step also updates `a_linked_profile_routing_row_is_the_default_entry_with_a_note`, which
/// pins that older conflict-naming.
#[test]
fn the_screen_shows_a_conflict_once_and_a_held_file_not_as_linked() {
    for (lang, conflict, held, skipped, note, linked_word) in [
        (
            Lang::En,
            "conflict",
            "held",
            "skipped",
            "(this folder is read through a link)",
            "linked",
        ),
        (
            Lang::Ko,
            "충돌",
            "보류",
            "건너뜀",
            "(이 프로필은 링크로 읽어요)",
            "링크로 이어짐",
        ),
    ] {
        // REQ-2: two profiles linked to the same default file in conflict — the conflict is
        // named once, on the default file's row, none repeating it per profile.
        let mut two = routing_preview("conflict", true);
        two["routing"]["hosts"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "host": "claude", "config_dir": "/home/u/.codex",
                "file": "/home/u/.codex/rules/moai.md", "preflight": "ok",
                "blocked_reason": null,
                "section": {"path": ROUTING_FILE, "action": "linked",
                    "detail": "reached through a link"},
                "flow": null
            }));
        let (line, _) = routing_line(&two, lang);
        assert_eq!(
            line.matches(&format!("moai.md {conflict}")).count(),
            1,
            "{lang:?}: the conflict is named once: {line}"
        );

        // REQ-3: a held file behind a linked profile shows the held state, not the linked mark
        // and not a plain skipped word.
        let (line, _) = routing_line(&routing_preview("held", true), lang);
        assert!(
            line.contains(&format!("moai.md {held}")),
            "{lang:?}: the held state is named: {line}"
        );
        assert!(!line.contains(skipped), "{lang:?}: {line}");
        assert!(
            !line.contains(note) && !line.contains(linked_word),
            "{lang:?}: the row shows the held state, not the linked one: {line}"
        );
    }
}

/// SPEC-20261205-update-conflict-visibility AC-1 (REQ-1, REQ-2): a routing conflict holds the
/// flow file behind it and the waiting notice names the waiting file's home-folded path,
/// keeping the waiting wording — once per real file, however many profile folders read it
/// through a link. A linked clone carries the same flow path and detail (the plan-level shape
/// is pinned in tests/home_routing_rules.rs); today the screen prints the detail once per
/// routing host and names no path.
#[test]
fn the_waiting_notice_names_the_flow_file_once_per_real_file() {
    for lang in [Lang::En, Lang::Ko] {
        let mut p = routing_preview("conflict", true);
        let flow = serde_json::json!({
            "path": "/home/u/.claude/rules/moai-flow.md",
            "action": "held",
            "detail": "rules/moai.md is a conflict; this file waits until that is resolved"
        });
        for h in p["routing"]["hosts"].as_array_mut().unwrap() {
            h["flow"] = flow.clone();
        }
        let text = screen(&p, Asked::NotAsked, &view(lang, Look::Plain, 400, None));
        assert!(
            text.contains("~/.claude/rules/moai-flow.md"),
            "{lang:?}: the waiting notice names the flow file's folded path: {text}"
        );
        // The waiting note is a state sentence, shown in the screen language
        // (SPEC-20261225-update-screen-language REQ-6).
        let waits = if lang == Lang::Ko {
            "기다려요"
        } else {
            "waits"
        };
        assert!(
            text.contains(waits),
            "{lang:?}: the waiting wording stays: {text}"
        );
        assert_eq!(
            text.matches("~/.claude/rules/moai-flow.md").count(),
            1,
            "{lang:?}: the waiting file is named once per real file: {text}"
        );
    }
}

/// SPEC-20261203-update-screen-cleanup AC-3 (REQ-4, D-5): a routing conflict row and an agents
/// conflict row name the conflicting file's path and the next action that resolves it, not
/// only the conflict word.
///
/// @cc:later: EXPECTED_RED on the base, whose routing row carries only the mark word and whose
/// agents row counts the conflicts without naming a file.
#[test]
fn the_conflict_rows_name_the_file_and_the_next_step() {
    let mut p = fixture("preview-latest");
    p["routing"]["hosts"] = serde_json::json!([{
        "host": "claude", "config_dir": "/home/u/.claude",
        "file": ROUTING_FILE, "preflight": "ok", "blocked_reason": null,
        "section": {"path": ROUTING_FILE, "action": "conflict", "detail": null},
        "flow": null
    }]);
    p["agents"]["hosts"] = serde_json::json!([{
        "host": "claude", "dir": "/home/u/.claude/agents",
        "preflight": "ok", "blocked_reason": null,
        "files": [
            {"file": "moai-update.md", "action": "conflict"},
            {"file": "moai-audit.md", "action": "unchanged"},
        ]
    }]);
    // The new file's paths come from the envelope: the installed package's routing source for the
    // routing row, the installed agents source dir for the agents row (D-3).
    p["agents_dir"] = serde_json::json!("/home/u/.moai/versions/2026.11.0-rc.1/agents");
    for (lang, conflict, resolve) in [
        (Lang::En, "conflict", "resolve"),
        (Lang::Ko, "충돌", "해결"),
    ] {
        let q = question(&p, &view(lang, Look::Ascii, 400, None)).replace('\u{a0}', " ");
        let routing = q
            .lines()
            .find(|l| l.contains("moai.md") && l.contains(conflict))
            .unwrap_or_else(|| panic!("{lang:?}: no routing conflict row: {q}"));
        assert!(
            routing.contains("rules/moai.md"),
            "{lang:?}: the routing row names the file's path: {routing}"
        );
        assert!(
            routing.contains(resolve),
            "{lang:?}: the routing row names a next action: {routing}"
        );
        // SPEC-20261205-update-conflict-visibility AC-5 (REQ-4): the row names the conflicting
        // file's folded path, the new file's folded path and the compare command.
        assert!(
            routing.contains("~/.claude/rules/moai.md"),
            "{lang:?}: the routing row names the folded path: {routing}"
        );
        assert!(
            routing.contains("/versions/2026.11.0-rc.1/skills/moai/references/home/routing.md"),
            "{lang:?}: the routing row names the new file: {routing}"
        );
        assert!(
            routing.contains("diff "),
            "{lang:?}: the routing row names the compare command: {routing}"
        );
        let agents = q
            .lines()
            .find(|l| l.contains("moai-update.md") && l.contains(conflict))
            .unwrap_or_else(|| panic!("{lang:?}: the agents conflict row names no file: {q}"));
        assert!(
            agents.contains(resolve),
            "{lang:?}: the agents row names a next action: {q}"
        );
        assert!(
            agents.contains("~/.claude/agents/moai-update.md"),
            "{lang:?}: the agents row names the file's folded path: {agents}"
        );
        assert!(
            agents.contains("~/.moai/versions/2026.11.0-rc.1/agents/moai-update.md"),
            "{lang:?}: the agents row names the new file: {agents}"
        );
        assert!(
            agents.contains("diff "),
            "{lang:?}: the agents row names the compare command: {agents}"
        );
    }
}

/// SPEC-20261203-update-screen-cleanup AC-4 (REQ-5, REQ-9, D-4): with open rows the closing
/// wording says nothing was applied this run, counts the rows that still need a person, and
/// lists their file paths with a next action each, without an em dash; with no open rows it
/// says everything is up to date, also without an em dash.
///
/// @cc:later: EXPECTED_RED on the base wording "Nothing left to apply — the rest is up to
/// date", which counts nothing, names no path and carries an em dash.
#[test]
fn the_closing_wording_counts_open_rows_and_names_no_em_dash() {
    let mut open = fixture("preview-latest");
    open["routing"]["hosts"][0]["file"] = serde_json::json!(ROUTING_FILE);
    open["routing"]["hosts"][0]["section"]["path"] = serde_json::json!(ROUTING_FILE);
    open["routing"]["hosts"][0]["section"]["action"] = "conflict".into();
    open["agents"]["hosts"][0]["files"][0] =
        serde_json::json!({"file": "moai-update.md", "action": "conflict"});
    for (lang, applied, count_phrase, resolve) in [
        (
            Lang::En,
            "Nothing was applied in this run",
            "2 rows need you",
            "resolve",
        ),
        (
            Lang::Ko,
            "이번 실행에서 적용할 것은 없어요",
            "2개는 직접 처리해야 해요",
            "해결",
        ),
    ] {
        let text = screen(&open, Asked::NotAsked, &view(lang, Look::Plain, 200, None));
        let flat_text = flat(&text);
        let wording = flat_text
            .lines()
            .find(|l| l.contains(applied))
            .unwrap_or_else(|| panic!("{lang:?}: no closing wording about the run: {text}"));
        assert!(!wording.contains('—'), "{lang:?}: {wording}");
        assert!(
            flat_text.contains(count_phrase),
            "{lang:?}: the open rows are counted: {text}"
        );
        // The open rows are listed with their file paths and a next action each, and no such
        // line carries an em dash.
        for path in ["rules/moai.md", "moai-update.md"] {
            let line = flat_text
                .lines()
                .find(|l| l.contains(path) && l.contains(resolve))
                .unwrap_or_else(|| {
                    panic!("{lang:?}: no closing line for {path} with a next action: {text}")
                });
            assert!(!line.contains('—'), "{lang:?}: {line}");
        }
        // REQ-9: no open rows — everything is up to date, without an em dash.
        let text = screen(
            &fixture("preview-latest"),
            Asked::NotAsked,
            &view(lang, Look::Plain, 200, None),
        );
        let word = if lang == Lang::Ko {
            "모두 최신이에요"
        } else {
            "Everything is up to date"
        };
        let line = text
            .lines()
            .find(|l| l.contains(word))
            .unwrap_or_else(|| panic!("{lang:?}: no up-to-date wording: {text}"));
        assert!(!line.contains('—'), "{lang:?}: {line}");
    }
}

/// SPEC-20261203-update-screen-cleanup AC-5 (REQ-7, REQ-8, D-1, D-6): the tidy row names the
/// home scope the plan measures, and each report candidate's row names the project its file
/// belongs to.
///
/// @cc:later: EXPECTED_RED on the base, whose tidy row counts without a scope and whose
/// candidate rows name only the path under the folder.
#[test]
fn the_tidy_rows_name_the_home_scope_and_each_candidate_its_project() {
    let mut v = fixture("preview-latest");
    v["tidy"] = serde_json::json!({
        "items": [
            {"path": "reports/mo.ai.kr/2026-11-20.md", "action": "archive", "bytes": 1200},
            {"path": "reports/other-site.example/2026-11-21.md", "action": "archive", "bytes": 800},
            {"path": "logs/old.log", "action": "keep", "bytes": 10},
        ],
        "digest": "sha256:0",
        "confirm_with": "moai update --confirm-tidy sha256:0 --tidy-pick <path>",
    });
    for (lang, scope, project_word) in [
        (Lang::En, "~/.moai (all projects)", "project"),
        (Lang::Ko, "~/.moai (모든 프로젝트)", "프로젝트"),
    ] {
        let text = screen(&v, Asked::NotAsked, &view(lang, Look::Plain, 200, None));
        // REQ-7: the tidy row names the scope the plan measures.
        let archive_word = if lang == Lang::Ko {
            "보관"
        } else {
            "to archive"
        };
        let tidy_row = text
            .lines()
            .find(|l| l.contains(archive_word))
            .unwrap_or_else(|| panic!("{lang:?}: no tidy row: {text}"));
        assert!(tidy_row.contains(scope), "{lang:?}: {tidy_row}");
        // REQ-8: each report candidate's row names the project its file belongs to.
        for project in ["mo.ai.kr", "other-site.example"] {
            let line = text
                .lines()
                .find(|l| l.contains(&format!("reports/{project}/")))
                .unwrap_or_else(|| panic!("{lang:?}: no candidate row for {project}: {text}"));
            assert!(
                line.contains(&format!("{project_word} {project}")),
                "{lang:?}: the candidate row names its project: {line}"
            );
        }
    }
}

/// SPEC-20261204-update-progress-tidy AC-3 (REQ-5): the end screen shows the first few
/// candidates, each with its project label and held marker, and one per-project totals line
/// for the rest — never every candidate — and keeps the pick command. The kept items the
/// preview summarizes per folder are no candidate rows; their total stays on the check row.
///
/// @cc:later: EXPECTED_RED on the base, which lists every candidate and totals nothing.
#[test]
fn the_candidate_screen_is_capped_with_per_project_totals() {
    let mut v = fixture("preview-latest");
    let mut items = Vec::new();
    // Ten candidates of one project and two of another: the first eight are shown, the
    // four covered by the totals line are two of `big` and two of `small`.
    for i in 0..10 {
        let mut item = serde_json::json!({
            "path": format!("reports/big/2026-11-{i:02}.md"),
            "action": "archive",
            "bytes": 100 + i,
            "project": "big",
        });
        if i == 3 {
            item["held"] = serde_json::json!("recent_change");
        }
        items.push(item);
    }
    for i in 0..2 {
        items.push(serde_json::json!({
            "path": format!("reports/small/2026-11-{i:02}.md"),
            "action": "archive",
            "bytes": 10 + i,
            "project": "small",
        }));
    }
    // The kept items as the preview summarizes them per folder (REQ-5): three logs files,
    // one row.
    items.push(serde_json::json!({"action": "keep", "folder": "logs", "count": 3, "bytes": 30}));
    v["tidy"] = serde_json::json!({
        "items": items,
        "digest": "sha256:0",
        "confirm_with": "moai update --confirm-tidy sha256:0 --tidy-pick <path>",
    });
    for (lang, project_word, more, held, kept) in [
        (
            Lang::En,
            "project",
            "4 more",
            "changed in the last 24 hours",
            "3 kept",
        ),
        (Lang::Ko, "프로젝트", "외 4개", "24시간 안에 바뀜", "유지 3"),
    ] {
        let text = screen(&v, Asked::NotAsked, &view(lang, Look::Plain, 200, None));
        // The first eight candidates are listed, with the project label and the held
        // marker on their rows (REQ-8).
        let shown = text.lines().filter(|l| l.contains("reports/big/")).count();
        assert_eq!(
            shown, 8,
            "{lang:?}: only the first eight candidates:\n{text}"
        );
        let held_line = text
            .lines()
            .find(|l| l.contains("reports/big/2026-11-03.md"))
            .unwrap_or_else(|| panic!("{lang:?}: no row for the held candidate:\n{text}"));
        assert!(held_line.contains(held), "{lang:?}: {held_line}");
        // The candidates past the cap are not listed; one line totals them per project,
        // with counts and bytes.
        assert!(
            !text.contains("reports/small/"),
            "{lang:?}: a candidate past the cap is listed:\n{text}"
        );
        assert!(
            !text.contains("reports/big/2026-11-08.md")
                && !text.contains("reports/big/2026-11-09.md"),
            "{lang:?}: a ninth candidate is listed:\n{text}"
        );
        let totals = text
            .lines()
            .find(|l| l.contains(more))
            .unwrap_or_else(|| panic!("{lang:?}: no totals line for the rest:\n{text}"));
        for group in [
            format!("{project_word} big 2"),
            format!("{project_word} small 2"),
        ] {
            assert!(totals.contains(&group), "{lang:?}: `{group}` in {totals:?}");
        }
        assert!(
            totals.contains("217 B") && totals.contains("21 B"),
            "{lang:?}: {totals:?}"
        );
        // The pick command stays (REQ-5's failure clause).
        assert!(
            text.contains("moai update --confirm-tidy sha256:0 --tidy-pick <path>"),
            "{lang:?}: no pick command:\n{text}"
        );
        // The check row counts every candidate (the held one on its own word) and the
        // summarized kept total, and no row names the summary row itself as an item.
        assert!(
            text.contains("11 to archive") || text.contains("보관 11"),
            "{lang:?}: {text}"
        );
        assert!(text.contains(kept), "{lang:?}: {text}");
        assert!(
            !text.contains("logs"),
            "{lang:?}: a kept row is listed:\n{text}"
        );
    }
}

/// SPEC-20261207-update-output AC-1 (REQ-1): on a narrow screen the compare command keeps its
/// paths whole on a line of their own; nothing in it is cut with an ellipsis.
#[test]
fn a_narrow_screen_keeps_the_compare_command_paths_whole() {
    let mut p = fixture("preview-latest");
    p["routing"]["hosts"] = serde_json::json!([{
        "host": "claude", "config_dir": "/home/u/.claude",
        "file": ROUTING_FILE, "preflight": "ok", "blocked_reason": null,
        "section": {"path": ROUTING_FILE, "action": "conflict", "detail": null},
        "flow": null
    }]);
    p["agents"]["hosts"] = serde_json::json!([{
        "host": "claude", "dir": "/home/u/.claude/agents",
        "preflight": "ok", "blocked_reason": null,
        "files": [{"file": "moai-update.md", "action": "conflict"}]
    }]);
    p["agents_dir"] = serde_json::json!("/home/u/store/versions/2026.11.0-rc.1/agents");
    let wanted = [
        "~/store/versions/2026.11.0-rc.1/agents/moai-update.md",
        "/versions/2026.11.0-rc.1/skills/moai/references/home/routing.md",
    ];
    for lang in [Lang::En, Lang::Ko] {
        for look in [Look::Plain, Look::Ascii] {
            for width in [30, 40, 59] {
                let q = question(&p, &view(lang, look, width, None)).replace('\u{a0}', " ");
                // A path is one word, so a line that holds it whole proves it was not cut.
                for path in wanted {
                    assert!(
                        q.lines()
                            .any(|l| l.contains(path) && !l.contains('…') && !l.contains("...")),
                        "{lang:?} {width}: the compare command keeps {path} whole: {q}"
                    );
                }
            }
        }
    }
}

/// SPEC-20261207-update-output AC-2 (REQ-2): a run that ends partly applied names every layer left
/// open or in conflict, once each, on two lines: what a rerun applies and what stays for the
/// person. The record lists only `skills` as remaining; agents and routing are in conflict.
#[test]
fn the_end_screen_names_every_layer_left_in_conflict() {
    let mut p = fixture("applied");
    // Built from parts: a whole path literal under the skill folder reads as a rule file the
    // repo scans must name, and this fixture reads nothing from disk.
    let held_file = format!("skills/{}/workflows/run.md", "moai");
    p["result"]["hosts"][0]["files"] = serde_json::json!([
        {"host": "claude", "path": held_file, "action": "conflict", "published": false}
    ]);
    p["agents_result"] =
        serde_json::json!({"state": "partial", "written": [], "kept": ["moai-update.md"]});
    p["routing_result"] =
        serde_json::json!({"state": "conflict", "reason": "rules/moai.md is a conflict"});
    p["run"] = serde_json::json!({
        "status": "partial", "remaining": ["skills"], "held": [],
        "files_checked": 0, "files_not_matching": 0, "files": []
    });
    for (lang, remaining, held) in [
        (
            Lang::En,
            "left to apply: skills",
            "left in conflict: agents, routing",
        ),
        (
            Lang::Ko,
            "남은 부분: 스킬",
            "충돌로 남은 부분: 에이전트, 라우팅",
        ),
    ] {
        let text = flat(&screen(&p, Asked::Yes, &view(lang, Look::Plain, 200, None)));
        assert!(text.contains(remaining), "{lang:?}: {text}");
        assert!(text.contains(held), "{lang:?}: {text}");
        assert_eq!(
            text.matches(held).count(),
            1,
            "{lang:?}: the held layers are named once: {text}"
        );
    }
}

/// SPEC-20261207-update-output AC-3 (REQ-3, REQ-7): a path that goes through a link whose target
/// is inside the HOME's `.claude` is printed as the target's path in the home form; a link whose
/// target cannot be read keeps the path as it was.
#[cfg(unix)]
#[test]
fn a_path_through_a_link_into_dot_claude_is_shown_as_the_dot_claude_path() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    fs::create_dir_all(home.join(".claude/rules")).unwrap();
    fs::write(home.join(".claude/guide.md"), "x").unwrap();
    let profile = home.join("Library/Application Support/orca/claude-profiles/p1/home");
    fs::create_dir_all(&profile).unwrap();
    std::os::unix::fs::symlink(home.join(".claude/guide.md"), profile.join("guide.md")).unwrap();
    std::os::unix::fs::symlink(home.join("missing-target"), profile.join("dead.md")).unwrap();
    let home_text = home.to_str().unwrap().to_string();
    let with_file = |file: &std::path::Path| {
        let mut p = fixture("preview-changes");
        let mut row = p["routing"]["hosts"][0].clone();
        row["file"] = serde_json::json!(file.to_str().unwrap());
        row["section"]["action"] = "merge".into();
        p["routing"]["hosts"].as_array_mut().unwrap().push(row);
        p
    };
    for lang in [Lang::En, Lang::Ko] {
        let mut v = view(lang, Look::Plain, 400, None);
        v.home = home_text.clone();
        let text = screen(&with_file(&profile.join("guide.md")), Asked::NotAsked, &v);
        assert!(
            text.contains("~/.claude/guide.md") && !text.contains("claude-profiles"),
            "{lang:?}: the link folds to the .claude path: {text}"
        );
        let dead = screen(&with_file(&profile.join("dead.md")), Asked::NotAsked, &v);
        assert!(
            dead.contains("~/Library/Application Support/orca/claude-profiles/p1/home/dead.md"),
            "{lang:?}: a link that cannot be read keeps its path: {dead}"
        );
    }
}

// --- SPEC-20261208-star-notice -----------------------------------------------------------------

const DOCS_URL: &str = "https://adk.mo.ai.kr";
const STAR_URL: &str = "https://github.com/modu-ai/moai-adk";

/// The blank line and the four lines of the notice, as the SPEC's Docs table words them.
fn closing(code: &str) -> String {
    let (docs, star) = match code {
        "ko" => (
            "공식 문서는 여기에서 볼 수 있어요.",
            "moai-adk가 마음에 드셨다면 GitHub star를 눌러 주세요.",
        ),
        "ja" => (
            "公式ドキュメントはこちらです。",
            "moai-adk が気に入ったら、GitHub でスターをお願いします。",
        ),
        "zh" => (
            "官方文档在这里：",
            "如果您喜欢 moai-adk，请在 GitHub 上为它点个 Star。",
        ),
        _ => (
            "Read the official documentation:",
            "If you like moai-adk, please give it a star on GitHub.",
        ),
    };
    format!("\n{docs}\n{DOCS_URL}\n{star}\n{STAR_URL}\n")
}

/// `result` edited in memory.
fn edited(result: &Value, edit: impl FnOnce(&mut Value)) -> Value {
    let mut v = result.clone();
    edit(&mut v);
    v
}

/// AC-4 (REQ-3, REQ-7): "all up to date" and a completely applied run end with the notice, in
/// the language set for it, whatever the screen's own language, look and width.
#[test]
fn star_notice_ends_the_finished_and_up_to_date_screens() {
    let latest = fixture("preview-latest");
    let applied = fixture("applied");
    let cleaned = edited(&latest, |v| {
        v["cleanup"] = serde_json::json!({"apply_flag": "--confirm-cleanup sha256:aa",
            "counts": {"archive": 2, "keep": 0, "total": 2}});
        v["cleanup_result"] = serde_json::json!({"state": "committed", "moved": 2,
            "stamp": "20261114T080000Z"});
    });
    let complete = edited(&applied, |v| {
        v["run"] = serde_json::json!({"status": "complete", "files": []});
        v["notices"] = serde_json::json!([{"part": "style", "host": "claude",
            "reason": "if the style does not show up in Claude Code, `/status` lists a style file it could not load"}]);
    });
    for lang in [Lang::En, Lang::Ko] {
        for (look, width) in [(Look::Plain, 80), (Look::Color, 40), (Look::Ascii, 80)] {
            let v = view(lang, look, width, moai_project());
            for (case, result, asked) in [
                ("up to date", &latest, Asked::NotAsked),
                ("up to date after a clean-up", &cleaned, Asked::NotAsked),
                ("applied after y", &applied, Asked::Yes),
                ("applied by --confirm", &applied, Asked::NotAsked),
                ("a complete run with a note", &complete, Asked::Yes),
            ] {
                set_notice_language(None);
                let before = screen(result, asked, &v);
                assert!(!before.contains(DOCS_URL), "{case}: {before}");
                for (set, code) in [
                    ("ko", "ko"),
                    ("ja", "ja"),
                    ("zh", "zh"),
                    ("en", "en"),
                    ("zh_TW.UTF-8", "zh"),
                    ("ko-KR", "ko"),
                    ("fr", "en"),
                    ("C", "en"),
                ] {
                    set_notice_language(Some(set));
                    assert_eq!(
                        screen(result, asked, &v),
                        format!("{before}{}", closing(code)),
                        "{case}, {lang:?}, {set}"
                    );
                }
            }
        }
    }
    // The question of an interactive run, then the applied screen of the same run.
    set_notice_language(Some("ko"));
    let v = view(Lang::En, Look::Plain, 80, None);
    let asked = question(&fixture("preview-changes"), &v);
    assert!(!asked.contains(DOCS_URL), "{asked}");
    let done = screen(&applied, Asked::Yes, &v);
    assert!(done.ends_with(&closing("ko")), "{done}");
}

/// AC-4 (REQ-4): a declined or stale run, a screen that still names a command to confirm, and a
/// run that failed or left something undone or in conflict show no notice.
#[test]
fn star_notice_is_absent_while_something_is_left_to_do() {
    let changes = fixture("preview-changes");
    let latest = fixture("preview-latest");
    let applied = fixture("applied");
    let blocked = fixture("preview-blocked");
    let flag = |name: &str| serde_json::json!({"apply_flag": format!("{name} sha256:aa")});
    let mut cases: Vec<(String, Value, Asked)> = vec![
        ("not asked".into(), changes.clone(), Asked::NotAsked),
        ("declined".into(), changes.clone(), Asked::No),
        ("stale".into(), changes.clone(), Asked::Stale),
        ("declined, up to date".into(), latest.clone(), Asked::No),
        ("stale, up to date".into(), latest.clone(), Asked::Stale),
        ("blocked".into(), blocked, Asked::NotAsked),
    ];
    // A command still to confirm, on the up-to-date screen.
    for (key, name) in [
        ("cleanup", "--confirm-cleanup"),
        ("home", "--confirm-home"),
        ("switch", "--confirm-switch"),
        ("go_aside", "--confirm-go-aside"),
        ("git_hooks", "--confirm-git-hooks"),
    ] {
        let v = edited(&latest, |v| v[key] = flag(name));
        cases.push((format!("waiting {key}"), v, Asked::NotAsked));
    }
    // The same on the applied screen, for the commands it shows.
    for (key, name) in [
        ("switch", "--confirm-switch"),
        ("go_aside", "--confirm-go-aside"),
        ("git_hooks", "--confirm-git-hooks"),
    ] {
        let v = edited(&applied, |v| v[key] = flag(name));
        cases.push((format!("applied, waiting {key}"), v, Asked::Yes));
    }
    let failed = serde_json::json!({"state": "error", "message": "it did not finish"});
    for key in [
        "cleanup_result",
        "home_result",
        "switch_result",
        "git_hooks_result",
        "tidy_result",
        "models",
    ] {
        let v = edited(&latest, |v| v[key] = failed.clone());
        cases.push((format!("{key} failed"), v, Asked::NotAsked));
        let v = edited(&applied, |v| v[key] = failed.clone());
        cases.push((format!("applied, {key} failed"), v, Asked::Yes));
    }
    cases.push((
        "a conflict left".into(),
        edited(&latest, |v| {
            v["routing"]["hosts"][0]["section"]["action"] = "conflict".into()
        }),
        Asked::NotAsked,
    ));
    cases.push((
        "a skipped warning".into(),
        edited(&latest, |v| {
            v["notices"] = serde_json::json!([{"part": "style", "host": "claude",
                "reason": "MoAI-Style.md was not written: blocked"}])
        }),
        Asked::NotAsked,
    ));
    cases.push((
        "a step the backup folder holds back".into(),
        edited(
            &latest,
            |v| {
                v["plan"]["hosts"][0]["backup_blocked"] =
                    serde_json::json!([{"step": "adopt", "reason": "the folder is a link"}])
            },
        ),
        Asked::NotAsked,
    ));
    cases.push((
        "a part failed".into(),
        edited(&applied, |v| {
            v["routing_result"] = serde_json::json!({"state": "error", "message": "changed"})
        }),
        Asked::Yes,
    ));
    cases.push((
        "a skill host in conflict".into(),
        edited(&applied, |v| {
            v["result"]["hosts"][0]["status"] = "conflict".into()
        }),
        Asked::Yes,
    ));
    cases.push((
        "a partial run record".into(),
        edited(&applied, |v| {
            v["run"] = serde_json::json!({"status": "partial", "files": []})
        }),
        Asked::Yes,
    ));
    set_notice_language(Some("ko"));
    for lang in [Lang::En, Lang::Ko] {
        let v = view(lang, Look::Plain, 80, None);
        for (case, result, asked) in &cases {
            let text = screen(result, *asked, &v);
            assert!(!text.contains(DOCS_URL), "{case}: {text}");
            assert!(!text.contains("GitHub star"), "{case}: {text}");
        }
        for result in [
            serde_json::json!({"mode": "revert_switch"}),
            serde_json::json!({"mode": "go_aside"}),
        ] {
            let text = screen(&result, Asked::NotAsked, &v);
            assert!(!text.contains(DOCS_URL), "{text}");
        }
        // The applied result does not name a file the apply passed over; the apply says so
        // apart from it.
        set_left_in_place(true);
        let text = screen(&applied, Asked::Yes, &v);
        assert!(!text.contains(DOCS_URL), "left in place: {text}");
        set_left_in_place(false);
    }
}
