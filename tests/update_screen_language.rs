//! SPEC-20261225-update-screen-language: the screens of `moai update` and of the model questions
//! are written in one resolved language (`MOAI_LANG`, the project's `language.user_chat`, the
//! conversation language of HOME, the locale; English otherwise), while errors, help, pipes and
//! `--json` stay English.
//!
//! The pipe bytes are pinned by `tests/update_piped_bytes_cli.rs` and the drawn screens by
//! `tests/update_tux_golden.rs`. Every binary run here uses a temporary HOME and a folder inside
//! it, never the repository, whose profile names a language of its own.

mod common;

use moai_cli::model_effort_questions::{access_question, BYPASS_WARNING};
use moai_cli::screen_text::{self as text, clear_run_lang, set_run_lang, Phrase, ScreenLang};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A temporary HOME with this build installed in it, and the runs a person makes there.
#[cfg(unix)]
mod terminal {
    use crate::common::{self, CleanEnv};
    use moai_cli::screen_text::{self as text, Phrase, ScreenLang};
    use std::fs;
    use std::io::{Read as _, Write as _};
    use std::os::unix::process::CommandExt as _;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::thread;
    use std::time::{Duration, Instant};
    use tempfile::TempDir;

    pub const TRANSLATED: [ScreenLang; 3] = [ScreenLang::Ko, ScreenLang::Ja, ScreenLang::Zh];

    /// How long the screen stays unchanged before its tail is read as a question.
    const QUIET: Duration = Duration::from_millis(400);
    /// The longest one run may take; a debug binary hashes itself, so this is generous.
    const RUN_LIMIT: Duration = Duration::from_secs(180);
    /// More answers than any run here asks for.
    const MAX_ANSWERS: usize = 30;

    pub enum Package {
        /// The skill and the agents of this repository.
        Repository,
        /// A package without the routing, language and style sources, so the update itself
        /// says which parts it skips.
        Bare,
    }

    pub struct World {
        _tmp: TempDir,
        pub home: PathBuf,
        exe: PathBuf,
    }

