//! Human-output text in English and Korean (CLI design S6a, Issue #2825; design
//! `docs/design-review/cli-s6-korean-2026-11-14.md`, leader decisions S6-1 to S6-5,
//! 6870716572).
//!
//! - [`Lang`] is the language of one human stream. It is chosen once by [`choose`] in this
//!   order (design 2.1): `MOAI_LANG` (`en` or `ko`; any other value is skipped), the project
//!   profile's `language.user_chat` (S6-1; a profile code other than `ko` means English),
//!   the first non-empty of `LC_ALL`, `LC_MESSAGES`, `LANG` starting with `ko`, else English.
//!   A stream that is not a terminal is always English (S6-2): lanes, tests and scripts read
//!   English bytes. [`crate::ui::ui_lang`] applies that to a real stream.
//! - [`Msg`] names one sentence, and [`text`] holds its English and Korean side by side in one
//!   `match`, so a missing translation is a compile error. A sentence may carry `{name}`
//!   placeholders; [`fill`] puts data into them through [`crate::ui::visible`], so a file name
//!   can never bring a control character to the terminal (leader decision 6867586011).
//! - The stdout JSON envelope, `--version`, hook stderr and the status line never come here
//!   (D3 6865936070): they stay English bytes.
//!
//! S6a added the mechanism and the first sentences. S6b moves the S2 token words, the S4
//! summary (heads, counts, `next:`), the S5 progress lines and the `key-remove`/`update`
//! confirm screens here; each screen takes its language from its stream's
//! [`crate::ui::Painter`]. Data inside a sentence (paths, action words from the result, the
//! `update` summary body) stays as the envelope has it. S6c–S6e move the error frame and help.

use serde_json::Value;
use std::path::Path;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// The language of one human stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ko,
}

impl Lang {
    /// `en` or `ko`; anything else is not a choice.
    pub fn from_code(code: &str) -> Option<Lang> {
        match code {
            "en" => Some(Lang::En),
            "ko" => Some(Lang::Ko),
            _ => None,
        }
    }
}

/// The inputs of the choice, read once so tests can pass their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inputs {
    /// Whether the stream is a terminal.
    pub terminal: bool,
    pub moai_lang: Option<String>,
    /// The profile's `language.user_chat`, when a project profile was read.
    pub profile_chat: Option<String>,
    pub lc_all: Option<String>,
    pub lc_messages: Option<String>,
    pub lang: Option<String>,
}

/// The language for these inputs (design 2.1, S6-2).
pub fn choose(i: &Inputs) -> Lang {
    if !i.terminal {
        return Lang::En;
    }
    if let Some(l) = i.moai_lang.as_deref().and_then(Lang::from_code) {
        return l;
    }
    if let Some(code) = i.profile_chat.as_deref() {
        // The profile made a choice: Korean when it is Korean, English for every other code
        // (ja, zh, …), without falling through to the locale.
        return if code == "ko" { Lang::Ko } else { Lang::En };
    }
    let locale = [&i.lc_all, &i.lc_messages, &i.lang]
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty());
    match locale {
        Some(v) if v.starts_with("ko") => Lang::Ko,
        _ => Lang::En,
    }
}

/// The language of one stream from its real inputs (what [`crate::ui::ui_lang`] passes): the
/// stream's terminal flag, an environment reader, the current folder and HOME. The terminal
/// flag goes into [`choose`], so the tested rule — a pipe is English (S6-2) — is the one that
/// runs; for a pipe nothing else is read (audit #2862 B1).
pub fn for_stream(
    terminal: bool,
    var: &dyn Fn(&str) -> Option<String>,
    cwd: Option<&Path>,
    home: Option<&Path>,
) -> Lang {
    let read = |f: &dyn Fn() -> Option<String>| if terminal { f() } else { None };
    choose(&Inputs {
        terminal,
        moai_lang: read(&|| var("MOAI_LANG")),
        profile_chat: read(&|| cwd.and_then(|c| profile_chat(c, home))),
        lc_all: read(&|| var("LC_ALL")),
        lc_messages: read(&|| var("LC_MESSAGES")),
        lang: read(&|| var("LANG")),
    })
}

/// `language.user_chat` of the project that holds `cwd`: walking up from `cwd`, the first
/// folder whose profile reads; the walk stops at the first folder holding `.git` (the project
/// boundary), and HOME and the file-system root are never read as projects. Every read
/// failure is silent — the language of a screen must never make a command fail.
pub fn profile_chat(cwd: &Path, home: Option<&Path>) -> Option<String> {
    for dir in cwd.ancestors() {
        if dir.parent().is_none() || Some(dir) == home {
            return None;
        }
        if let Ok((profile, _)) = crate::profile::read_profile(dir) {
            return profile.language.and_then(|l| l.get("user_chat").cloned());
        }
        if dir.join(".git").exists() {
            return None;
        }
    }
    None
}

