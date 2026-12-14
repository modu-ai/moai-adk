//! User improvement participation (SPEC-20261208-improvement-participation).
//!
//! One recorded answer in the HOME state folder, and, for a participating user at a terminal,
//! a masked issue draft after a panic. Nothing leaves the machine unless that user reads the
//! whole draft and answers yes; the issue is then made with the user's own `gh`. Every other
//! run (a pipe, CI, an agent session, `--json`, a hook) keeps today's output, files and exit
//! code: the panic is carried on unchanged.
//!
//! The masking is a conservative shape filter, not a secret detector. The question that shows
//! the whole draft is the last guard.

pub mod facts;

use serde_json::{json, Value};
use std::{
    cell::RefCell,
    fs,
    io::{BufRead, ErrorKind, IsTerminal, Read, Write},
    panic,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

/// The recorded answer, below the HOME state folder. The content is the JSON subset of YAML.
pub const HOME_FILE: [&str; 2] = ["config", "participation.yaml"];
/// A larger file is read as broken.
const FILE_LIMIT: u64 = 64 * 1024;
/// The failures already shown that are remembered; far above what one machine meets.
const SHOWN_CAP: usize = 1000;
/// Where an issue goes; the host is named so `gh` cannot be pointed elsewhere.
pub const REPOSITORY: &str = "github.com/modu-ai/moai-adk";
pub const NEW_ISSUE: &str = "https://github.com/modu-ai/moai-adk/issues/new";
/// The longest error line of a draft, in characters.
const ERROR_LIMIT: usize = 300;
/// How long one `gh` run may take.
const GH_LIMIT: Duration = Duration::from_secs(30);
/// Backtick spans of the standard library's own panic messages; every other span is a value.
const KEPT_CODE: [&str; 9] = [
    "Result::unwrap()",
    "Option::unwrap()",
    "Result::expect()",
    "Err",
    "Ok",
    "None",
    "Some",
    "left == right",
    "left != right",
];

// --- the recorded answer -------------------------------------------------------------------

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub enabled: bool,
    /// Fingerprints of the failures already shown.
    pub shown: Vec<String>,
}

fn state_file(home: &Path) -> PathBuf {
    crate::home_root::path(home)
        .join(HOME_FILE[0])
        .join(HOME_FILE[1])
}

fn record_bytes(record: &Record) -> Vec<u8> {
    let value =
        json!({"participation": {"enabled": record.enabled, "shown": record.shown.as_slice()}});
    format!("{value}\n").into_bytes()
}

fn parse(bytes: &[u8]) -> Option<Record> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let object = value.get("participation")?;
    let enabled = object.get("enabled")?.as_bool()?;
    let shown = match object.get("shown") {
        None => Vec::new(),
        Some(list) => list
            .as_array()?
            .iter()
            .map(|v| v.as_str().map(str::to_string))
            .collect::<Option<_>>()?,
    };
    Some(Record { enabled, shown })
}

/// The record and the bytes it came from: `Ok(None)` when there is none, `Err` when the folder
/// or the file is a link, of the wrong type, too large or not readable as a record. Reads only.
fn read_with_bytes(home: &Path) -> Result<Option<(Record, Vec<u8>)>, String> {
    let refused = |why: &str| Err(format!("participation refused: {why}"));
    let file = state_file(home);
    let config = file.parent().expect("the record has a folder");
    match fs::symlink_metadata(config) {
        Ok(m) if m.file_type().is_dir() => {}
        Ok(_) => return refused("config is a link or not a folder"),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return refused("config cannot be read"),
    }
    match fs::symlink_metadata(&file) {
        Ok(m) if m.file_type().is_file() && m.len() <= FILE_LIMIT => {}
        Ok(_) => return refused("participation.yaml is a link, not a file or too large"),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return refused("participation.yaml cannot be read"),
    }
    let Ok(bytes) = fs::read(&file) else {
        return refused("participation.yaml cannot be read");
    };
    match parse(&bytes) {
        Some(record) => Ok(Some((record, bytes))),
        None => refused("participation.yaml cannot be parsed"),
    }
}