    /// What a person saw, what stdout carried when it was a pipe, and how the run ended.
    pub struct Ran {
        pub screen: String,
        pub stdout: String,
        pub code: Option<i32>,
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    impl World {
        /// The release layout in a HOME where no update has run yet and no participation
        /// question is asked.
        pub fn new(package: Package) -> World {
            let tmp = TempDir::new().unwrap();
            let home = fs::canonicalize(tmp.path()).unwrap().join("home");
            let state = moai_cli::home_root::path(&home);
            fs::create_dir_all(state.join("config")).unwrap();
            fs::write(
                state.join("config/participation.yaml"),
                b"{\"participation\":{\"enabled\":false,\"shown\":[]}}\n",
            )
            .unwrap();
            let version = state.join("versions/a");
            fs::create_dir_all(version.join("bin")).unwrap();
            fs::create_dir_all(version.join("agents")).unwrap();
            let exe = version.join("bin/moai-cli");
            common::copy_executable(Path::new(common::MOAI_BIN), &exe);
            fs::hard_link(&exe, version.join("bin/moai")).unwrap();
            let skill = version.join("skills/moai");
            match package {
                Package::Repository => {
                    let repo = super::repository();
                    copy_tree(&repo.join("skills/moai"), &skill);
                    copy_tree(&repo.join("agents"), &version.join("agents"));
                }
                Package::Bare => {
                    fs::create_dir_all(skill.join("workflows")).unwrap();
                    fs::create_dir_all(skill.join("references")).unwrap();
                    fs::write(
                        skill.join("SKILL.md"),
                        "---\nname: moai\ndescription: fixture package\n---\n# MoAI\nbody\n",
                    )
                    .unwrap();
                    fs::write(skill.join("workflows/update.md"), "# UPDATE\nv1\n").unwrap();
                    fs::write(skill.join("references/routes.json"), "{\"routes\":1}\n").unwrap();
                }
            }
            World {
                _tmp: tmp,
                home,
                exe,
            }
        }

        /// A project below HOME whose profile names `user_chat`.
        pub fn project(&self, user_chat: &str) -> PathBuf {
            let project = self.home.join("project");
            fs::create_dir_all(&project).unwrap();
            moai_cli::launcher_init::prepare(&project, "claude", false).unwrap();
            let profile = moai_cli::state_root::path(&project, "project.yaml");
            let mut value: serde_json::Value =
                serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
            value["language"] = serde_json::json!({ "user_chat": user_chat });
            fs::write(&profile, serde_json::to_vec(&value).unwrap()).unwrap();
            project
        }

        /// `moai <args>` in a Korean Claude Code session with stdin and stdout on a terminal
        /// and stderr a pipe, so a skipped question says its hint on the pipe.
        pub fn with_stderr_piped(&self, args: &[&str]) -> common::pty::Screen {
            common::pty::Terminal::new(&self.exe)
                .args(args)
                .cwd(&self.home)
                .env("PATH", common::git::path_env())
                .env("HOME", &self.home)
                .env("LC_ALL", "C")
                .env("TERM", "xterm-256color")
                .env("NO_COLOR", "1")
                .env("MOAI_AUTO_UPDATE", "0")
                .env("MOAI_LANG", "ko")
                .env("CLAUDECODE", "1")
                .stderr_not_a_terminal()
                .run()
        }

        fn command(&self, args: &[&str], cwd: &Path, env: &[(&str, &str)]) -> Command {
            let mut cmd = Command::new(&self.exe);
            cmd.args(args)
                .clean_env()
                .env("PATH", common::git::path_env())
                .env("HOME", &self.home)
                .env("LC_ALL", "C")
                .env("TERM", "xterm-256color")
                .env("NO_COLOR", "1")
                .env("COLUMNS", "4000")
                .env("MOAI_AUTO_UPDATE", "0")
                .envs(env.iter().copied())
                .current_dir(cwd);
            cmd
        }

        /// The run with every stream on a pipe.
        pub fn piped(&self, args: &[&str], cwd: &Path, env: &[(&str, &str)]) -> Output {
            common::pty::output_within(&mut self.command(args, cwd, env), None)
        }

        /// The run with stdin and stderr on a terminal, and stdout there too unless
        /// `stdout_piped`. Each time the screen rests on a question the next of `first` is
        /// typed; past those, Enter at a `: ` question and `y` at a `[y/N] ` one. Which
        /// question it is never decides the answer, so the run goes the same way in every
        /// language.
        pub fn answering(
            &self,
            args: &[&str],
            cwd: &Path,
            env: &[(&str, &str)],
            first: &[&str],
            stdout_piped: bool,
        ) -> Ran {
            let (master, slave) = common::pty::open_pty();
            let mut cmd = self.command(args, cwd, env);
            cmd.stdin(Stdio::from(slave.try_clone().unwrap()))
                .stderr(Stdio::from(slave.try_clone().unwrap()))
                .stdout(if stdout_piped {
                    Stdio::piped()
                } else {
                    Stdio::from(slave.try_clone().unwrap())
                })
                .process_group(0);
            let mut child = cmd.spawn().unwrap();
            // Our ends of the terminal's far side close, so the reader sees the run end.
            drop(cmd);
            drop(slave);
            let piped = child.stdout.take().map(|mut pipe| {
                thread::spawn(move || {
                    let mut bytes = Vec::new();
                    let _ = pipe.read_to_end(&mut bytes);
                    bytes
                })
            });
            let mut keys = fs::File::from(master);
            let mut reader = keys.try_clone().unwrap();
            let (tx, rx) = mpsc::channel::<Vec<u8>>();
            thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n @ 1..) = reader.read(&mut buf) {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            });
            let deadline = Instant::now() + RUN_LIMIT;
            let mut seen: Vec<u8> = Vec::new();
            let mut answered_at = 0;
            let mut answered = 0;
            loop {
                match rx.recv_timeout(QUIET) {
                    Ok(chunk) => seen.extend_from_slice(&chunk),
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {
                        if child.try_wait().unwrap().is_some() {
                            break;
                        }
                        let yes_or_no = seen.ends_with(b"] ");
                        // Japanese and Chinese may end a question with the full-width colon.
                        let asks = yes_or_no
                            || seen.ends_with(b": ")
                            || ["：", "： "]
                                .iter()
                                .any(|end| seen.ends_with(end.as_bytes()));
                        if asks && seen.len() > answered_at && answered < MAX_ANSWERS {
                            let default = if yes_or_no { "y\n" } else { "\n" };
                            let answer = first.get(answered).copied().unwrap_or(default);
                            keys.write_all(answer.as_bytes()).unwrap();
                            answered_at = seen.len();
                            answered += 1;
                        }
                    }
                }
                if Instant::now() > deadline {
                    // The group is the run's own: its id is the run's pid.
                    unsafe { libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL) };
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!(
                        "still running after {RUN_LIMIT:?}: {}",
                        String::from_utf8_lossy(&seen)
                    );
                }
            }
            let status = child.wait().unwrap();
            let stdout = piped.map(|t| t.join().unwrap()).unwrap_or_default();
            Ran {
                screen: String::from_utf8_lossy(&seen)
                    .replace("\r\n", "\n")
                    .replace('\u{a0}', " "),
                stdout: String::from_utf8_lossy(&stdout).into_owned(),
                code: status.code(),
            }
        }
    }

    /// The fixed parts of a sentence: what lies between its `{name}` places and line breaks.
    fn literals(sentence: &str) -> Vec<&str> {
        let mut out = Vec::new();
        for line in sentence.split('\n') {
            let mut rest = line;
            while let Some(open) = rest.find('{') {
                let Some(close) = rest[open..].find('}') else {
                    break;
                };
                out.push(&rest[..open]);
                rest = &rest[open + close + 1..];
            }
            out.push(rest);
        }
        out.into_iter()
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect()
    }

    /// `screen` carries `phrase` in `lang`.
    pub fn assert_says(screen: &str, phrase: Phrase, lang: ScreenLang) {
        for part in literals(phrase.in_lang(lang)) {
            assert!(
                screen.contains(part),
                "{}: {part:?} is not on the screen:\n{screen}",
                lang.code()
            );
        }
    }

    /// The row labels of skipped and notice entries as the result's part ids spell them. A label
    /// is one English word beside a tool name, too short for the sentence search below.
    const PART_ID_LABELS: [&str; 7] = [
        "agents claude",
        "routing claude",
        "language claude",
        "style claude",
        "folders claude",
        "hooks claude",
        "guard git",
    ];

    /// The names of the phrases whose English sentence, three words or more of it, is still on
    /// a screen drawn in `lang`, and the part id labels still on it.
    pub fn english_left(screen: &str, lang: ScreenLang) -> Vec<&'static str> {
        let translated: Vec<&str> = text::ALL.iter().map(|(_, p)| p.in_lang(lang)).collect();
        let translated = translated.join("\n");
        let mut left: Vec<&'static str> = PART_ID_LABELS
            .into_iter()
            .filter(|label| screen.contains(label))
            .collect();
        for (name, phrase) in text::ALL.iter() {
            for part in literals(phrase.en) {
                let words = part
                    .split_whitespace()
                    .filter(|w| w.chars().any(|c| c.is_ascii_alphabetic()))
                    .count();
                if words >= 3 && !translated.contains(part) && screen.contains(part) {
                    left.push(*name);
                }
            }
        }
        left
    }

    /// Whether `text` has a Hangul, kana, Han or full-width character.
    pub fn has_cjk(text: &str) -> bool {
        text.chars().any(|c| {
            matches!(c,
                '\u{1100}'..='\u{11ff}'
                | '\u{3000}'..='\u{30ff}'
                | '\u{3130}'..='\u{318f}'
                | '\u{4e00}'..='\u{9fff}'
                | '\u{ac00}'..='\u{d7a3}'
                | '\u{ff00}'..='\u{ffef}')
        })
    }
}

