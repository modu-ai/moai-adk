//! SPEC-20261202-update-install-inspect-output: the approved `moai update` screen wording,
//! pinned in English and Korean before the screen layer changes. Every test draws the screen
//! from a saved preview fixture (`tests/fixtures/update_tux/*.json`) edited in memory — the
//! saved files are never rewritten — and asserts the wording listed in the SPEC's Plan (step 3).

mod common;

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

/// SPEC-20261208-star-notice AC-5 and AC-8: the real binary in a temporary HOME, at a pseudo
/// terminal and on pipes.
#[cfg(unix)]
mod terminal {
    use crate::common::{self, pty::Terminal, CleanEnv};
    use serde_json::Value;
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };
    use tempfile::TempDir;

    const DOCS_URL: &str = "https://adk.mo.ai.kr";
    const STAR_URL: &str = "https://github.com/modu-ai/moai-adk";

    /// The four lines of the notice, as the SPEC's Docs table words them.
    fn notice(code: &str) -> [&'static str; 4] {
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
        [docs, DOCS_URL, star, STAR_URL]
    }

    /// A HOME with the release layout, where one scripted `--confirm` applied everything: the
    /// next `moai update` is "all up to date".
    struct Installed {
        _tmp: TempDir,
        home: PathBuf,
        exe: PathBuf,
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for e in fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let target = to.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy_tree(&e.path(), &target);
            } else {
                fs::copy(e.path(), target).unwrap();
            }
        }
    }

    /// The release layout in a HOME where no update has run yet.
    fn fresh() -> Installed {
        let tmp = TempDir::new().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap().join("home");
        fs::create_dir_all(&home).unwrap();
        let version = moai_cli::home_root::path(&home).join("versions/a");
        fs::create_dir_all(version.join("bin")).unwrap();
        let cli = version.join("bin/moai-cli");
        common::copy_executable(Path::new(common::MOAI_BIN), &cli);
        let exe = version.join("bin/moai");
        fs::hard_link(&cli, &exe).unwrap();
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        copy_tree(&repo.join("skills/moai"), &version.join("skills/moai"));
        copy_tree(&repo.join("agents"), &version.join("agents"));
        Installed {
            _tmp: tmp,
            home,
            exe,
        }
    }

    /// One scripted `--confirm` of the current plan, so the next `moai update` is "all up to
    /// date" again.
    fn settle(fx: &Installed) {
        let preview = envelope(&piped(fx, &["update", "--json"]));
        let digest = preview["plan_digest"].as_str().unwrap().to_string();
        let applied = envelope(&piped(fx, &["update", "--confirm", &digest, "--json"]));
        assert_eq!(applied["mode"], "applied", "{applied}");
        // Receipts carry second-resolution timestamps.
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }

    fn installed() -> Installed {
        let installed = fresh();
        settle(&installed);
        installed
    }

    /// `moai` with every stream on a pipe.
    fn piped(fx: &Installed, args: &[&str]) -> std::process::Output {
        let mut cmd = Command::new(&fx.exe);
        cmd.args(args)
            .clean_env()
            .env("PATH", common::git::path_env())
            .env("HOME", &fx.home)
            .env("LC_ALL", "C")
            .current_dir(&fx.home);
        common::pty::output_within(&mut cmd, None)
    }

    fn envelope(out: &std::process::Output) -> Value {
        let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
            panic!(
                "no envelope: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        assert_eq!(v["ok"], true, "{v}");
        v["result"].clone()
    }

    /// `moai <args>` a person watches: stdout and stderr at a terminal, no colour, wide.
    /// Standard input is no terminal, so no question waits for an answer.
    fn watched(fx: &Installed, args: &[&str], cwd: &Path, env: &[(&str, &str)]) -> Terminal {
        let mut t = Terminal::new(&fx.exe)
            .args(args)
            .env("PATH", common::git::path_env())
            .env("HOME", &fx.home)
            .env("NO_COLOR", "1")
            .env("COLUMNS", "200")
            .cwd(cwd)
            .stdin_not_a_terminal();
        if !env.iter().any(|(k, _)| *k == "LC_ALL") {
            t = t.env("LC_ALL", "C");
        }
        for (k, v) in env {
            t = t.env(*k, *v);
        }
        t
    }

    fn assert_ends_with_notice(code: &str, case: &str, text: &str) {
        let lines: Vec<&str> = text.trim_end().lines().collect();
        assert_eq!(
            lines[lines.len().saturating_sub(4)..],
            notice(code),
            "{case}:\n{text}"
        );
    }

    /// AC-5: `--json`, a piped `moai update` and `MOAI_OUTPUT=quiet` carry no line of the
    /// notice; the same HOME at a terminal does, so the absence is not an empty claim.
    #[test]
    fn star_notice_is_only_on_the_terminal_screens() {
        let fx = installed();
        let seen = watched(&fx, &["update"], &fx.home, &[]).run();
        assert_eq!(seen.code, Some(0), "{}", seen.text);
        assert_ends_with_notice("en", "terminal", &seen.text);

        let mut outputs = Vec::new();
        for args in [&["update"][..], &["update", "--json"][..]] {
            let out = piped(&fx, args);
            outputs.push((
                format!("piped {args:?}"),
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                ),
            ));
        }
        let seen = watched(&fx, &["update", "--json"], &fx.home, &[]).run();
        assert_eq!(seen.code, Some(0), "--json at a terminal: {}", seen.text);
        outputs.push(("--json at a terminal".to_string(), seen.text));
        for (case, text) in outputs {
            // The envelope is there, so the run drew its answer.
            assert!(text.contains("\"ok\":true"), "{case}: {text}");
            for code in ["en", "ko", "ja", "zh"] {
                for line in &notice(code)[..3] {
                    assert!(!text.contains(line), "{case}: {line:?} in {text}");
                }
            }
        }
        // SPEC-20261210-tty-success-text D-3: `MOAI_OUTPUT=quiet` at a terminal prints no human
        // text at all, so there is no envelope to find and no notice line either.
        let quiet = watched(&fx, &["update"], &fx.home, &[("MOAI_OUTPUT", "quiet")]).run();
        assert_eq!(quiet.code, Some(0), "quiet at a terminal: {}", quiet.text);
        assert!(
            quiet.text.trim().is_empty(),
            "quiet at a terminal: {}",
            quiet.text
        );
    }

    /// REQ-4: `moai update --confirm` at a terminal, with no question before it, leaves a routing
    /// file the person wrote in place; the applied result does not name it, and the screen still
    /// shows no notice. Without that file the same run ends with the notice.
    #[test]
    fn star_notice_is_absent_after_a_confirm_that_left_a_conflict() {
        for conflict in [false, true] {
            let fx = fresh();
            let own = fx.home.join(".claude/rules/moai.md");
            if conflict {
                fs::create_dir_all(own.parent().unwrap()).unwrap();
                fs::write(&own, "my own routing rules\n").unwrap();
            }
            let preview = envelope(&piped(&fx, &["update", "--json"]));
            assert_eq!(
                preview["routing"]["hosts"][0]["section"]["action"] == "conflict",
                conflict,
                "fixture: {preview}"
            );
            let digest = preview["plan_digest"].as_str().unwrap().to_string();
            let seen = watched(&fx, &["update", "--confirm", &digest], &fx.home, &[]).run();
            assert_eq!(seen.code, Some(0), "{}", seen.text);
            if conflict {
                assert_eq!(
                    fs::read_to_string(&own).unwrap(),
                    "my own routing rules\n",
                    "fixture: the file was left in place"
                );
                assert!(!seen.text.contains(DOCS_URL), "{}", seen.text);
            } else {
                assert_ends_with_notice("en", "no conflict", &seen.text);
            }
        }
    }

    /// AC-8 (REQ-11): `MOAI_LANG`, the project's `user_chat`, the conversation language HOME
    /// records and the locale, the first that has a value.
    #[test]
    fn star_notice_language_comes_from_the_first_setting_that_has_a_value() {
        let fx = installed();
        let base = fx.home.parent().unwrap().to_path_buf();
        let plain = base.join("plain");
        fs::create_dir_all(&plain).unwrap();
        let project = base.join("proj");
        fs::create_dir_all(&project).unwrap();
        moai_cli::launcher_init::prepare(&project, "claude", false).unwrap();
        let profile = moai_cli::state_root::path(&project, "project.yaml");
        let user_chat = |code: &str| {
            let mut v: Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
            v["language"] = serde_json::json!({ "user_chat": code });
            fs::write(&profile, serde_json::to_vec(&v).unwrap()).unwrap();
        };
        user_chat("zh");

        let run = |case: &str, want: &str, cwd: &Path, env: &[(&str, &str)]| {
            let seen = watched(&fx, &["update"], cwd, env).run();
            assert_eq!(seen.code, Some(0), "{case}: {}", seen.text);
            assert_ends_with_notice(want, case, &seen.text);
        };
        // Nothing but the locale.
        run("locale C", "en", &plain, &[]);
        run("locale ko", "ko", &plain, &[("LC_ALL", "ko_KR.UTF-8")]);
        run(
            "LANG ja",
            "ja",
            &plain,
            &[("LC_ALL", ""), ("LANG", "ja_JP.UTF-8")],
        );
        // HOME's record comes before the locale.
        moai_cli::language::set_home(&fx.home, "ja").unwrap();
        // The recorded language changes the output style the update writes: apply it once, so
        // the screens below end "all up to date" again.
        settle(&fx);
        run("HOME", "ja", &plain, &[("LC_ALL", "ko_KR.UTF-8")]);
        // The project's profile comes before HOME's record.
        run("project", "zh", &project, &[("LC_ALL", "ko_KR.UTF-8")]);
        // MOAI_LANG comes before everything, an unsupported one as English.
        run("MOAI_LANG", "ko", &project, &[("MOAI_LANG", "ko")]);
        run(
            "MOAI_LANG region",
            "zh",
            &plain,
            &[("MOAI_LANG", "zh-Hant")],
        );
        run("MOAI_LANG other", "en", &project, &[("MOAI_LANG", "fr")]);
        // An empty value is no value.
        run("MOAI_LANG empty", "zh", &project, &[("MOAI_LANG", "")]);
    }
}