pub fn read(home: &Path) -> Result<Option<Record>, String> {
    Ok(read_with_bytes(home)?.map(|(record, _)| record))
}

fn word(enabled: bool) -> &'static str {
    if enabled {
        "on"
    } else {
        "off"
    }
}

fn report(home: &Path, recorded: Option<bool>, written: bool, reason: Option<&str>) -> Value {
    json!({
        "path": state_file(home).display().to_string(),
        "recorded": recorded.map(word),
        "written": written,
        "reason": reason,
    })
}

/// `moai participation`: the recorded answer, writing nothing.
pub fn status(home: &Path) -> Value {
    match read(home) {
        Ok(record) => report(home, record.map(|r| r.enabled), false, None),
        Err(_) => report(home, None, false, Some("unreadable")),
    }
}

/// `moai participation on|off`, under the write rules of `language-set --home`: the HOME state
/// folder is never created, only `config/` is, and a link or a wrong type is refused before any
/// write. `if_absent` is the installer's mode: a recorded answer stays.
pub fn set(home: &Path, enabled: bool, if_absent: bool) -> Result<Value, String> {
    crate::home_write::check(home)?;
    let root = crate::home_root::path(home);
    match fs::metadata(&root) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return Err("participation refused: the HOME state folder is not a folder".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(report(home, None, false, Some("no_home_state")))
        }
        Err(_) => return Err("participation refused: the HOME state folder cannot be read".into()),
    }
    let file = state_file(home);
    match read_with_bytes(home)? {
        Some((record, _)) if if_absent => {
            Ok(report(home, Some(record.enabled), false, Some("exists")))
        }
        Some((mut record, before)) => {
            record.enabled = enabled;
            crate::apply::publish_replace(&file, Some(&before), &record_bytes(&record))?;
            Ok(report(home, Some(enabled), true, Some("replaced")))
        }
        None => {
            let config = file.parent().expect("the record has a folder");
            if let Err(e) = fs::create_dir(config) {
                if e.kind() != ErrorKind::AlreadyExists {
                    return Err("participation refused: config folder create failed".into());
                }
            }
            let record = Record {
                enabled,
                shown: Vec::new(),
            };
            crate::apply::publish_exclusive(&file, &record_bytes(&record))?;
            Ok(report(home, Some(enabled), true, None))
        }
    }
}

/// Remembers one shown failure; only a record that is already there is changed.
fn record_shown(home: &Path, fingerprint: &str) -> Result<(), String> {
    crate::home_write::check(home)?;
    let Some((mut record, before)) = read_with_bytes(home)? else {
        return Ok(());
    };
    record.shown.push(fingerprint.to_string());
    let over = record.shown.len().saturating_sub(SHOWN_CAP);
    record.shown.drain(..over);
    crate::apply::publish_replace(&state_file(home), Some(&before), &record_bytes(&record))
}

// --- questions -----------------------------------------------------------------------------

/// What the participation question records: `None` (nothing) at the end of input; yes for an
/// empty line, `y` or `yes` in any case; no for every other line.
pub fn consent_answer(line: Option<&str>) -> Option<bool> {
    line.map(|l| l.trim().is_empty() || send_answer(Some(l)))
}

/// Only `y` or `yes` sends.
pub fn send_answer(line: Option<&str>) -> bool {
    line.is_some_and(|l| {
        let l = l.trim();
        l.eq_ignore_ascii_case("y") || l.eq_ignore_ascii_case("yes")
    })
}

fn read_answer(input: &mut dyn BufRead) -> Option<String> {
    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(line),
    }
}

/// The language of the questions: the first of `values` that is set, read by its primary part;
/// Korean, Japanese and Chinese have their own text, every other language gets English.
pub fn language_of(values: [Option<&str>; 3]) -> &'static str {
    let first = values
        .into_iter()
        .flatten()
        .find(|v| !v.trim().is_empty())
        .unwrap_or("");
    match first.split(['-', '_', '.']).next().unwrap_or("") {
        "ko" => "ko",
        "ja" => "ja",
        "zh" => "zh",
        _ => "en",
    }
}