/// One human sentence. Every variant has an English and a Korean text in [`text`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The word of the `ok` token (S2 `Token::word`).
    WordOk,
    /// The word of the `warning` token.
    WordWarning,
    /// The word of the `error` token.
    WordError,
    /// The word of the `next` token.
    WordNext,
    /// A plan that changes nothing (S4 summary).
    WritesNothing,
    /// An apply that finished (S4 summary).
    Done,
    /// Rows left out of a long summary table; `{count}` is a number, `{ellipsis}` the
    /// painter's `…` or `...`.
    MoreRows,
    /// The note while a wait goes on; `{what}` names what is awaited (S5 progress).
    StillWaiting,
    /// S4 summary table heads (S6b): the action column, the note column and the name column
    /// under each name key (`path`, `host`, `target`, `selection`, anything else).
    HeadAction,
    HeadNote,
    HeadPath,
    HeadHost,
    HeadTarget,
    HeadSelection,
    HeadName,
    /// A note cell that holds the first of several reasons; `{first}` is data, `{count}` a
    /// number.
    MoreReasons,
    /// Stands for the arguments of the preview in the `next:` line of a summary.
    SameArguments,
    /// `index-build` stages (S5 progress).
    ScanningTrackedFiles,
    BuildingViews,
    PublishingGeneration,
    /// `gate-loop` progress; `{pr}`, `{at}` (1-based) and `{total}` are numbers.
    CheckingPullRequest,
    /// Paging through an API list; `{n}` is a number, `{path}` the API path.
    ReadingPage,
    /// `forge wait` states; `{head}` is a short commit id, the rest numbers.
    CiNoRunYet,
    CiRunsCompleted,
    PullRequestStillAt,
    NoNewComment,
    /// `key-remove` confirm preview: the first line, then `{provider}`, `{scope}`, `{path}`.
    KeyRemoveDeletes,
    KeyRemoveWhich,
    /// The projects bound to the named key about to be removed; `{projects}` is their folders.
    KeyRemoveBound,
    /// `key-remove` confirm question.
    RemoveIt,
    /// After a refused `key-remove` question: what to run instead.
    RemoveWithYes,
    /// `key-set --prompt`: the hidden prompt; `{provider}` is the provider name.
    KeySetPrompt,
    /// `update` confirm preview title and question.
    UpdatePreview,
    ApplyUpdate,
    /// S6c: the error frame's `cause:` label (the `error:` and `next:` labels are token words).
    LabelCause,
    /// S6c: a usage error's next step for one command; `{program}` and `{word}` as typed.
    NextUsageWord,
    /// S6c: a usage error's next step without a command word; `{program}` as typed.
    NextUsageCommands,
    /// S6c: the next step of a missing permission reference.
    NextPermission,
    /// S6c: the next step of an unsupported protocol version.
    NextProtocol,
    /// S6c: the next step of a stale plan.
    NextStalePlan,
    /// S6c: the next step of an input over its size limit.
    NextInputTooLarge,
    /// S6c: the first line of a usage error on a Korean terminal, by kind (design 5). The
    /// English texts are clap's own words, which an English terminal keeps showing as clap
    /// renders them; the argument a user typed is never put in.
    UsageMissingArguments,
    UsageUnknownArgument,
    UsageInvalidValue,
    UsageOther,
    /// C-805: the near option clap suggests for an unknown option-shaped argument (`--share`
    /// typed, `--shared` known); `{option}` is the name from clap's own command definition,
    /// never a word the user typed (REQ-1 of SPEC-20261201-key-vault-leaks).
    UsageNearOption,
    /// `install-inspect`'s terminal note when the first `moai` on PATH is not this generation's
    /// (#2867; S6 follow-up of #2825). The English text is `install::PATH_FIRST_NOTE`, which the
    /// envelope keeps in every language.
    PathFirstNote,
    /// #2935 L3: what `moai init` says now that the command is gone — the launcher flow.
    InitRemoved,
    /// What `moai codex` says now that the launcher is gone (SPEC-20261121-codex-launcher-and-models-removed).
    CodexRemoved,
    /// What `moai omp` says now that the launcher is gone (SPEC-20261122-remove-omp-launcher).
    OmpRemoved,
    /// The `star-ask` line: one polite ask for a star, with the repository
    /// link in the text (SPEC-20261122-star-and-reports).
    StarAskLine,
    /// `update` progress (SPEC-20261204-update-progress-tidy REQ-1): the line before the
    /// preview computation begins, then one per stage as it begins.
    UpdateChecking,
    UpdatePackage,
    UpdateLayer,
    UpdateHooks,
    UpdateGitHooks,
    UpdateTidyScan,
}

impl Msg {
    /// Every variant, for the tests that walk the table.
    pub const ALL: [Msg; 57] = [
        Msg::WordOk,
        Msg::WordWarning,
        Msg::WordError,
        Msg::WordNext,
        Msg::WritesNothing,
        Msg::Done,
        Msg::MoreRows,
        Msg::StillWaiting,
        Msg::HeadAction,
        Msg::HeadNote,
        Msg::HeadPath,
        Msg::HeadHost,
        Msg::HeadTarget,
        Msg::HeadSelection,
        Msg::HeadName,
        Msg::MoreReasons,
        Msg::SameArguments,
        Msg::ScanningTrackedFiles,
        Msg::BuildingViews,
        Msg::PublishingGeneration,
        Msg::CheckingPullRequest,
        Msg::ReadingPage,
        Msg::CiNoRunYet,
        Msg::CiRunsCompleted,
        Msg::PullRequestStillAt,
        Msg::NoNewComment,
        Msg::KeyRemoveDeletes,
        Msg::KeyRemoveWhich,
        Msg::KeyRemoveBound,
        Msg::RemoveIt,
        Msg::RemoveWithYes,
        Msg::KeySetPrompt,
        Msg::UpdatePreview,
        Msg::ApplyUpdate,
        Msg::LabelCause,
        Msg::NextUsageWord,
        Msg::NextUsageCommands,
        Msg::NextPermission,
        Msg::NextProtocol,
        Msg::NextStalePlan,
        Msg::NextInputTooLarge,
        Msg::UsageMissingArguments,
        Msg::UsageUnknownArgument,
        Msg::UsageInvalidValue,
        Msg::UsageOther,
        Msg::UsageNearOption,
        Msg::PathFirstNote,
        Msg::InitRemoved,
        Msg::CodexRemoved,
        Msg::OmpRemoved,
        Msg::StarAskLine,
        Msg::UpdateChecking,
        Msg::UpdatePackage,
        Msg::UpdateLayer,
        Msg::UpdateHooks,
        Msg::UpdateGitHooks,
        Msg::UpdateTidyScan,
    ];
}