/// AC-1 (REQ-1): at a terminal the progress lines, the list, the questions, the save
/// confirmation, the result and the notice are in the resolved language; commands, model names
/// and addresses stay as they are.
#[cfg(unix)]
#[test]
fn every_screen_is_written_in_the_resolved_language() {
    use terminal::*;
    for lang in TRANSLATED {
        let world = World::new(Package::Repository);
        // Apply, the default at every model question, then save.
        let ran = world.answering(
            &["update"],
            &world.home,
            &[("MOAI_LANG", lang.code())],
            &[],
            false,
        );
        let screen = &ran.screen;
        for phrase in [
            text::MSG_UPDATE_CHECKING,
            text::MSG_UPDATE_PACKAGE,
            text::MSG_APPLY_UPDATE,
            text::DONE,
            text::Q_TOOLS,
            text::Q_HINT_MANY,
            text::Q_HINT_ONE,
            text::Q_ACCESS,
            text::Q_ACCESS_AUTO,
            text::PREVIEW_HEAD,
            text::PREVIEW_SAVE,
            text::MODEL_SAVED,
        ] {
            assert_says(screen, phrase, lang);
        }
        assert_eq!(
            english_left(screen, lang),
            Vec::<&str>::new(),
            "{}: untranslated:\n{screen}",
            lang.code()
        );
        for kept in ["`moai cc`", "claude-opus-5-5", "https://adk.mo.ai.kr"] {
            assert!(screen.contains(kept), "{}: {kept}:\n{screen}", lang.code());
        }
    }
}

/// AC-2 (REQ-2): an unsupported language is English from the first line to the last, also over a
/// supported one that ranks below it.
#[cfg(unix)]
#[test]
fn an_unsupported_language_is_english_from_start_to_end() {
    use terminal::*;
    // The control: the project's own language is heard when nothing ranks above it, so the
    // English of the next run comes from `MOAI_LANG`, not from a screen that never changes.
    let world = World::new(Package::Bare);
    let project = world.project("ko");
    let korean = world.answering(&["update"], &project, &[], &[], false);
    assert_says(&korean.screen, text::MSG_APPLY_UPDATE, ScreenLang::Ko);

    let world = World::new(Package::Bare);
    let project = world.project("ko");
    let over_project = world.answering(&["update"], &project, &[("MOAI_LANG", "fr")], &[], false);

    let world = World::new(Package::Bare);
    let locale = world.answering(
        &["update"],
        &world.home,
        &[("LC_ALL", "fr_FR.UTF-8")],
        &[],
        false,
    );

    for (case, ran) in [
        ("MOAI_LANG=fr over a ko project", over_project),
        ("LC_ALL=fr_FR.UTF-8", locale),
    ] {
        for phrase in [
            text::MSG_UPDATE_CHECKING,
            text::MSG_APPLY_UPDATE,
            text::Q_TOOLS,
            text::PREVIEW_SAVE,
            text::MODEL_SAVED,
        ] {
            assert_says(&ran.screen, phrase, ScreenLang::En);
        }
        assert!(!has_cjk(&ran.screen), "{case}:\n{}", ran.screen);
    }
}