/// `MOAI_LANG`, the conversation language recorded in HOME, then the locale.
pub fn this_language(home: &Path) -> &'static str {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let moai = var("MOAI_LANG");
    let recorded = crate::language::home_conversation(home);
    let locale = var("LC_ALL")
        .or_else(|| var("LC_MESSAGES"))
        .or_else(|| var("LANG"));
    language_of([moai.as_deref(), recorded.as_deref(), locale.as_deref()])
}

pub fn consent_question(lang: &str) -> &'static str {
    match lang {
        "ko" => "사용자 개선 참여에 동의할까요?\nmoai 안에서 오류가 나면 가린 이슈 초안을 보여 드리고, 보낼지 그때마다 다시 물어요.\n지금은 아무것도 보내지 않고, `moai participation off`로 언제든 끌 수 있어요. [Y/n] ",
        "ja" => "ユーザー改善プログラムに参加しますか？\nmoai の内部でエラーが起きると、伏せ字にした Issue の下書きを表示し、送るかどうかをその都度たずねます。\n今は何も送信しません。`moai participation off` でいつでもやめられます。 [Y/n] ",
        "zh" => "是否参与用户改进计划？\n当 moai 内部出错时，会显示隐去敏感内容的 Issue 草稿，并且每次发送前都会再问您。\n现在不会发送任何内容，随时可用 `moai participation off` 关闭。 [Y/n] ",
        _ => "Take part in improving MoAI?\nWhen moai fails inside, it shows you a masked issue draft and asks each time before sending it.\nNothing is sent now, and `moai participation off` turns this off. [Y/n] ",
    }
}

/// Whether the question would be asked: no answer is recorded and the HOME state folder is there
/// to hold one.
pub fn consent_wanted(home: &Path) -> bool {
    matches!(read(home), Ok(None)) && crate::home_root::path(home).is_dir()
}

/// Asks the participation question once: only when no answer is recorded, and records nothing at
/// the end of input. The caller has checked that the run is interactive.
pub fn ask_consent(home: &Path, lang: &str, input: &mut dyn BufRead, out: &mut dyn Write) {
    if !consent_wanted(home) {
        return;
    }
    let _ = write!(out, "{}", consent_question(lang));
    let _ = out.flush();
    match consent_answer(read_answer(input).as_deref()) {
        Some(enabled) => {
            if set(home, enabled, true).is_err() {
                let _ = writeln!(out, "participation: the answer could not be recorded");
            }
        }
        None => {
            let _ = writeln!(out);
        }
    }
}

struct Words {
    intro: &'static str,
    ask: &'static str,
    manual: &'static str,
    unsafe_draft: &'static str,
    sent: &'static str,
    not_sent: &'static str,
    failed: &'static str,
}

fn words(lang: &str) -> Words {
    match lang {
        "ko" => Words {
            intro: "moai 안에서 오류가 났어요. 아래는 가린 이슈 초안이에요.",
            ask: "이 내용을 공개 저장소 github.com/modu-ai/moai-adk에 당신의 GitHub 계정으로 올려요. 보낼까요?",
            manual: "gh가 없거나 로그인하지 않았어요. 올리려면 직접 열어 주세요:",
            unsafe_draft: "초안에서 가리지 못한 값이 보여서 보여 드리지 않아요. 알려 주려면 직접 열어 주세요:",
            sent: "올렸어요:",
            not_sent: "보내지 않았어요.",
            failed: "이슈가 만들어지지 않았을 수 있어요. 직접 확인해 주세요:",
        },
        "ja" => Words {
            intro: "moai の内部でエラーが起きました。以下は伏せ字にした Issue の下書きです。",
            ask: "この内容を公開リポジトリ github.com/modu-ai/moai-adk にあなたの GitHub アカウントで投稿します。送信しますか？",
            manual: "gh がないか、ログインしていません。投稿する場合はこちらを開いてください:",
            unsafe_draft: "下書きに伏せきれない値があるため表示しません。報告する場合はこちらを開いてください:",
            sent: "投稿しました:",
            not_sent: "送信しませんでした。",
            failed: "Issue は作成されていない可能性があります。こちらで確認してください:",
        },
        "zh" => Words {
            intro: "moai 内部出错了。下面是隐去敏感内容的 Issue 草稿。",
            ask: "以上内容将以您的 GitHub 账号发布到公开仓库 github.com/modu-ai/moai-adk。要发送吗？",
            manual: "没有 gh 或尚未登录。如需提交，请自行打开:",
            unsafe_draft: "草稿中仍有无法隐去的内容，因此不显示。如需报告，请自行打开:",
            sent: "已提交:",
            not_sent: "未发送。",
            failed: "Issue 可能没有创建成功，请自行确认:",
        },
        _ => Words {
            intro: "moai failed inside. This is the masked issue draft.",
            ask: "This will be posted to the public repository github.com/modu-ai/moai-adk under your GitHub account. Send it?",
            manual: "gh is missing or signed out. To report it, open:",
            unsafe_draft: "The draft still holds a value that could not be masked, so it is not shown. To report it, open:",
            sent: "Sent:",
            not_sent: "Not sent.",
            failed: "The issue may not have been created. Please check:",
        },
    }
}