/// The text of `msg` in `lang`. The English texts are today's strings, byte for byte.
pub fn text(msg: Msg, lang: Lang) -> &'static str {
    use Lang::{En, Ko};
    use Msg::*;
    match (msg, lang) {
        (WordOk, En) => "ok",
        (WordOk, Ko) => "정상",
        (WordWarning, En) => "warning",
        (WordWarning, Ko) => "경고",
        (WordError, En) => "error",
        (WordError, Ko) => "오류",
        (WordNext, En) => "next",
        (WordNext, Ko) => "다음",
        (WritesNothing, En) => "writes nothing",
        (WritesNothing, Ko) => "쓰는 것 없음",
        (Done, En) => "done",
        (Done, Ko) => "완료",
        (MoreRows, En) => "{ellipsis} {count} more",
        (MoreRows, Ko) => "{ellipsis} 외 {count}개",
        (StillWaiting, En) => "still waiting: {what}",
        (StillWaiting, Ko) => "아직 기다리는 중: {what}",
        (HeadAction, En) => "ACTION",
        (HeadAction, Ko) => "동작",
        (HeadNote, En) => "NOTE",
        (HeadNote, Ko) => "메모",
        (HeadPath, En) => "PATH",
        (HeadPath, Ko) => "경로",
        (HeadHost, En) => "HOST",
        (HeadHost, Ko) => "호스트",
        (HeadTarget, En) => "TARGET",
        (HeadTarget, Ko) => "대상",
        (HeadSelection, En) => "SELECTION",
        (HeadSelection, Ko) => "선택",
        (HeadName, En) => "NAME",
        (HeadName, Ko) => "이름",
        (MoreReasons, En) => "{first} (+{count} more)",
        (MoreReasons, Ko) => "{first} (외 {count}개)",
        (SameArguments, En) => "<same arguments>",
        (SameArguments, Ko) => "<같은 인자>",
        (ScanningTrackedFiles, En) => "scanning tracked files (1/3)",
        (ScanningTrackedFiles, Ko) => "추적 중인 파일 훑는 중 (1/3)",
        (BuildingViews, En) => "building the views (2/3)",
        (BuildingViews, Ko) => "보기 만드는 중 (2/3)",
        (PublishingGeneration, En) => "publishing the generation (3/3)",
        (PublishingGeneration, Ko) => "새 세대 내보내는 중 (3/3)",
        (CheckingPullRequest, En) => "checking pull request #{pr} ({at}/{total})",
        (CheckingPullRequest, Ko) => "풀 리퀘스트 #{pr} 확인 중 ({at}/{total})",
        (ReadingPage, En) => "reading page {n} of {path}",
        (ReadingPage, Ko) => "{path} 의 {n}쪽 읽는 중",
        (CiNoRunYet, En) => "ci on {head}: no workflow run yet",
        (CiNoRunYet, Ko) => "{head} 의 ci: 아직 워크플로 실행 없음",
        (CiRunsCompleted, En) => "ci on {head}: {done} of {total} runs completed",
        (CiRunsCompleted, Ko) => "{head} 의 ci: 실행 {total}개 중 {done}개 끝남",
        (PullRequestStillAt, En) => "pull request #{pr} still at {head}",
        (PullRequestStillAt, Ko) => "풀 리퀘스트 #{pr} 의 head 가 아직 {head}",
        (NoNewComment, En) => "no new comment on #{issue}",
        (NoNewComment, Ko) => "#{issue} 에 새 댓글 없음",
        (KeyRemoveDeletes, En) => "key-remove deletes 1 file",
        (KeyRemoveDeletes, Ko) => "key-remove 가 파일 1개를 지워요",
        (KeyRemoveWhich, En) => "{provider} key, {scope} scope: {path}",
        (KeyRemoveWhich, Ko) => "{provider} 키, {scope} 범위: {path}",
        (KeyRemoveBound, En) => "projects bound to this name (their bindings stay): {projects}",
        (KeyRemoveBound, Ko) => "이 이름에 연결한 프로젝트(연결은 남아요): {projects}",
        (RemoveIt, En) => "Remove it?",
        (RemoveIt, Ko) => "지울까요?",
        (RemoveWithYes, En) => "run with --yes to remove it without asking",
        (RemoveWithYes, Ko) => "묻지 않고 지우려면 --yes 를 붙여 실행하세요",
        (KeySetPrompt, En) => "Enter the {provider} key (hidden: nothing shows while you type)",
        (KeySetPrompt, Ko) => "{provider} 키를 입력하세요(숨김: 입력하는 동안 아무것도 보이지 않아요)",
        (UpdatePreview, En) => "moai update preview:",
        (UpdatePreview, Ko) => "moai update 미리보기:",
        (ApplyUpdate, En) => "Apply this update?",
        (ApplyUpdate, Ko) => "이 업데이트를 적용할까요?",
        (LabelCause, En) => "cause",
        (LabelCause, Ko) => "원인",
        (NextUsageWord, En) => "run `{program} {word} --help` to see its arguments",
        (NextUsageWord, Ko) => "`{program} {word} --help` 로 인자를 확인하세요",
        (NextUsageCommands, En) => "run `{program} --help` to see the commands",
        (NextUsageCommands, Ko) => "`{program} --help` 로 명령 목록을 확인하세요",
        (NextPermission, En) => {
            "pass `--permission-reference <ref>`, the approval reference the host gives for this plan"
        }
        (NextPermission, Ko) => {
            "이 plan 에 호스트가 준 승인 참조를 `--permission-reference <ref>` 로 넘기세요"
        }
        (NextProtocol, En) => {
            "send version 1 (`protocol_version: 1`, or `schema_version: 1` in a request file)"
        }
        (NextProtocol, Ko) => {
            "버전 1 로 보내세요(`protocol_version: 1`, 요청 파일이면 `schema_version: 1`)"
        }
        (NextStalePlan, En) => "make the plan again and apply it with the new digest",
        (NextStalePlan, Ko) => "plan 을 다시 만들고 새 digest 로 적용하세요",
        (NextInputTooLarge, En) => "send a smaller input",
        (NextInputTooLarge, Ko) => "더 작은 입력을 보내세요",
        (UsageMissingArguments, En) => "the following required arguments were not provided:",
        (UsageMissingArguments, Ko) => "꼭 필요한 인자가 빠졌어요:",
        (UsageUnknownArgument, En) => "unexpected argument",
        (UsageUnknownArgument, Ko) => "알 수 없는 인자예요",
        (UsageInvalidValue, En) => "invalid argument value",
        (UsageInvalidValue, Ko) => "인자 값이 올바르지 않아요",
        (UsageOther, En) => "invalid command line",
        (UsageOther, Ko) => "명령줄이 올바르지 않아요",
        (UsageNearOption, En) => "near option: {option}",
        (UsageNearOption, Ko) => "맞는 옵션: {option}",
        (PathFirstNote, En) => crate::install::PATH_FIRST_NOTE,
        (PathFirstNote, Ko) => {
            "PATH 맨 앞의 moai 가 Rust 빌드가 아니에요. 만들어진 hook 은 moai 를 부르므로 Rust moai 를 \
             PATH 맨 앞에 둔 뒤에야 hooks-apply 가 hook 을 써요(바꾼 것 없음)"
        }
        (InitRemoved, En) => {
            "moai init was removed. Make a project folder, go into it and run moai cc or moai glm \
             (name the session with --name); the first launch prepares the folder, \
             and /moai project in that session sets the project up."
        }
        (InitRemoved, Ko) => {
            "moai init 은 없어졌어요. 프로젝트 폴더를 만들고 그 안에서 moai cc 나 moai glm 을 \
             실행하세요(세션 이름은 --name). 첫 실행이 폴더를 준비하고, 그 세션의 \
             /moai project 가 프로젝트를 설정해요."
        }
        (CodexRemoved, En) => {
            "moai codex was removed: MoAI supports Claude Code and GLM only (moai cc | moai glm)"
        }
        (CodexRemoved, Ko) => {
            "moai codex 는 없어졌어요: MoAI 는 Claude Code 와 GLM 만 지원해요 (moai cc | moai glm)"
        }
        (OmpRemoved, En) => {
            "moai omp was removed: MoAI supports Claude Code and GLM only (moai cc | moai glm)"
        }
        (OmpRemoved, Ko) => {
            "moai omp 는 없어졌어요: MoAI 는 Claude Code 와 GLM 만 지원해요 (moai cc | moai glm)"
        }
        (StarAskLine, En) => {
            "Stars are real encouragement for this project — https://github.com/modu-ai/moai-adk if it helps you"
        }
        (StarAskLine, Ko) => {
            "별은 이 프로젝트에 실제 힘이 돼요 — 도움이 되셨다면 https://github.com/modu-ai/moai-adk"
        }
        (UpdateChecking, En) => "checking for updates…",
        (UpdateChecking, Ko) => "확인하는 중…",
        (UpdatePackage, En) => "checking the staged package",
        (UpdatePackage, Ko) => "패키지 확인하는 중",
        (UpdateLayer, En) => "planning skills, agents and rules",
        (UpdateLayer, Ko) => "스킬·에이전트·규칙 계획하는 중",
        (UpdateHooks, En) => "planning the project hooks",
        (UpdateHooks, Ko) => "hooks 계획하는 중",
        (UpdateGitHooks, En) => "planning the git hooks",
        (UpdateGitHooks, Ko) => "git hooks 계획하는 중",
        (UpdateTidyScan, En) => "scanning the state folder (tidy)",
        (UpdateTidyScan, Ko) => "tidy 상태 폴더 훑는 중",
    }
}