/// AC-4 (REQ-4): with Korean screens the refusals of `update` and its help stay English.
#[cfg(unix)]
#[test]
fn errors_and_help_stay_english_under_moai_lang_ko() {
    use terminal::*;
    let world = World::new(Package::Bare);
    // The control: the same setting puts the question in Korean.
    let asked = world.answering(
        &["update"],
        &world.home,
        &[("MOAI_LANG", "ko")],
        &["n\n"],
        false,
    );
    assert_says(&asked.screen, text::MSG_APPLY_UPDATE, ScreenLang::Ko);

    // The progress lines before a refusal are screen lines, in the screen's language.
    let after_progress = |screen: &str| -> String {
        screen
            .lines()
            .filter(|l| !l.starts_with("→ ") && !l.starts_with("-> "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let zeros = format!("sha256:{}", "0".repeat(64));
    let cases: [(Vec<&str>, &str); 3] = [
        (
            vec!["update", "--confirm", &zeros],
            "stale or altered plan; re-preview required",
        ),
        (
            vec![
                "update",
                "--revert-switch",
                "20261225T000000Z",
                "--confirm",
                &zeros,
            ],
            "--revert-switch cannot be combined with a confirming flag; nothing changed",
        ),
        (vec!["update", "--help"], "--confirm-tidy"),
    ];
    for (args, words) in cases {
        let english = world.answering(&args, &world.home, &[("MOAI_LANG", "en")], &[], false);
        let korean = world.answering(&args, &world.home, &[("MOAI_LANG", "ko")], &[], false);
        let (english_text, korean_text) = (
            after_progress(&english.screen),
            after_progress(&korean.screen),
        );
        assert_eq!(korean_text, english_text, "{args:?}");
        assert_eq!(korean.code, english.code, "{args:?}");
        assert!(korean_text.contains(words), "{args:?}: {korean_text}");
        assert!(!has_cjk(&korean_text), "{args:?}: {korean_text}");
    }
}

/// REQ-3: a stream that is not a terminal keeps its bytes while the screen on the other stream
/// is Korean; the skipped-question hint on a piped stderr stays English.
#[cfg(unix)]
#[test]
fn a_piped_stderr_stays_english_beside_a_korean_screen() {
    use terminal::*;
    let world = World::new(Package::Bare);
    let ran = world.with_stderr_piped(&["update"]);
    assert!(has_cjk(&ran.text), "no Korean screen:\n{}", ran.text);
    assert!(ran.stderr.contains("skipped a question"), "{}", ran.stderr);
    assert!(!has_cjk(&ran.stderr), "{}", ran.stderr);
}

/// AC-5 (REQ-5): the permission question offers `auto` (the default) and `full` in four
/// languages, and each choice states the same risk.
#[test]
fn the_permission_question_says_the_same_risk_in_four_languages() {
    // The language, what auto mode blocks, that bypass blocks nothing, what the warning means.
    let cases: [(ScreenLang, [&str; 4], &str, &str); 4] = [
        (
            ScreenLang::En,
            [
                "curl|bash",
                "production deploys",
                "force pushes",
                "secret writes",
            ],
            "nothing blocks",
            "Isolated containers and VMs only",
        ),
        (
            ScreenLang::Ko,
            ["curl|bash", "프로덕션 배포", "강제 푸시", "비밀 값 쓰기"],
            "아무것도 막지 않",
            "격리된 컨테이너와 VM",
        ),
        (
            ScreenLang::Ja,
            [
                "curl|bash",
                "本番環境へのデプロイ",
                "強制プッシュ",
                "シークレットの書き込み",
            ],
            "ブロックされません",
            "隔離されたコンテナと VM",
        ),
        (
            ScreenLang::Zh,
            ["curl|bash", "生产环境部署", "强制推送", "写入密钥"],
            "没有任何拦截",
            "隔离的容器和虚拟机",
        ),
    ];
    for (lang, blocked, nothing_blocks, meaning) in cases {
        set_run_lang(lang);
        let question = access_question();
        clear_run_lang();
        let code = lang.code();
        let values: Vec<&str> = question.options.iter().map(|o| o.value.as_str()).collect();
        assert_eq!(values, ["auto", "full"], "{code}");
        assert_eq!(question.defaults, [0], "{code}");
        assert_eq!(question.prompt, text::Q_ACCESS.in_lang(lang), "{code}");
        let auto = &question.options[0].label;
        let full = &question.options[1].label;
        for risk in blocked {
            assert!(auto.contains(risk), "{code}: {risk:?} is not in {auto:?}");
        }
        for part in [nothing_blocks, BYPASS_WARNING, meaning] {
            assert!(full.contains(part), "{code}: {part:?} is not in {full:?}");
        }
    }
}

/// The files that draw the screens of the update and of the model questions.
const SCREEN_FILES: [&str; 8] = [
    "src/update_tux.rs",
    "src/update_tux/tidy.rs",
    "src/model_effort_questions.rs",
    "src/update_models.rs",
    "src/progress.rs",
    "src/key_prompt.rs",
    "src/agent_install.rs",
    "src/update.rs",
];

/// Words that are written the same in every language: commands and product names.
const NAMES: [&str; 10] = [
    "moai", "MoAI", "Claude", "Code", "GLM", "glm", "git", "Desktop", "JSON", "PATH",
];

/// The `{name}` places of a sentence.
fn places(sentence: &str) -> BTreeSet<&str> {
    sentence
        .split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .collect()
}

/// Whether nothing but places, symbols and [`NAMES`] stands in `sentence`.
fn only_names(sentence: &str) -> bool {
    let mut rest = sentence.to_string();
    for place in places(sentence) {
        rest = rest.replace(&format!("{{{place}}}"), " ");
    }
    rest.split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .all(|word| NAMES.contains(&word))
}

/// The tokens of Rust source with the line each starts on. Comments are left out, and every
/// string or character literal is one `"` token.
fn tokens(source: &str) -> Vec<(String, usize)> {
    let chars: Vec<char> = source.chars().collect();
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut i = 0;
    let mut line = 1;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let start = i;
        let at = line;
        if c.is_whitespace() {
            if c == '\n' {
                line += 1;
            }
            i += 1;
        } else if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if c.is_alphanumeric() || c == '_' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut quote = i;
            while chars.get(quote) == Some(&'#') {
                quote += 1;
            }
            if (word == "r" || word == "br") && chars.get(quote) == Some(&'"') {
                // A raw string ends at a quote followed by as many `#` as opened it.
                let hashes = quote - i;
                i = quote + 1;
                while i < chars.len() {
                    let closing = chars[i + 1..].iter().take(hashes).filter(|c| **c == '#');
                    if chars[i] == '"' && closing.count() == hashes {
                        i += 1 + hashes;
                        break;
                    }
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                out.push(("\"".into(), at));
            } else {
                out.push((word, at));
            }
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    i += 1;
                }
                if chars.get(i) == Some(&'\n') {
                    line += 1;
                }
                i += 1;
            }
            i += 1;
            out.push(("\"".into(), at));
        } else if c == '\'' {
            if next == Some('\\') {
                i += 3;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
                out.push(("\"".into(), at));
            } else if chars.get(i + 2) == Some(&'\'') {
                i += 3;
                out.push(("\"".into(), at));
            } else {
                // The tick of a lifetime.
                i += 1;
            }
        } else {
            let pair: String = [Some(c), next].into_iter().flatten().collect();
            if ["::", "=>", "==", "!=", "&&", "||", "->"].contains(&pair.as_str()) {
                out.push((pair, at));
                i += 2;
            } else {
                out.push((c.to_string(), at));
                i += 1;
            }
        }
    }
    out
}