// --- the draft -----------------------------------------------------------------------------

/// The subcommand names of the command line, as the command tree spells them. A word that is no
/// subcommand is never taken, so no argument or option value can appear.
pub fn command_names(root: &clap::Command, args: &[String]) -> String {
    let mut command = root;
    let mut names = Vec::new();
    for arg in args.iter().skip(1).take_while(|a| *a != "--") {
        if let Some(sub) = command.find_subcommand(arg) {
            names.push(sub.get_name().to_string());
            command = sub;
        }
    }
    names.join(" ")
}

/// A source location relative to its crate or to the Rust library, never absolute.
pub fn location(file: &str, line: u32) -> String {
    let file = file.replace('\\', "/");
    let absolute = file.starts_with('/') || file.get(1..2) == Some(":");
    let relative = if !absolute {
        file.as_str()
    } else if let Some((_, rest)) = file.split_once("/registry/src/") {
        rest.split_once('/').map_or(rest, |(_, path)| path)
    } else if let Some((_, rest)) = file.split_once("/git/checkouts/") {
        rest
    } else if let Some(at) = file.rfind("/library/") {
        &file[at + 1..]
    } else {
        file.rsplit('/').next().unwrap_or("")
    };
    format!("{relative}:{line}")
}

/// Replaces quoted spans. A single quote opens a span only where no letter comes before it, so
/// an apostrophe stays.
fn mask_quoted(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let opens = match c {
            '"' | '`' => true,
            '\'' => i == 0 || !chars[i - 1].is_alphanumeric(),
            _ => false,
        };
        if !opens {
            out.push(c);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() {
            if c == '"' && chars[j] == '\\' {
                j += 2;
                continue;
            }
            if chars[j] == c && (c != '\'' || chars.get(j + 1).is_none_or(|n| !n.is_alphanumeric()))
            {
                break;
            }
            j += 1;
        }
        let closed = j < chars.len();
        let inner: String = chars[i + 1..j.min(chars.len())].iter().collect();
        if c == '`' && closed && KEPT_CODE.contains(&inner.as_str()) {
            out.push('`');
            out.push_str(&inner);
            out.push('`');
        } else {
            out.push_str("<value>");
        }
        i = j + 1;
    }
    out
}

/// Replaces each name, ignoring ASCII case. A name shorter than five bytes is replaced only
/// where no letter or digit touches it.
fn mask_names(line: &str, names: &[String]) -> String {
    let mut sorted: Vec<&String> = names.iter().filter(|n| n.len() >= 2).collect();
    sorted.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut out = line.to_string();
    for name in sorted {
        let needle = name.to_ascii_lowercase();
        let mut from = 0;
        while let Some(found) = out[from..].to_ascii_lowercase().find(&needle) {
            let (start, end) = (from + found, from + found + needle.len());
            let touches = out[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
                || out[end..].chars().next().is_some_and(char::is_alphanumeric);
            if needle.len() < 5 && touches {
                from = end;
                continue;
            }
            out.replace_range(start..end, "<name>");
            from = start + "<name>".len();
        }
    }
    out
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(key, value)| {
        let key = key.trim_start_matches('-');
        !value.is_empty()
            && !value.starts_with('=')
            && key.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    })
}