/// The `{name}` placeholders of a text, in order of appearance.
pub fn placeholders(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        out.push(&after[..close]);
        rest = &after[close + 1..];
    }
    out
}

/// `text(msg, lang)` with each `{name}` replaced by its value, made safe for a terminal by
/// [`crate::ui::visible`]. A placeholder without a value is left as written.
pub fn fill(msg: Msg, lang: Lang, values: &[(&str, &str)]) -> String {
    fill_text(text(msg, lang), values)
}

/// One pass over `template`: each `{name}` is replaced once, so a value that itself contains
/// `{other}` is never expanded again (audit #2862 N1).
fn fill_text(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match values.iter().find(|(n, _)| *n == name) {
                    Some((_, value)) => out.push_str(&crate::ui::visible(value)),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The default terminal text of a successful operation (SPEC-20261210-tty-success-text REQ-2):
/// the command word as the title, then the result's keys and values as readable lines and
/// small tables — never the raw JSON. A scalar is a two-space-indented `key: value` line;
/// null and empty string, array or object values print nothing; an array of scalars is
/// comma-joined on one line; an array of objects becomes a small column table capped at
/// [`crate::ui_summary::MAX_ROWS`] rows with the [`Msg::MoreRows`] wording as the tail; an
/// object flattens one level into dotted keys and a deeper container becomes a `<N items>`
/// count. `next` (a string) and `next_actions` (scalars) become `next:` lines, and an
/// `apply_command` + `plan_digest` pair renders the apply block
/// [`crate::ui_summary::render`] prints for a preview. Every datum goes through
/// [`crate::ui::visible`] and the layout itself adds no braces and never quotes a value, so
/// the screen never reads as JSON (the property the launcher preview pins). The painter's
/// language is the only language source; nothing here reads the environment.
pub fn success_text(
    op: &str,
    result: &Value,
    painter: &crate::ui::Painter,
    columns: usize,
) -> String {
    let command = crate::ui_summary::command_of(op);
    let mut out = format!(
        "{} {}\n",
        painter.mark(crate::ui::Token::Accent),
        painter.paint(crate::ui::Token::Strong, &command)
    );
    let mut body: Vec<String> = Vec::new();
    let mut tail: Vec<String> = Vec::new();
    match result.as_object() {
        Some(map) => {
            let block = digest_block(result, painter);
            for (key, value) in map {
                if block.is_some() && matches!(key.as_str(), "apply_command" | "plan_digest") {
                    continue;
                }
                if key == "next" {
                    if let Some(text) = scalar_text(value) {
                        tail.push(format!("{} {text}", next_prefix(painter)));
                        continue;
                    }
                }
                if key == "next_actions" {
                    if let Some(items) = value.as_array() {
                        if !items.is_empty() && items.iter().all(|i| scalar_text(i).is_some()) {
                            for text in items.iter().filter_map(scalar_text) {
                                tail.push(format!("{} {text}", next_prefix(painter)));
                            }
                            continue;
                        }
                    }
                }
                value_lines(key, value, painter, columns, &mut body);
            }
            if let Some(block) = block {
                tail.push(block);
            }
        }
        None => value_lines("", result, painter, columns, &mut body),
    }
    if body.is_empty() && tail.is_empty() {
        body.push(painter.text(Msg::Done).to_string());
    }
    out.push_str(&body.join("\n"));
    if !body.is_empty() && !tail.is_empty() {
        out.push('\n');
    }
    out.push_str(&tail.join("\n"));
    out
}

/// The body lines of one entry: `key: value` for a scalar, a dotted key per scalar of a
/// nested object, one comma line for an array of scalars, the small table for an array of
/// objects and a `<N items>` count for a deeper container. A key of `""` (the whole result
/// is not an object) prints the value without a label.
fn value_lines(
    key: &str,
    value: &Value,
    painter: &crate::ui::Painter,
    columns: usize,
    out: &mut Vec<String>,
) {
    let dotted = |sub: &str| {
        if key.is_empty() {
            sub.to_string()
        } else {
            format!("{key}.{sub}")
        }
    };
    match value {
        Value::Null => {}
        Value::String(s) if s.is_empty() => {}
        Value::Array(items) if items.is_empty() => {}
        Value::Object(map) if map.is_empty() => {}
        Value::String(_) | Value::Number(_) | Value::Bool(_) => {
            let text = scalar_text(value).unwrap_or_default();
            if key.is_empty() {
                out.push(format!("  {text}"));
            } else {
                out.push(format!("  {key}: {text}"));
            }
        }
        Value::Array(items) => {
            if items.iter().all(|i| scalar_text(i).is_some()) {
                let joined = items
                    .iter()
                    .filter_map(scalar_text)
                    .collect::<Vec<_>>()
                    .join(", ");
                out.push(format!("  {key}: {joined}"));
            } else {
                let objects: Vec<_> = items.iter().filter_map(Value::as_object).collect();
                if objects.len() == items.len() {
                    if !key.is_empty() {
                        out.push(format!("  {key}:"));
                    }
                    for line in object_table(&objects, painter, columns.saturating_sub(4)) {
                        out.push(format!("    {line}"));
                    }
                } else {
                    out.push(format!("  {key}: {}", items_word(items.len())));
                }
            }
        }
        // One level of flattening only: an object inside this object is a deeper container
        // and gets a count, so `spec.scope` never unravels into `spec.scope.write: …`.
        Value::Object(map) => {
            for (sub, item) in map {
                let key = &dotted(sub);
                match item {
                    Value::Object(inner) if !inner.is_empty() => {
                        out.push(format!("  {key}: {}", items_word(inner.len())));
                    }
                    other => value_lines(key, other, painter, columns, out),
                }
            }
        }
    }
}

/// The column table of an array of objects: heads are the union of the rows' keys in
/// first-seen order, cells are one-line visible text (a container cell becomes a count), and
/// the widths are display widths that shrink together to fit `columns`.
fn object_table(
    rows: &[&serde_json::Map<String, Value>],
    painter: &crate::ui::Painter,
    columns: usize,
) -> Vec<String> {
    let mut heads: Vec<&str> = Vec::new();
    for row in rows {
        for k in row.keys() {
            if !heads.contains(&k.as_str()) {
                heads.push(k.as_str());
            }
        }
    }
    if heads.is_empty() {
        return Vec::new();
    }
    let gap = 2;
    let gaps = gap * (heads.len() - 1);
    let mut widths: Vec<usize> = heads.iter().map(|h| width(h)).collect();
    for row in rows {
        for (i, h) in heads.iter().enumerate() {
            widths[i] = widths[i].max(width(&table_cell(row.get(*h).unwrap_or(&Value::Null))));
        }
    }
    if widths.iter().sum::<usize>() + gaps > columns {
        let cap = (columns.saturating_sub(gaps) / heads.len()).max(4);
        for w in &mut widths {
            *w = (*w).min(cap);
        }
    }
    let mut out = Vec::new();
    let mut head_line = String::new();
    for (i, h) in heads.iter().enumerate() {
        head_line.push_str(&pad(
            painter.paint(crate::ui::Token::Strong, h),
            width(h),
            widths[i],
        ));
        if i + 1 < heads.len() {
            head_line.push_str(&" ".repeat(gap));
        }
    }
    out.push(head_line.trim_end().to_string());
    for (n, row) in rows.iter().enumerate() {
        if n == crate::ui_summary::MAX_ROWS {
            out.push(painter.fill(
                Msg::MoreRows,
                &[
                    ("ellipsis", "..."),
                    (
                        "count",
                        &(rows.len() - crate::ui_summary::MAX_ROWS).to_string(),
                    ),
                ],
            ));
            break;
        }
        let mut line = String::new();
        for (i, h) in heads.iter().enumerate() {
            let shown = cut_end(
                &table_cell(row.get(*h).unwrap_or(&Value::Null)),
                widths[i],
                "...",
            );
            let cells = width(&shown);
            line.push_str(&pad(shown, cells, widths[i]));
            if i + 1 < heads.len() {
                line.push_str(&" ".repeat(gap));
            }
        }
        out.push(line.trim_end().to_string());
    }
    out
}

/// A table cell as one line of display text: a scalar as [`scalar_text`], null and an empty
/// string as an empty cell, a container as its count.
fn table_cell(v: &Value) -> String {
    scalar_text(v).unwrap_or_else(|| match v {
        Value::Array(items) => items_word(items.len()),
        Value::Object(map) => items_word(map.len()),
        _ => String::new(),
    })
}

/// The `next:` label of a next-step line, in the [`crate::ui_summary::render`] shape: the
/// token's symbol and its word in the painter's language, painted with the token.
fn next_prefix(painter: &crate::ui::Painter) -> String {
    painter.paint(
        crate::ui::Token::Info,
        &format!(
            "{} {}:",
            crate::ui::Token::Info.symbol(painter.unicode),
            crate::ui::Token::Info.word_in(painter.lang)
        ),
    )
}

/// The apply block of a result that carries both `apply_command` and `plan_digest`, the
/// [`crate::ui_summary::render`] shape for a preview: the command with the same arguments,
/// then the digest on a line of its own — the one line that may run past a narrow terminal.
fn digest_block(result: &Value, painter: &crate::ui::Painter) -> Option<String> {
    let cmd = crate::ui::visible(result.get("apply_command")?.as_str()?).into_owned();
    let digest = crate::ui::visible(result.get("plan_digest")?.as_str()?).into_owned();
    if cmd.is_empty() || digest.is_empty() {
        return None;
    }
    Some(format!(
        "{} {}\n  {}",
        next_prefix(painter),
        painter.paint(
            crate::ui::Token::Strong,
            &format!("moai {} {}", cmd, painter.text(Msg::SameArguments))
        ),
        painter.paint(crate::ui::Token::Strong, &format!("--plan-digest {digest}")),
    ))
}

/// A scalar as display text: a string through [`crate::ui::visible`], a number or bool as
/// written; an empty string is no text.
fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(crate::ui::visible(s).into_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The count a container that is not rendered in place gets: `<1 item>`, `<3 items>`.
fn items_word(n: usize) -> String {
    if n == 1 {
        "<1 item>".to_string()
    } else {
        format!("<{n} items>")
    }
}

fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// `s` cut to `max` display cells at the end, with the ellipsis inside the limit (the
/// `ui_summary` rule, local because that helper is private).
fn cut_end(s: &str, max: usize, ellipsis: &str) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let room = max.saturating_sub(width(ellipsis));
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let w = c.width().unwrap_or(0);
        if used + w > room {
            break;
        }
        out.push(c);
        used += w;
    }
    out + ellipsis
}

fn pad(painted: String, plain_width: usize, to: usize) -> String {
    painted + &" ".repeat(to.saturating_sub(plain_width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn some(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    fn tty() -> Inputs {
        Inputs {
            terminal: true,
            ..Inputs::default()
        }
    }

    /// Design 2.1 as a table: each row is the inputs and the language they give.
    #[test]
    fn the_choice_follows_the_documented_order() {
        let rows: Vec<(Inputs, Lang)> = vec![
            (tty(), Lang::En),
            // MOAI_LANG beats the profile and the locale.
            (
                Inputs {
                    moai_lang: some("ko"),
                    profile_chat: some("en"),
                    lang: some("en_US.UTF-8"),
                    ..tty()
                },
                Lang::Ko,
            ),
            (
                Inputs {
                    moai_lang: some("en"),
                    profile_chat: some("ko"),
                    ..tty()
                },
                Lang::En,
            ),
            // An unknown MOAI_LANG is skipped, not taken as English.
            (
                Inputs {
                    moai_lang: some("fr"),
                    profile_chat: some("ko"),
                    ..tty()
                },
                Lang::Ko,
            ),
            // The profile beats the locale; a non-Korean profile code is English.
            (
                Inputs {
                    profile_chat: some("ja"),
                    lang: some("ko_KR.UTF-8"),
                    ..tty()
                },
                Lang::En,
            ),
            // Locale: the first non-empty of LC_ALL, LC_MESSAGES, LANG.
            (
                Inputs {
                    lc_all: some(""),
                    lc_messages: some("ko_KR.UTF-8"),
                    lang: some("en_US.UTF-8"),
                    ..tty()
                },
                Lang::Ko,
            ),
            (
                Inputs {
                    lc_all: some("C"),
                    lang: some("ko_KR.UTF-8"),
                    ..tty()
                },
                Lang::En,
            ),
            (
                Inputs {
                    lang: some("ko"),
                    ..tty()
                },
                Lang::Ko,
            ),
            // LC_ALL comes before LC_MESSAGES, and LC_MESSAGES before LANG (audit #2862 B1).
            (
                Inputs {
                    lc_all: some("C"),
                    lc_messages: some("ko_KR.UTF-8"),
                    ..tty()
                },
                Lang::En,
            ),
            (
                Inputs {
                    lc_all: some("ko_KR.UTF-8"),
                    lc_messages: some("C"),
                    ..tty()
                },
                Lang::Ko,
            ),
            (
                Inputs {
                    lc_messages: some("ko_KR.UTF-8"),
                    lang: some("C"),
                    ..tty()
                },
                Lang::Ko,
            ),
        ];
        for (inputs, want) in rows {
            assert_eq!(choose(&inputs), want, "{inputs:?}");
            // S6-2: the same inputs on a pipe are always English.
            let piped = Inputs {
                terminal: false,
                ..inputs.clone()
            };
            assert_eq!(choose(&piped), Lang::En, "{piped:?}");
        }
    }

    /// Every sentence has a non-empty Korean text with the same placeholders as the English
    /// one, and no text constant carries a control character.
    #[test]
    fn every_sentence_has_a_matching_korean_text() {
        for m in Msg::ALL {
            let (en, ko) = (text(m, Lang::En), text(m, Lang::Ko));
            assert!(!en.is_empty() && !ko.is_empty(), "{m:?}");
            assert_ne!(en, ko, "{m:?} is not translated");
            let (mut pe, mut pk) = (placeholders(en), placeholders(ko));
            pe.sort_unstable();
            pk.sort_unstable();
            assert_eq!(pe, pk, "{m:?} placeholders");
            for t in [en, ko] {
                assert!(!t.chars().any(char::is_control), "{m:?}: {t:?}");
            }
        }
    }

    /// `ALL` lists each sentence once, so the table walks above see every one.
    #[test]
    fn all_lists_each_sentence_once() {
        for (i, a) in Msg::ALL.iter().enumerate() {
            assert!(!Msg::ALL[i + 1..].contains(a), "{a:?} twice");
        }
    }

    /// The English texts are today's strings, so the English screens keep their bytes; the
    /// token words now come from this table (S6b), so they are pinned here as literals.
    #[test]
    fn english_words_match_the_current_tokens() {
        use crate::ui::Token;
        for (m, t, word) in [
            (Msg::WordOk, Token::Ok, "ok"),
            (Msg::WordWarning, Token::Warn, "warning"),
            (Msg::WordError, Token::Error, "error"),
            (Msg::WordNext, Token::Info, "next"),
        ] {
            assert_eq!(text(m, Lang::En), word, "{m:?}");
            assert_eq!(t.word(), word, "{t:?}");
            assert_eq!(t.word_in(Lang::Ko), text(m, Lang::Ko), "{t:?}");
        }
        for t in [Token::Accent, Token::Muted, Token::Code, Token::Strong] {
            assert_eq!(t.word_in(Lang::Ko), "", "{t:?} has no word");
        }
    }

    /// Data put into a sentence goes through `ui::visible`: no control byte reaches the screen.
    #[test]
    fn filled_values_are_made_visible() {
        let s = fill(
            Msg::StillWaiting,
            Lang::Ko,
            &[("what", "ci \u{1b}]0;x\u{7}\u{9b}31m")],
        );
        assert!(!s.chars().any(char::is_control), "{s:?}");
        assert!(
            s.starts_with("아직 기다리는 중: ci \\x1b]0;x\\x07\\x9b31m"),
            "{s}"
        );
        assert_eq!(
            fill(
                Msg::MoreRows,
                Lang::En,
                &[("ellipsis", "…"), ("count", "3")]
            ),
            "… 3 more"
        );
        assert_eq!(
            fill(Msg::MoreRows, Lang::Ko, &[("ellipsis", "...")]),
            "... 외 {count}개"
        );
    }

    /// The function `ui::ui_lang` calls: a pipe is English whatever the environment says, and
    /// nothing is read for it; a terminal follows the environment (audit #2862 B1).
    #[test]
    fn a_real_stream_on_a_pipe_is_english() {
        let asked = std::cell::RefCell::new(Vec::new());
        let env = |k: &str| {
            asked.borrow_mut().push(k.to_string());
            match k {
                "MOAI_LANG" | "LANG" => Some("ko".to_string()),
                _ => None,
            }
        };
        let cwd = Path::new("/nonexistent/moai-ui-text");
        assert_eq!(for_stream(false, &env, Some(cwd), None), Lang::En);
        assert!(
            asked.borrow().is_empty(),
            "a pipe reads nothing: {:?}",
            asked.borrow()
        );
        assert_eq!(for_stream(true, &env, Some(cwd), None), Lang::Ko);
        assert!(asked.borrow().contains(&"MOAI_LANG".to_string()));
    }

    /// One pass: a value holding another placeholder's text is not expanded again, and an
    /// unmatched brace stays as written (audit #2862 N1).
    #[test]
    fn fill_replaces_each_placeholder_once() {
        assert_eq!(
            fill_text("{a} and {b}", &[("a", "{b}"), ("b", "B")]),
            "{b} and B"
        );
        assert_eq!(fill_text("x {missing} y", &[]), "x {missing} y");
        assert_eq!(fill_text("open { tail", &[("tail", "t")]), "open { tail");
        assert_eq!(fill_text("", &[]), "");
    }

    #[test]
    fn placeholders_are_read_in_order() {
        assert_eq!(placeholders("a {x} b {y}"), ["x", "y"]);
        assert!(placeholders("no braces").is_empty());
        assert_eq!(placeholders("open { only"), Vec::<&str>::new());
    }

    /// #2935 L3-c (audit 6877895608 N2): the `moai init` guidance names the new flow in both
    /// languages — the launchers, their `--name` flag and `/moai project` in the session.
    /// `tests/cli_unknown_command.rs` reads stderr through a pipe, so only English; this pins
    /// the Korean text too.
    #[test]
    fn init_guidance_names_the_launcher_flow_in_every_language() {
        for lang in [Lang::En, Lang::Ko] {
            let t = text(Msg::InitRemoved, lang);
            for p in [
                "moai init",
                "moai cc",
                "moai glm",
                "--name",
                "/moai project",
            ] {
                assert!(t.contains(p), "{lang:?} must name `{p}`: {t}");
            }
            assert!(
                !t.contains("codex"),
                "{lang:?} names a removed launcher: {t}"
            );
        }
    }

    /// The `moai codex` notice names the two launchers left in both languages; its English text
    /// is the envelope message of `src/main.rs`.
    #[test]
    fn codex_notice_names_the_launchers_left_in_every_language() {
        for lang in [Lang::En, Lang::Ko] {
            let t = text(Msg::CodexRemoved, lang);
            for p in ["moai codex", "Claude Code", "GLM", "moai cc", "moai glm"] {
                assert!(t.contains(p), "{lang:?} must name `{p}`: {t}");
            }
            assert!(!t.contains('\n'), "{lang:?} is one line: {t}");
        }
    }

    /// The `moai omp` notice names the two launchers left in both languages; its English text
    /// is the envelope message of `src/main.rs`.
    #[test]
    fn omp_notice_names_the_launchers_left_in_every_language() {
        for lang in [Lang::En, Lang::Ko] {
            let t = text(Msg::OmpRemoved, lang);
            for p in ["moai omp", "Claude Code", "GLM", "moai cc", "moai glm"] {
                assert!(t.contains(p), "{lang:?} must name `{p}`: {t}");
            }
            assert!(!t.contains('\n'), "{lang:?} is one line: {t}");
        }
    }

    /// The profile is found from a subfolder of the project, stops at `.git`, skips HOME, and
    /// a missing or unreadable profile is silently nothing.
    #[test]
    fn the_profile_is_read_from_the_project_that_holds_the_folder() {
        let d = tempfile::TempDir::new().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let project = base.join("proj");
        fs::create_dir(&project).unwrap();
        crate::launcher_init::prepare(&project, "claude", false).unwrap();
        let file = crate::state_root::path(&project, "project.yaml");
        let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        v["language"] = serde_json::json!({"user_chat": "ko"});
        fs::write(&file, serde_json::to_vec(&v).unwrap()).unwrap();

        let sub = project.join("src/deep");
        fs::create_dir_all(&sub).unwrap();
        assert_eq!(profile_chat(&sub, None).as_deref(), Some("ko"));
        assert_eq!(profile_chat(&project, None).as_deref(), Some("ko"));
        // HOME is never read as a project, even when it holds one.
        assert_eq!(profile_chat(&project, Some(&project)), None);

        // A nested repository without a profile is its own project: the walk stops there.
        let nested = project.join("vendor/other");
        fs::create_dir_all(nested.join(".git")).unwrap();
        assert_eq!(profile_chat(&nested, None), None);

        // An unreadable profile is nothing, not an error.
        fs::write(&file, b"not json").unwrap();
        assert_eq!(profile_chat(&sub, None), None);
    }

    /// SPEC-20261210-tty-success-text: the success text of a result full of scalars, with
    /// null and empty string, array and object values skipped.
    #[test]
    fn the_success_text_renders_scalars_and_skips_empties() {
        let p = crate::ui::Painter::plain();
        let text = success_text(
            "key.which",
            &serde_json::json!({"provider": "glm", "value_shown": false, "count": 3,
                "empty": "", "missing": null, "none": []}),
            &p,
            80,
        );
        assert_eq!(
            text,
            "* key-which\n  provider: glm\n  value_shown: false\n  count: 3"
        );
    }

    /// Arrays of scalars join on one line, an object flattens one level into dotted keys,
    /// and a deeper container becomes a count.
    #[test]
    fn the_success_text_flattens_one_level_and_counts_deeper_ones() {
        let p = crate::ui::Painter::plain();
        let text = success_text(
            "x.plan",
            &serde_json::json!({"names": ["a", "b"],
                "outer": {"a": "x", "deep": {"b": 1}, "gone": null},
                "mixed": [[1], [2]]}),
            &p,
            80,
        );
        assert_eq!(
            text,
            "* x-plan\n  names: a, b\n  outer.a: x\n  outer.deep: <1 item>\n  mixed: <2 items>"
        );
    }

    /// An array of objects is a column table: the union of the keys as heads, one row per
    /// object, widths by display cells (so a two-cell Hangul name pads like a four-letter
    /// one).
    #[test]
    fn the_success_text_renders_an_array_of_objects_as_a_table() {
        let p = crate::ui::Painter::plain();
        let text = success_text(
            "card",
            &serde_json::json!({"cards": [
                {"name": "한글", "state": "draft"},
                {"name": "C-2", "state": "open", "extra": "e"}]}),
            &p,
            80,
        );
        let want = "* card\n  cards:\n    name  state  extra\n    한글  draft\n    C-2   open   e";
        assert_eq!(text, want);
    }

    /// Past fifty rows the table is counted, not listed: fifty rows and the `MoreRows`
    /// wording as the tail.
    #[test]
    fn the_success_text_counts_rows_past_fifty() {
        let p = crate::ui::Painter::plain();
        let rows: Vec<serde_json::Value> = (0..51)
            .map(|i| serde_json::json!({"name": format!("f{i}")}))
            .collect();
        let text = success_text("x.apply", &serde_json::json!({"items": rows}), &p, 80);
        assert_eq!(
            text.lines()
                .filter(|l| l.trim_start().starts_with('f'))
                .count(),
            50
        );
        assert!(text.contains("... 1 more"), "{text}");
    }

    /// A narrow table shrinks its columns together so every line stays within the columns.
    #[test]
    fn the_success_text_fits_a_narrow_table() {
        let p = crate::ui::Painter::plain();
        let text = success_text(
            "card",
            &serde_json::json!({"cards": [
                {"name": "very-long-card-name-here", "state": "draft"},
                {"name": "C-2", "state": "open"}]}),
            &p,
            20,
        );
        for line in text.lines() {
            assert!(width(line) <= 20, "{line:?} is {} cells", width(line));
        }
        assert!(text.contains("..."), "{text}");
    }

    /// `next` and `next_actions` become `next:` lines, and the `apply_command` +
    /// `plan_digest` pair renders the apply block instead of body lines; a `plan_digest`
    /// without its `apply_command` stays an ordinary body line.
    #[test]
    fn the_success_text_renders_next_and_the_apply_digest_pair() {
        let p = crate::ui::Painter::plain();
        let text = success_text(
            "x.plan",
            &serde_json::json!({"next": "check the ledger", "next_actions": ["a", "b"],
                "plan_digest": "sha256:abc"}),
            &p,
            80,
        );
        assert_eq!(
            text,
            "* x-plan\n  plan_digest: sha256:abc\n-> next: check the ledger\n-> next: a\n-> next: b"
        );
        let text = success_text(
            "x.plan",
            &serde_json::json!({"apply_command": "x-apply", "plan_digest": "sha256:abc"}),
            &p,
            80,
        );
        assert_eq!(
            text,
            "* x-plan\n-> next: moai x-apply <same arguments>\n  --plan-digest sha256:abc"
        );
    }

    /// An empty or null result reads as the title and the done wording alone.
    #[test]
    fn an_empty_result_reads_the_title_and_done() {
        let p = crate::ui::Painter::plain();
        assert_eq!(
            success_text("x.apply", &serde_json::json!({}), &p, 80),
            "* x-apply\ndone"
        );
        assert_eq!(
            success_text("x.apply", &serde_json::json!(null), &p, 80),
            "* x-apply\ndone"
        );
    }

    /// The no-brace property: the layout adds no brace and never quotes a value, under the
    /// plain painter and under a colored one alike, so the screen never reads as JSON.
    #[test]
    fn the_success_text_never_reads_as_json() {
        let value = serde_json::json!({"provider": "glm", "keys": ["a", "b"], "cards": [
            {"name": "C-1", "state": "draft"}], "next": "run key-list",
            "deep": {"x": {"y": 1}}});
        for p in [
            crate::ui::Painter::plain(),
            crate::ui::Painter {
                color: true,
                unicode: true,
                lang: Lang::En,
            },
        ] {
            let text = success_text("key.list", &value, &p, 80);
            assert!(!text.contains('{'), "{text}");
            assert!(!text.contains('"'), "{text}");
        }
    }

    /// The plain painter keeps the success text all-ASCII with no escape anywhere.
    #[test]
    fn the_plain_painter_keeps_the_success_text_ascii() {
        let p = crate::ui::Painter::plain();
        let value = serde_json::json!({"provider": "glm", "keys": ["a", "b"], "cards": [
            {"name": "C-1", "state": "draft"}, {"name": "C-2", "state": "open"}],
            "next": "run key-list", "deep": {"x": {"y": 1}}});
        let text = success_text("key.list", &value, &p, 60);
        assert!(text.chars().all(|c| c.is_ascii()), "{text}");
        assert!(!text.contains('\x1b'), "{text}");
    }
}