/// `all` without the items under `#[cfg(test)]`.
fn without_tests(all: Vec<(String, usize)>) -> Vec<(String, usize)> {
    const ATTRIBUTE: [&str; 7] = ["#", "[", "cfg", "(", "test", ")", "]"];
    let mut out = Vec::new();
    let mut i = 0;
    while i < all.len() {
        let attribute = all.get(i..i + ATTRIBUTE.len());
        if !attribute.is_some_and(|a| a.iter().map(|t| t.0.as_str()).eq(ATTRIBUTE)) {
            out.push(all[i].clone());
            i += 1;
            continue;
        }
        i += ATTRIBUTE.len();
        // The item ends at its first `;`, or at the brace that closes its first `{`.
        let mut depth = 0usize;
        while i < all.len() {
            let token = all[i].0.as_str();
            i += 1;
            match token {
                "{" => depth += 1,
                "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                ";" if depth == 0 => break,
                _ => {}
            }
        }
    }
    out
}

/// Where `source`, outside its tests, branches on Korean alone or lets a `_` arm stand for a
/// screen language: the line and what stands there.
fn two_way_language_branches(source: &str) -> Vec<(usize, &'static str)> {
    let all = without_tests(tokens(source));
    let at = |i: usize| all.get(i).map_or("", |t| t.0.as_str());
    let screen_ko = |i: usize| at(i) == "ScreenLang" && at(i + 1) == "::" && at(i + 2) == "Ko";
    // The index of the bracket that closes the one at `open`.
    let close = |open: usize| {
        let mut depth = 0usize;
        for i in open..all.len() {
            match at(i) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return i;
                    }
                }
                _ => {}
            }
        }
        all.len()
    };
    let mut found = Vec::new();
    for (i, token) in all.iter().enumerate() {
        let line = token.1;
        if at(i) == "Lang" && at(i + 1) == "::" && at(i + 2) == "Ko" {
            found.push((line, "a `Lang::Ko` branch"));
        }
        if screen_ko(i) {
            let mut start = i;
            while start >= 2 && at(start - 1) == "::" {
                start -= 2;
            }
            let before = if start == 0 { "" } else { at(start - 1) };
            if ["==", "!=", "let"].contains(&before) || ["==", "!="].contains(&at(i + 3)) {
                found.push((line, "a comparison with `ScreenLang::Ko`"));
            }
        }
        let matches_call = at(i) == "matches" && at(i + 1) == "!" && at(i + 2) == "(";
        if matches_call && (i + 3..close(i + 2)).any(screen_ko) {
            found.push((line, "a `matches!` on `ScreenLang::Ko`"));
        }
        let before = if i == 0 { "" } else { at(i - 1) };
        let flag = at(i) == "ko"
            && (["if", "let", "mut", "!", "&&", "||"].contains(&before)
                || (at(i + 1) == ":" && at(i + 2) == "bool"));
        if at(i) == "korean" || flag {
            found.push((line, "a `ko`/`korean` flag"));
        }
        if at(i) != "match" {
            continue;
        }
        // The body opens at the first `{` outside the brackets of the matched value.
        let mut open = i + 1;
        let mut depth = 0usize;
        while open < all.len() && !(depth == 0 && at(open) == "{") {
            match at(open) {
                "(" | "[" => depth += 1,
                ")" | "]" => depth = depth.saturating_sub(1),
                _ => {}
            }
            open += 1;
        }
        let end = close(open);
        let mut depth = 0usize;
        let mut on_language = false;
        let mut wildcard = None;
        for arrow in open + 1..end {
            match at(arrow) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "=>" if depth == 0 => {
                    // The pattern of the arm: back to the arm before it.
                    let mut first = arrow;
                    let mut inner = 0usize;
                    while first > open + 1 {
                        match at(first - 1) {
                            "," | "{" | "}" if inner == 0 => break,
                            ")" | "]" => inner += 1,
                            "(" | "[" => inner = inner.saturating_sub(1),
                            _ => {}
                        }
                        first -= 1;
                    }
                    on_language |= (first..arrow)
                        .any(|p| ["Lang", "ScreenLang"].contains(&at(p)) && at(p + 1) == "::");
                    if at(first) == "_" && (first + 1 == arrow || at(first + 1) == "if") {
                        wildcard = Some(all[first].1);
                    }
                }
                _ => {}
            }
        }
        if let (true, Some(line)) = (on_language, wildcard) {
            found.push((line, "a `_` arm on a screen language"));
        }
    }
    found
}