/// A label such as `token:` whose next word is its value.
fn names_a_secret(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    lower == "bearer"
        || lower.strip_suffix(':').is_some_and(|label| {
            [
                "password",
                "passwd",
                "token",
                "secret",
                "key",
                "authorization",
            ]
            .iter()
            .any(|l| label.ends_with(l))
        })
}

/// Replaces the words that are paths, addresses, environment values or secret shapes. A path
/// takes the rest of the line with it, because a folder name may hold spaces, unless
/// punctuation shows where it ended.
fn mask_words(line: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut after_label = false;
    for word in line.split_whitespace() {
        let core = word.trim_matches(|c| "()[]{},.;:!?".contains(c));
        let labelled = std::mem::replace(&mut after_label, names_a_secret(word));
        if word.contains(['/', '\\']) || core.starts_with('~') {
            out.push("<path>".into());
            match word.chars().next_back() {
                Some(c) if ":,;)]".contains(c) => {
                    out.last_mut().expect("just pushed").push(c);
                    continue;
                }
                _ => break,
            }
        }
        let secret = labelled
            || crate::redact::contains_secret_shape(word)
            || crate::redact::redact_outgoing(word).1 > 0;
        out.push(if secret {
            "[redacted]".into()
        } else if core.contains('@') {
            "<email>".into()
        } else if is_assignment(core)
            || core.starts_with('$')
            || (core.len() > 2 && core.starts_with('%') && core.ends_with('%'))
        {
            "<env>".into()
        } else {
            word.to_string()
        });
    }
    out.join(" ")
}

/// The error line of a draft: the first line of `message` with environment values, quoted
/// values, names, paths, addresses and secret shapes replaced, cut at [`ERROR_LIMIT`].
pub fn mask(message: &str, env_values: &[String], names: &[String]) -> String {
    let mut line: String = message
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut values: Vec<&String> = env_values.iter().filter(|v| v.len() >= 4).collect();
    values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    for value in values {
        line = line.replace(value.as_str(), "<env>");
    }
    mask_words(&mask_names(&mask_quoted(&line), names))
        .chars()
        .take(ERROR_LIMIT)
        .collect()
}

/// The names of the user, the HOME folder, the current folder and the project folders above it.
fn local_names(home: &Path, cwd: Option<&Path>) -> Vec<String> {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let mut names: Vec<String> = ["USER", "USERNAME", "LOGNAME"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .collect();
    names.extend(name(home));
    if let Some(cwd) = cwd {
        names.extend(name(cwd));
        names.extend(
            cwd.ancestors()
                .take_while(|a| *a != home)
                .filter(|a| a.join(".git").exists() || a.join(".moai").exists())
                .filter_map(name),
        );
    }
    names.retain(|n| !n.is_empty());
    names
}

pub struct Draft {
    pub title: String,
    pub body: String,
    pub fingerprint: String,
}

pub fn draft(command: &str, location: &str, error: &str) -> Draft {
    let spaced = if command.is_empty() {
        String::new()
    } else {
        format!(" {command}")
    };
    let title = format!("moai{spaced}: panic at {location}");
    let body = format!("Command: {command}\nLocation: {location}\nError: {error}\n");
    let fingerprint = crate::digest(format!("{command}\n{location}\n{error}").as_bytes());
    Draft {
        title,
        body,
        fingerprint,
    }
}

/// Puts the environment block above the failure's lines, with one blank line between.
fn add_block(draft: &mut Draft, block: &str) {
    draft.body = format!("{block}\n{}", draft.body);
}

/// Whether `text` holds a secret shape or the HOME path.
fn holds_sensitive(text: &str, home: Option<&Path>) -> bool {
    let home = home.map(Path::to_string_lossy).unwrap_or_default();
    crate::redact::redact_outgoing(text).1 > 0 || (home.len() > 1 && text.contains(home.as_ref()))
}

/// Whether the finished draft still holds a secret shape or the HOME path.
fn still_sensitive(draft: &Draft, home: &Path) -> bool {
    holds_sensitive(&format!("{}\n{}", draft.title, draft.body), Some(home))
}

/// `block` when it holds nothing a draft may not hold either; the reason quotes none of it.
pub fn checked_block(block: String, home: Option<&Path>) -> Result<String, String> {
    if holds_sensitive(&block, home) {
        return Err(
            "doctor: the environment block holds a secret shape or the HOME path, so it is not printed"
                .into(),
        );
    }
    Ok(block)
}

/// What `moai doctor --issue-info` prints: the block a draft made here would hold, from the same
/// renderer (SPEC-20261213-issue-environment-block REQ-10, REQ-13). Writes no file.
pub fn issue_info(home: Option<&Path>, cwd: &Path) -> Result<String, String> {
    checked_block(facts::render(&facts::gather(home, Some(cwd))), home)
}

// --- gh --------------------------------------------------------------------------------

/// Runs `gh` with `input` on its stdin, without `GH_REPO` or `GH_HOST`, within `limit`.
/// `Some(stdout)` on success only.
fn gh(args: &[&str], input: Option<&str>, limit: Duration) -> Option<String> {
    let mut child = Command::new("gh")
        .args(args)
        .env_remove("GH_REPO")
        .env_remove("GH_HOST")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
        let text = text.to_string();
        std::thread::spawn(move || {
            let _ = pipe.write_all(text.as_bytes());
        });
    }
    let (tx, rx) = mpsc::channel();
    if let Some(mut pipe) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut out = String::new();
            let _ = pipe.read_to_string(&mut out);
            let _ = tx.send(out);
        });
    }
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                return Some(rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default());
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

/// The limit of the one `gh issue create`; a debug build lets a test shorten it.
fn create_limit() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("MOAI_TEST_GH_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    GH_LIMIT
}

// --- the run and the panic -----------------------------------------------------------------

/// The facts that decide whether a run is a person's.
pub struct Run {
    pub stdin_terminal: bool,
    pub stderr_terminal: bool,
    /// `CI`, `CLAUDECODE` or `CLAUDE_CODE_CHILD_SESSION` is set and not empty.
    pub agent_or_ci: bool,
    pub json: bool,
    pub quiet: bool,
    pub hook: bool,
}

impl Run {
    pub fn of_this_process(args: &[String], hook: bool) -> Run {
        let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty());
        Run {
            stdin_terminal: std::io::stdin().is_terminal(),
            stderr_terminal: std::io::stderr().is_terminal(),
            agent_or_ci: ["CI", "CLAUDECODE", "CLAUDE_CODE_CHILD_SESSION"]
                .iter()
                .any(|n| set(n)),
            json: args
                .iter()
                .skip(1)
                .any(|a| a == "--json" || a.starts_with("--json=")),
            quiet: crate::ui_summary::output_mode(std::env::var_os("MOAI_OUTPUT").as_deref())
                == crate::ui_summary::OutputMode::Quiet,
            hook,
        }
    }

    pub fn interactive(&self) -> bool {
        self.stdin_terminal
            && self.stderr_terminal
            && !self.agent_or_ci
            && !self.json
            && !self.quiet
            && !self.hook
    }
}

/// What the panic hook saw.
pub struct Seen {
    message: String,
    file: String,
    line: u32,
}

thread_local! {
    static SEEN: RefCell<Option<Seen>> = const { RefCell::new(None) };
}

/// A debug build panics with the text of the file `MOAI_TEST_PANIC` names; a release build has
/// no such switch.
fn test_panic() {
    #[cfg(debug_assertions)]
    if let Some(file) = std::env::var_os("MOAI_TEST_PANIC") {
        let text = fs::read_to_string(file).unwrap_or_default();
        panic!("{text}");
    }
}