/// AC-6 (REQ-10): every phrase of the screens has four languages with the same places, Japanese
/// and Chinese differ from English except for names, and no screen file picks between Korean and
/// the rest.
#[test]
fn every_screen_phrase_has_four_languages_and_no_two_way_branch() {
    let mut listed = BTreeSet::new();
    for (name, phrase) in text::ALL.iter() {
        assert!(listed.insert(*name), "{name} is listed twice");
        // Naming every field keeps this list complete when the type gains a language.
        let &Phrase { en, ko, ja, zh } = phrase;
        for (code, sentence) in [("en", en), ("ko", ko), ("ja", ja), ("zh", zh)] {
            assert!(!sentence.trim().is_empty(), "{name} {code} is empty");
            assert_eq!(places(sentence), places(en), "{name} {code}: {sentence:?}");
        }
        for (code, sentence) in [("ja", ja), ("zh", zh)] {
            assert!(
                sentence != en || only_names(en),
                "{name} {code} is the English sentence: {en:?}"
            );
        }
    }
    assert!(
        listed.contains("Q_ACCESS"),
        "the list of phrases is incomplete"
    );

    // The scan is checked both ways before it judges the screen files.
    let wrong = [
        "fn f(l: Lang) { if l == Lang::Ko {} }",
        "fn f(l: ScreenLang) { if l == crate::screen_text::ScreenLang::Ko {} }",
        "fn f(l: ScreenLang) -> bool { matches!(l, ScreenLang::Ko) }",
        "fn f(korean: bool) {}",
        "fn f() { let ko = true; }",
        "fn f(l: ScreenLang) { match l { ScreenLang::En => {} _ => {} } }",
        "fn f(l: Lang) -> u8 { match pick(l) { Lang::En => 0, _ => 1 } }",
    ];
    for source in wrong {
        assert!(!two_way_language_branches(source).is_empty(), "{source}");
    }
    let right = concat!(
        "// Lang::Ko in a comment\n",
        "fn f<'a>(s: ScreenLang, code: &'a str) {\n",
        "    let t = (\"Lang::Ko\", r#\"korean\"#, '{', p.ko);\n",
        "    match s { ScreenLang::En => 1, ScreenLang::Ko => 2, ScreenLang::Ja => 3, ScreenLang::Zh => 4 };\n",
        "    match code { \"ko\" => ScreenLang::Ko, _ => ScreenLang::En };\n",
        "}\n",
        "#[cfg(test)]\n",
        "mod tests { fn t() { let l = Lang::Ko; } }\n",
    );
    assert_eq!(two_way_language_branches(right), Vec::new());

    let mut found = Vec::new();
    for file in SCREEN_FILES {
        let source = std::fs::read_to_string(repository().join(file)).unwrap();
        for (line, what) in two_way_language_branches(&source) {
            found.push(format!("{file}:{line}: {what}"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Whether `word` stands in `text` on its own, not as the tail of a longer name.
fn names_it(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// AC-8 (REQ-11): the update page of each of the four locales says the language order, the
/// English fallback and what stays English, in one section and with the same headings.
#[test]
fn the_update_page_names_the_screen_language_in_four_locales() {
    // The locale's page, then its words for English, a pipe and an error. Each page is named in
    // full, so tools/repo_scans.json lists these four pages and no other documentation.
    let pages = [
        (
            "docs-site/src/content/docs/setup/update.md",
            ["English", "pipe", "error"],
        ),
        (
            "docs-site/src/content/docs/ko/setup/update.md",
            ["영어", "파이프", "오류"],
        ),
        (
            "docs-site/src/content/docs/ja/setup/update.md",
            ["英語", "パイプ", "エラー"],
        ),
        (
            "docs-site/src/content/docs/zh/setup/update.md",
            ["英语", "管道", "错误"],
        ),
    ];
    let names = [
        "MOAI_LANG",
        "language.user_chat",
        "LC_ALL",
        "LC_MESSAGES",
        "LANG",
        "--json",
        "--help",
    ];
    let mut shapes = Vec::new();
    for (page, words) in pages {
        let source = std::fs::read_to_string(repository().join(page)).unwrap();
        let section = source
            .split("\n## ")
            .skip(1)
            .find(|s| names.iter().all(|n| names_it(s, n)) && words.iter().all(|w| s.contains(w)))
            .unwrap_or_else(|| panic!("{page}: no section names {names:?} with {words:?}"));
        let first = |name: &str| section.find(name).unwrap();
        assert!(
            first("MOAI_LANG") < first("language.user_chat")
                && first("language.user_chat") < first("LC_ALL"),
            "{page}: the sources are named in the order they are read:\n{section}"
        );
        let headings: Vec<usize> = source
            .lines()
            .filter(|l| l.starts_with("##"))
            .map(|l| l.chars().take_while(|c| *c == '#').count())
            .collect();
        shapes.push((page, headings));
    }
    for (page, headings) in &shapes {
        assert_eq!(headings, &shapes[0].1, "{page}: the headings differ");
    }
}

/// AC-9 (REQ-8): `moai config models --ask` asks in the resolved language; its JSON is English.
#[cfg(unix)]
#[test]
fn config_models_ask_speaks_the_resolved_language() {
    use terminal::*;
    for lang in TRANSLATED {
        let world = World::new(Package::Bare);
        // Claude Code is installed, so the permission question is asked.
        std::fs::create_dir_all(world.home.join(".claude")).unwrap();
        // GLM alone at the tool pick, so the key is asked for.
        let ran = world.answering(
            &["config", "models", "--ask"],
            &world.home,
            &[("MOAI_LANG", lang.code())],
            &["2\n"],
            true,
        );
        let screen = &ran.screen;
        for phrase in [
            text::Q_TOOLS,
            text::Q_HINT_MANY,
            text::Q_MODEL,
            text::Q_EFFORT,
            text::Q_HINT_ONE,
            text::KEY_NEEDED,
            text::KEY_SHARED_NEW,
            text::KEY_NONE_ENTERED,
            text::Q_ACCESS,
            text::Q_ACCESS_AUTO,
            text::ALIAS_PIN,
            text::PREVIEW_HEAD,
            text::PREVIEW_SAVE,
        ] {
            assert_says(screen, phrase, lang);
        }
        let hidden = text::KEY_PROMPT.fill(lang, &[("provider", "glm")]);
        assert!(screen.contains(&hidden), "{}:\n{screen}", lang.code());
        assert_eq!(
            english_left(screen, lang),
            Vec::<&str>::new(),
            "{}: untranslated:\n{screen}",
            lang.code()
        );
        let answer: serde_json::Value = serde_json::from_str(ran.stdout.trim())
            .unwrap_or_else(|e| panic!("{e}: {:?}\n{screen}", ran.stdout));
        assert_eq!(answer["result"]["state"], "applied", "{answer}");
        assert!(!has_cjk(&ran.stdout), "{}", ran.stdout);
    }
}

/// AC-10 (REQ-6, REQ-7): the state sentences the update writes are translated on the screens;
/// a failure sentence and an unknown one stay as they are, and the JSON stays English.
#[cfg(unix)]
#[test]
fn state_sentences_are_translated_and_failures_stay_verbatim() {
    use moai_cli::screen_text::{notice_reason, state_sentence};
    use moai_cli::ui::Painter;
    use moai_cli::ui_text::Lang;
    use moai_cli::update_tux::{question, View};
    use serde_json::{json, Value};
    use terminal::*;

    let world = World::new(Package::Bare);
    // A git project without hooks whose settings name another output style.
    let project = world.home.join("project");
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    std::fs::write(
        project.join(".claude/settings.json"),
        "{\"outputStyle\":\"Explanatory\"}\n",
    )
    .unwrap();
    common::git::git_ok(&project, &["init", "-q"]);

    let envelope = |args: &[&str], code: &str| -> Value {
        let out = world.piped(args, &project, &[("MOAI_LANG", code)]);
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "{e}: {}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    };
    let english = envelope(&["update", "--json"], "en")["result"].clone();
    let korean = envelope(&["update", "--json"], "ko")["result"].clone();
    for key in ["skipped", "notices"] {
        assert_eq!(korean[key], english[key], "the JSON stays English: {key}");
    }
    assert_eq!(korean["hooks"]["skipped"], english["hooks"]["skipped"]);
    let zeros = format!("sha256:{}", "0".repeat(64));
    let refused = envelope(&["update", "--confirm", &zeros, "--json"], "ko");
    let failure = refused["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("no failure sentence: {refused}"))
        .to_string();
    let unknown = "a sentence this build has never written";

    // The sentences the screens must carry translated, as the product wrote them.
    let skipped: Vec<String> = english["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["reason"].as_str().unwrap().to_string())
        .collect();
    let notices = english["notices"].as_array().unwrap().clone();
    let hooks = english["hooks"]["skipped"][0]["reason"]
        .as_str()
        .unwrap_or_else(|| panic!("no hook skip: {english}"))
        .to_string();
    assert!(
        skipped.iter().any(|r| r.starts_with("the package has no ")),
        "{skipped:?}"
    );
    for part in ["folders", "style"] {
        assert!(notices.iter().any(|n| n["part"] == part), "{notices:?}");
    }

    let view = View {
        painter: Painter {
            color: false,
            unicode: true,
            lang: Lang::En,
        },
        width: 4000,
        // No path of the run starts here, so none is folded on the screen.
        home: "/nowhere".into(),
        project: None,
    };
    for lang in TRANSLATED {
        let code = lang.code();
        let mut drawn = english.clone();
        drawn["skipped"]
            .as_array_mut()
            .unwrap()
            .push(json!({"part": "agents", "host": "claude", "reason": failure}));
        drawn["notices"]
            .as_array_mut()
            .unwrap()
            .push(json!({"part": "guard", "host": "git", "reason": unknown}));
        let before = drawn.clone();
        set_run_lang(lang);
        let screen = question(&drawn, &view).replace('\u{a0}', " ");
        clear_run_lang();
        assert_eq!(drawn, before, "drawing leaves the result as it was");

        let translations = skipped
            .iter()
            .map(|r| (r.clone(), state_sentence(r, lang)))
            .chain(notices.iter().map(|n| {
                (
                    n["reason"].as_str().unwrap().to_string(),
                    notice_reason(n, lang),
                )
            }));
        for (written, translated) in translations {
            assert_ne!(translated, written, "{code}: not recognised");
            assert!(
                screen.contains(&translated),
                "{code}: {translated:?}\n{screen}"
            );
            assert!(!screen.contains(&written), "{code}: {written:?}\n{screen}");
        }
        assert!(
            screen.contains(text::NO_HOOK_SET.in_lang(lang))
                || screen.contains(&state_sentence(&hooks, lang)),
            "{code}: the hook skip\n{screen}"
        );
        assert!(!screen.contains(&hooks), "{code}: {hooks:?}\n{screen}");
        // Only the label in front of an unrecognised sentence is translated.
        for kept in [
            format!("{}: {failure}", text::SKIPPED.in_lang(lang)),
            format!("{}: {unknown}", text::NOTICE.in_lang(lang)),
        ] {
            assert!(screen.contains(&kept), "{code}: {kept:?}\n{screen}");
        }
    }
}