/// Runs the program. A panic that reaches here prints as it does today, is offered to
/// `on_panic`, and then goes on unchanged, so the exit code stays the panic's own.
pub fn guard<T>(run: impl FnOnce() -> T, on_panic: impl FnOnce(&Seen)) -> T {
    let today = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        if let Some(at) = info.location() {
            let seen = Seen {
                message,
                file: at.file().to_string(),
                line: at.line(),
            };
            let _ = SEEN.try_with(|s| s.borrow_mut().replace(seen));
        }
        today(info);
    }));
    match panic::catch_unwind(panic::AssertUnwindSafe(|| {
        test_panic();
        run()
    })) {
        Ok(value) => value,
        Err(payload) => {
            if let Some(seen) = SEEN.with(|s| s.borrow_mut().take()) {
                // A failure here must not change how the run ends.
                let _ = panic::catch_unwind(panic::AssertUnwindSafe(|| on_panic(&seen)));
            }
            panic::resume_unwind(payload)
        }
    }
}

/// Shows the draft of `seen` to a participating user at a terminal and sends it on a yes.
pub fn offer(seen: &Seen, run: &Run, home: Option<&Path>, command: &str) {
    if !run.interactive() {
        return;
    }
    let Some(home) = home else {
        return;
    };
    let Ok(Some(record)) = read(home) else {
        return;
    };
    if !record.enabled {
        return;
    }
    let env_values: Vec<String> = std::env::vars_os()
        .map(|(_, v)| v.to_string_lossy().into_owned())
        .collect();
    let cwd = std::env::current_dir().ok();
    let error = mask(
        &seen.message,
        &env_values,
        &local_names(home, cwd.as_deref()),
    );
    let mut draft = draft(command, &location(&seen.file, seen.line), &error);
    if record.shown.contains(&draft.fingerprint) {
        return;
    }
    // The machine is read only for a draft about to be shown.
    if !still_sensitive(&draft, home) {
        let observed = facts::gather(Some(home), cwd.as_deref());
        add_block(&mut draft, &facts::render(&observed));
    }
    let words = words(this_language(home));
    let mut out = std::io::stderr();
    if still_sensitive(&draft, home) {
        let _ = writeln!(out, "\n{}\n{NEW_ISSUE}", words.unsafe_draft);
        return;
    }
    let signed_in = gh(
        &["auth", "status", "--hostname", "github.com"],
        None,
        GH_LIMIT,
    )
    .is_some();
    let _ = writeln!(
        out,
        "\n{}\n\nTitle: {}\n\n{}",
        words.intro, draft.title, draft.body
    );
    let _ = record_shown(home, &draft.fingerprint);
    if !signed_in {
        let _ = writeln!(out, "{}\n{NEW_ISSUE}", words.manual);
        return;
    }
    let _ = write!(out, "{} [y/N] ", words.ask);
    let _ = out.flush();
    let answer = read_answer(&mut std::io::stdin().lock());
    if !send_answer(answer.as_deref()) {
        let _ = writeln!(out, "{}", words.not_sent);
        return;
    }
    let created = gh(
        &[
            "issue",
            "create",
            "--repo",
            REPOSITORY,
            "--title",
            &draft.title,
            "--body-file",
            "-",
        ],
        Some(&draft.body),
        create_limit(),
    );
    let _ = match created {
        Some(url) => writeln!(out, "{} {}", words.sent, url.trim()),
        None => writeln!(out, "{}\n{NEW_ISSUE}", words.failed),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn masked(message: &str) -> String {
        mask(message, &[], &["Ann".to_string(), "Acme-Shop".to_string()])
    }

    #[test]
    fn mask_replaces_values_paths_names_and_shapes() {
        for (message, expected) in [
            (
                "called `Result::unwrap()` on an `Err` value: Os { code: 2, message: \"No file\" }",
                "called `Result::unwrap()` on an `Err` value: Os { code: 2, message: <value> }",
            ),
            ("unknown card `Zed Corp`", "unknown card <value>"),
            ("can't open 'my plan' now", "can't open <value> now"),
            ("unterminated \"rest of it", "unterminated <value>"),
            (
                "failed to read /a/b: denied",
                "failed to read <path>: denied",
            ),
            ("opening /Users/x/Secret Client", "opening <path>"),
            (r"bad C:\Users\x\file", "bad <path>"),
            ("hello ann and ACME-SHOP", "hello <name> and <name>"),
            ("a cannot stays", "a cannot stays"),
            ("set token: abc123 now", "set token: [redacted] now"),
            ("with API=1 and $HOME", "with <env> and <env>"),
            ("mail a@b.co please", "mail <email> please"),
            ("first line\nsecond", "first line"),
        ] {
            assert_eq!(masked(message), expected, "{message}");
        }
        assert_eq!(
            mask("at hunter2-value end", &["hunter2-value".to_string()], &[]),
            "at <env> end"
        );
    }

    #[test]
    fn location_is_never_absolute() {
        for (file, expected) in [
            ("src/card/note.rs", "src/card/note.rs:7"),
            (
                "/home/u/.cargo/registry/src/index.crates.io-1/serde-1.0/src/de.rs",
                "serde-1.0/src/de.rs:7",
            ),
            (
                "/rustc/abc/library/core/src/option.rs",
                "library/core/src/option.rs:7",
            ),
            (r"C:\Users\u\other.rs", "other.rs:7"),
            ("/somewhere/else.rs", "else.rs:7"),
        ] {
            assert_eq!(location(file, 7), expected);
        }
    }

    #[test]
    fn a_draft_with_a_secret_shape_or_the_home_path_is_not_offered() {
        let home = Path::new("/home/someone");
        assert!(!still_sensitive(
            &draft("card note", "src/a.rs:1", "x"),
            home
        ));
        assert!(still_sensitive(
            &draft("card note", "src/a.rs:1", "in /home/someone"),
            home
        ));
        assert!(still_sensitive(
            &draft("card note", "src/a.rs:1", "password=abc"),
            home
        ));
    }

    #[test]
    fn answers() {
        for yes in ["", "\n", " y \n", "Y", "yes", "YES\n"] {
            assert_eq!(consent_answer(Some(yes)), Some(true), "{yes:?}");
        }
        for no in ["n", "no", "nope", "네", "yy"] {
            assert_eq!(consent_answer(Some(no)), Some(false), "{no:?}");
        }
        assert_eq!(consent_answer(None), None);
        assert!(send_answer(Some("y\n")));
        for no in [Some(""), Some("\n"), Some("n"), None] {
            assert!(!send_answer(no), "{no:?}");
        }
    }

    #[test]
    fn consent_question_records_once_and_nothing_at_the_end_of_input() {
        let home = tempfile::TempDir::new().unwrap();
        fs::create_dir(crate::home_root::path(home.path())).unwrap();
        let ask = |input: &str| {
            let mut out = Vec::new();
            ask_consent(home.path(), "en", &mut input.as_bytes(), &mut out);
            String::from_utf8(out).unwrap()
        };
        assert!(ask("").contains("[Y/n]"));
        assert_eq!(read(home.path()), Ok(None));
        assert!(ask("\n").contains("[Y/n]"));
        assert!(read(home.path()).unwrap().unwrap().enabled);
        assert_eq!(ask("n\n"), "");
        assert!(read(home.path()).unwrap().unwrap().enabled);
    }

    /// REQ-5's file rules: the question is asked only when the HOME state folder exists to
    /// hold the answer. A HOME with no state folder reads as no recorded answer, yet the
    /// question is still not asked, because there is nowhere to record it.
    #[test]
    fn consent_is_wanted_only_when_the_state_folder_exists() {
        let home = tempfile::TempDir::new().unwrap();
        assert!(!crate::home_root::path(home.path()).exists());
        assert!(!consent_wanted(home.path()));
        fs::create_dir(crate::home_root::path(home.path())).unwrap();
        assert!(consent_wanted(home.path()));
    }

    #[test]
    fn language_of_picks_the_first_set_value() {
        assert_eq!(language_of([Some("ko-KR"), Some("ja"), None]), "ko");
        assert_eq!(language_of([None, Some("zh_CN.UTF-8"), None]), "zh");
        assert_eq!(language_of([Some(""), None, Some("ja_JP")]), "ja");
        assert_eq!(language_of([Some("fr"), Some("ko"), None]), "en");
        assert_eq!(language_of([None, None, None]), "en");
    }
}
