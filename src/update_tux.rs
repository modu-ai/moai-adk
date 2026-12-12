//! `moai update` for a person at a terminal (Issue #2894, leader decision D3-U on #2799 D3).
//!
//! When stdout is a terminal and `--json` is not given, `moai update` shows these screens
//! instead of the JSON envelope; a pipe, a host tool, a skill or a lane still gets the envelope
//! byte for byte. The screens are drawn from the same `update.run` result the envelope carries,
//! so the two can never say different things. Layout follows the Mole survey (#2894
//! 6873522840): a `◆ MoAI update` head with a muted context line, a blank line and a bold
//! heading per stage, two-space indented rows, a symbol *and* a word on every row (never color
//! alone), counts after a `·`, one "all up to date" screen, `[y/N]` with no as the default.
//!
//! Every text taken from the result goes through [`crate::ui::visible`] (#2818 B1), so a file
//! or reason cannot move the cursor or retitle the window. Lines are cut to the terminal width
//! by display cells (Korean takes two).

use crate::ui::{visible, Painter, Token};
use crate::ui_text::Lang;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

mod tidy;

/// What happened to the question on this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Not asked: nothing to write, or no terminal to answer on.
    NotAsked,
    /// Answered yes; the result is the applied one.
    Yes,
    /// Answered no (or Enter, end of input): nothing was written.
    No,
    /// Answered yes, but the plan changed before the write: refused, and the result is a new
    /// preview.
    Stale,
}

/// The MoAI project the command runs in, for its line (U item 7, 7b). Read only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub path: String,
    /// `Some(n)`: the project still has the Go-generation `.moai/`, with `n` entries the move
    /// would carry (`go-state-plan`); `None`: a project of this generation, whose settings the
    /// session's `/moai update` checks (`moai update` does not plan project files).
    pub go_items: Option<usize>,
}

impl Project {
    /// The folder name shown in the end block.
    fn name(&self) -> &str {
        self.path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or(&self.path)
    }
}

/// How to draw: the painter (color, symbols, language), the width in cells, the HOME shown as
/// `~`, and the project line.
#[derive(Clone, Debug)]
pub struct View {
    pub painter: Painter,
    pub width: usize,
    pub home: String,
    pub project: Option<Project>,
}

// --- the process-wide switch -------------------------------------------------------------

static HUMAN: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicU8 = AtomicU8::new(0);

/// Set once by `main` before the command runs: draw screens instead of the envelope.
pub fn set_human(on: bool) {
    HUMAN.store(on, Ordering::SeqCst);
}

pub fn human() -> bool {
    HUMAN.load(Ordering::SeqCst)
}

/// Recorded by the question; read back when the result is drawn.
pub fn set_asked(a: Asked) {
    ASKED.store(
        match a {
            Asked::NotAsked => 0,
            Asked::Yes => 1,
            Asked::No => 2,
            Asked::Stale => 3,
        },
        Ordering::SeqCst,
    );
}

pub fn asked() -> Asked {
    match ASKED.load(Ordering::SeqCst) {
        1 => Asked::Yes,
        2 => Asked::No,
        3 => Asked::Stale,
        _ => Asked::NotAsked,
    }
}

// --- the closing notice (SPEC-20261208-star-notice) ----------------------------------------

thread_local! {
    /// The notice language of this thread: one of `ko`, `ja`, `zh`, `en`. None: no notice.
    static NOTICE_LANGUAGE: std::cell::Cell<Option<&'static str>> =
        const { std::cell::Cell::new(None) };
    /// The apply of this thread passed over a file the result does not name.
    static LEFT_IN_PLACE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Where the closing notice starts in the last screen text of this thread.
    static NOTICE_AT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Prints a screen text. Where the text carries the closing notice, the participation question
/// (SPEC-20261208-improvement-participation REQ-2, REQ-26) is asked just before it, when the run
/// is a person's and no answer is recorded yet.
pub fn show(text: &str) {
    use std::io::Write;
    let at = NOTICE_AT
        .with(std::cell::Cell::get)
        .filter(|i| text.is_char_boundary(*i));
    let (Some(at), Some(code)) = (at, NOTICE_LANGUAGE.with(std::cell::Cell::get)) else {
        print!("{text}");
        return;
    };
    print!("{}", &text[..at]);
    let args: Vec<String> = std::env::args().collect();
    let person = crate::participation::Run::of_this_process(&args, false).interactive();
    if let (true, Ok(home)) = (person, crate::key_vault::home()) {
        if crate::participation::consent_wanted(&home) {
            println!();
            let stdin = std::io::stdin();
            let mut out = std::io::stdout();
            crate::participation::ask_consent(&home, code, &mut stdin.lock(), &mut out);
            let _ = out.flush();
        }
    }
    print!("{}", &text[at..]);
}

/// The notice language a language tag stands for: the part before the first `-`, `_`, `.` or
/// `@` picks `ko`, `ja` or `zh`; every other tag is English (REQ-7).
fn notice_code(tag: &str) -> &'static str {
    let primary = tag
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match primary.as_str() {
        "ko" => "ko",
        "ja" => "ja",
        "zh" => "zh",
        _ => "en",
    }
}

/// The language of the closing notice for this thread; no value, no notice.
pub fn set_notice_language(code: Option<&str>) {
    NOTICE_LANGUAGE.with(|c| c.set(code.map(notice_code)));
}

/// The apply of this thread passed over a file in conflict or a blocked place.
pub fn set_left_in_place(on: bool) {
    LEFT_IN_PLACE.with(|c| c.set(on));
}

/// The language of the notice (REQ-11): the first of `MOAI_LANG`, the project's
/// `language.user_chat`, the conversation language recorded in `home` and the locale
/// (`LC_ALL`, `LC_MESSAGES`, `LANG`) that has a value. Reads only; an empty value is no value,
/// and a value of an unsupported language gives English without asking the next source.
pub fn notice_language(
    var: &dyn Fn(&str) -> Option<String>,
    cwd: &std::path::Path,
    home: &std::path::Path,
) -> &'static str {
    let set = |name: &str| var(name).filter(|v| !v.is_empty());
    if let Some(tag) = set("MOAI_LANG") {
        return notice_code(&tag);
    }
    let home_known = !home.as_os_str().is_empty();
    if let Some(tag) =
        crate::ui_text::profile_chat(cwd, home_known.then_some(home)).filter(|tag| !tag.is_empty())
    {
        return notice_code(&tag);
    }
    if home_known {
        if let Some(tag) = crate::language::home_conversation(home) {
            return notice_code(&tag);
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(set)
        .map_or("en", |tag| notice_code(&tag))
}

/// The four lines of the notice: a sentence that points to the documentation, its address, a
/// sentence that asks for a GitHub star and the repository address (REQ-6, REQ-7).
pub const NOTICE_DOCS_URL: &str = "https://adk.mo.ai.kr";
pub const NOTICE_STAR_URL: &str = "https://github.com/modu-ai/moai-adk";

fn notice_lines(code: &str) -> [&'static str; 4] {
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
    [docs, NOTICE_DOCS_URL, star, NOTICE_STAR_URL]
}

/// Whether the screen of `v` ends with nothing left to do: no command still to confirm, nothing
/// held back by the backup folder, no model step that failed and no file the apply passed over
/// without naming it (REQ-4). A file in conflict is a row of the screen, so the rows and the
/// head of each screen decide the rest.
fn nothing_waits(v: &Value) -> bool {
    let flag_waits =
        |key: &str, result: &str| v[key]["apply_flag"].as_str().is_some() && v[result].is_null();
    let backup_blocked = [&v["plan"]["hosts"], &v["routing"]["hosts"]]
        .into_iter()
        .filter_map(|list| list.as_array())
        .flatten()
        .any(|h| {
            h["backup_blocked"]
                .as_array()
                .is_some_and(|b| !b.is_empty())
        });
    !(flag_waits("cleanup", "cleanup_result")
        || flag_waits("home", "home_result")
        || flag_waits("switch", "switch_result")
        || flag_waits("go_aside", "go_aside_result")
        || flag_waits("git_hooks", "git_hooks_result")
        || tidy::waiting(v)
        || backup_blocked
        || v["models"]["state"].as_str() == Some("error")
        || !(cleanup_ok(v) && home_ok(v) && switch_ok(v) && git_hooks_ok(v) && tidy::ok(v))
        || LEFT_IN_PLACE.with(std::cell::Cell::get))
}

// --- words ---------------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum W {
    Installed,
    Package,
    /// The state folder's execution link names a version folder; when it is not the running
    /// build, that side is named as the link, not as the installed one
    /// (SPEC-20261202-update-install-inspect-output REQ-1).
    Link,
    NotInstalled,
    ProjectWord,
    Checking,
    Changes,
    Applying,
    Skills,
    Agents,
    Routing,
    /// The preview counts line's labels: what each number counts
    /// (SPEC-20261202-update-install-inspect-output REQ-6).
    Checked,
    Folders,
    Style,
    BinNames,
    Hooks,
    UpToDate,
    ToUpdate,
    New,
    Conflict,
    Skipped,
    Notice,
    Blocked,
    OutsideLayout,
    NoHookSet,
    NotGitTree,
    AllUpToDate,
    NotWritten,
    NextConfirm,
    StaleRefused,
    Done,
    Partial,
    Revert,
    Reload,
    SameAs,
    More,
    GoPending,
    ProjectNext,
    ThisFolder,
    GoWaiting,
    SessionChecks,
    Changed,
    KeptMine,
    Linked,
    LinkedFile,
    LinkedNote,
    NotLinked,
    NoCopyHere,
    ReferenceNote,
    Cleanup,
    Archive,
    Keep,
    CleanupNext,
    Cleaned,
    CleanupFailed,
    Home,
    Retire,
    HomeNext,
    ConflictNext,
    FlowRuleBackup,
    FlowRuleFolder,
    BackupBlocked,
    HostBackup,
    ToAdopt,
    ToRemove,
    Adopted,
    Held,
    ModelSaved,
    ModelLeft,
    ModelDeclined,
    ModelCancelled,
    ModelProblem,
    Retired,
    HomeFailed,
    Switch,
    SwitchReplace,
    SwitchLeft,
    SwitchHeld,
    SwitchNext,
    SwitchDone,
    SwitchReverted,
    SwitchFailed,
    GitHooks,
    GitHooksNext,
    GitHooksDone,
    GitHooksFailed,
    Keys,
    KeyImport,
    KeyInVault,
    KeyKeep,
    Remaining,
    RemainingNext,
    HeldParts,
    NotMatching,
}

/// Whether a confirmed cleanup, when there is one, ended committed.
fn cleanup_ok(v: &Value) -> bool {
    let r = &v["cleanup_result"];
    r.is_null() || r["state"].as_str() == Some("committed")
}

/// Whether a confirmed home part (#2871 U2b), when there is one, ended committed.
fn home_ok(v: &Value) -> bool {
    let r = &v["home_result"];
    r.is_null() || (r["state"].as_str() == Some("applied") && r["journal_state"] == "committed")
}

/// Whether a confirmed switch part (C-33 S3), when there is one, ended applied.
fn switch_ok(v: &Value) -> bool {
    let r = &v["switch_result"];
    r.is_null() || r["state"].as_str() == Some("applied")
}

/// A git-hook step that ran must have applied; one that did not finish makes the run partial.
fn git_hooks_ok(v: &Value) -> bool {
    let r = &v["git_hooks_result"];
    r.is_null() || r["state"].as_str() == Some("applied")
}

fn w(lang: Lang, word: W) -> &'static str {
    use W::*;
    let ko = lang == Lang::Ko;
    match word {
        Installed => {
            if ko {
                "설치본"
            } else {
                "installed"
            }
        }
        Package => {
            if ko {
                "패키지"
            } else {
                "package"
            }
        }
        Link => {
            if ko {
                "링크"
            } else {
                "link"
            }
        }
        NotInstalled => {
            if ko {
                "없음"
            } else {
                "none"
            }
        }
        ProjectWord => {
            if ko {
                "프로젝트"
            } else {
                "project"
            }
        }
        Checking => {
            if ko {
                "검사"
            } else {
                "Checking"
            }
        }
        Changes => {
            if ko {
                "바뀔 것"
            } else {
                "Changes"
            }
        }
        Applying => {
            if ko {
                "적용"
            } else {
                "Applied"
            }
        }
        Skills => {
            if ko {
                "스킬"
            } else {
                "skills"
            }
        }
        Agents => {
            if ko {
                "에이전트"
            } else {
                "agents"
            }
        }
        Routing => {
            if ko {
                "라우팅"
            } else {
                "routing"
            }
        }
        Checked => {
            if ko {
                "검사"
            } else {
                "checked"
            }
        }
        Folders => {
            if ko {
                "폴더"
            } else {
                "folders"
            }
        }
        Style => {
            if ko {
                "출력 스타일"
            } else {
                "output style"
            }
        }
        BinNames => {
            if ko {
                "실행 파일 이름"
            } else {
                "command names"
            }
        }
        Hooks => "hooks",
        Keys => {
            if ko {
                "키"
            } else {
                "keys"
            }
        }
        KeyImport => {
            if ko {
                "금고로 가져오기(원본 유지)"
            } else {
                "import into the vault (original kept)"
            }
        }
        KeyInVault => {
            if ko {
                "이미 금고에 있음"
            } else {
                "already in the vault"
            }
        }
        KeyKeep => {
            if ko {
                "그대로 둠"
            } else {
                "keep"
            }
        }
        Remaining => {
            if ko {
                "남은 부분"
            } else {
                "left to apply"
            }
        }
        HeldParts => {
            if ko {
                "충돌로 남은 부분"
            } else {
                "left in conflict"
            }
        }
        RemainingNext => {
            if ko {
                "원인을 고친 뒤 moai update 를 다시 실행하면 남은 부분만 이어서 적용해요"
            } else {
                "Fix the cause and run moai update again: it applies only what is left"
            }
        }
        NotMatching => {
            if ko {
                "쓴 뒤 다시 읽은 내용이 달라요"
            } else {
                "read back differently from what was written"
            }
        }
        UpToDate => {
            if ko {
                "최신"
            } else {
                "up to date"
            }
        }
        ToUpdate => {
            if ko {
                "갱신"
            } else {
                "to update"
            }
        }
        New => {
            if ko {
                "새로"
            } else {
                "new"
            }
        }
        Conflict => {
            if ko {
                "충돌"
            } else {
                "conflict"
            }
        }
        Skipped => {
            if ko {
                "건너뜀"
            } else {
                "skipped"
            }
        }
        Notice => {
            if ko {
                "알림"
            } else {
                "notice"
            }
        }
        Blocked => {
            if ko {
                "막힘"
            } else {
                "blocked"
            }
        }
        OutsideLayout => {
            if ko {
                "버전 폴더 밖에서 실행 중"
            } else {
                "running outside the version folders"
            }
        }
        NoHookSet => {
            if ko {
                "이 프로젝트에 MoAI hook 없음"
            } else {
                "no MoAI hook set in this project"
            }
        }
        NotGitTree => {
            if ko {
                "git 작업 트리 밖이에요"
            } else {
                "not inside a git work tree"
            }
        }
        AllUpToDate => {
            if ko {
                "모두 최신이에요"
            } else {
                "Everything is up to date"
            }
        }
        NotWritten => {
            if ko {
                "쓰지 않았어요."
            } else {
                "Nothing was written."
            }
        }
        NextConfirm => {
            if ko {
                "다음: 터미널에서 다시 실행해 답하거나"
            } else {
                "next: run it again in a terminal to answer, or"
            }
        }
        StaleRefused => {
            if ko {
                "확인 사이에 계획이 바뀌어 쓰지 않았어요 — 새 미리보기예요"
            } else {
                "The plan changed after the preview; nothing was written — here is the new one"
            }
        }
        Done => {
            if ko {
                "다 바꿨어요"
            } else {
                "Done"
            }
        }
        Partial => {
            if ko {
                "일부만 바꿨어요"
            } else {
                "Partly applied"
            }
        }
        Revert => {
            if ko {
                "되돌리기"
            } else {
                "revert"
            }
        }
        Reload => {
            if ko {
                "실행 중인 세션은 /reload 가 필요해요"
            } else {
                "running sessions need /reload"
            }
        }
        SameAs => {
            if ko {
                "같은 파일"
            } else {
                "the same files"
            }
        }
        More => {
            if ko {
                "외"
            } else {
                "more"
            }
        }
        GoPending => {
            if ko {
                "아직 이전 전(Go 세대) — 옮길 항목"
            } else {
                "not moved yet (Go generation) — items to move:"
            }
        }
        ProjectNext => {
            if ko {
                // A no-break space keeps each command on one line when the sentence wraps.
                "다음: 기존 프로젝트는 각 프로젝트의 세션에서 /moai\u{a0}update 를 실행해 프로젝트 설정을 꼭 업데이트하세요."
            } else {
                "Next: in each existing project, run /moai\u{a0}update in a session there to update the project's settings."
            }
        }
        ThisFolder => {
            if ko {
                "이 폴더"
            } else {
                "this folder"
            }
        }
        GoWaiting => {
            if ko {
                "Go 세대 · 이전 대기"
            } else {
                "Go generation · waiting to move:"
            }
        }
        SessionChecks => {
            if ko {
                "MoAI 프로젝트 · 설정 확인은 세션의 /moai update 가 해요"
            } else {
                "MoAI project · the session's /moai update checks its settings"
            }
        }
        Changed => {
            if ko {
                "바뀜"
            } else {
                "changed"
            }
        }
        KeptMine => {
            if ko {
                "내 것 유지"
            } else {
                "kept"
            }
        }
        Linked => {
            if ko {
                "연결"
            } else {
                "link"
            }
        }
        LinkedFile => {
            if ko {
                "링크로 이어짐(같은 파일)"
            } else {
                "linked"
            }
        }
        LinkedNote => {
            if ko {
                "(이 프로필은 링크로 읽어요)"
            } else {
                "(this folder is read through a link)"
            }
        }
        NotLinked => {
            if ko {
                "링크 안 됨"
            } else {
                "not linked"
            }
        }
        NoCopyHere => {
            if ko {
                "moai는 기본 폴더에 사본 하나만 두고 이 폴더에는 쓰지 않아요"
            } else {
                "moai keeps one copy in the default folder and writes none in this folder"
            }
        }
        ReferenceNote => {
            if ko {
                "<reference> 자리에는 되돌리기를 허락한 근거를 적어요"
            } else {
                "<reference> is the note that records who allowed the revert"
            }
        }
        Cleanup => {
            if ko {
                "정리(Go 남은 것)"
            } else {
                "cleanup (Go leftovers)"
            }
        }
        Archive => {
            if ko {
                "보관"
            } else {
                "to archive"
            }
        }
        Keep => {
            if ko {
                "유지"
            } else {
                "kept"
            }
        }
        CleanupNext => {
            if ko {
                "정리는 따로 확인해요:"
            } else {
                "the cleanup is confirmed on its own:"
            }
        }
        Cleaned => {
            if ko {
                "정리했어요 — 보관"
            } else {
                "Cleaned up — archived:"
            }
        }
        CleanupFailed => {
            if ko {
                "정리가 끝나지 않았어요"
            } else {
                "Cleanup did not finish"
            }
        }
        Home => {
            if ko {
                "Go 항목(~/.moai)"
            } else {
                "Go items (~/.moai)"
            }
        }
        Retire => {
            if ko {
                "이동"
            } else {
                "to retire"
            }
        }
        HomeNext => {
            if ko {
                "Go 항목은 따로 확인해요:"
            } else {
                "the Go items are retired on their own:"
            }
        }
        ConflictNext => {
            if ko {
                "충돌한 파일은 백업을 만든 뒤 패키지 파일로 바꿀 수 있어요(선택):"
            } else {
                "the conflicting files can be replaced after a backup (optional):"
            }
        }
        FlowRuleBackup => {
            if ko {
                "옛 flow 규칙 파일을 지웠어요 — 백업:"
            } else {
                "Removed the earlier flow rule file — backup:"
            }
        }
        FlowRuleFolder => {
            if ko {
                "남은 빈 폴더도 치웠어요:"
            } else {
                "Removed the empty folder it left:"
            }
        }
        BackupBlocked => {
            if ko {
                "백업 폴더를 쓸 수 없어요 — 하지 않은 일:"
            } else {
                "Backup folder unusable — left undone:"
            }
        }
        HostBackup => {
            if ko {
                "바꾸기 전에 만든 백업 폴더:"
            } else {
                "Backup folder made before the update wrote:"
            }
        }
        ToRemove => {
            if ko {
                "제거"
            } else {
                "to remove"
            }
        }
        ToAdopt => {
            if ko {
                "기록 예정"
            } else {
                "to adopt"
            }
        }
        Adopted => {
            if ko {
                "기록함"
            } else {
                "adopted"
            }
        }
        Held => {
            if ko {
                "보류"
            } else {
                "held"
            }
        }
        ModelSaved => {
            if ko {
                "모델 설정을 저장했어요"
            } else {
                "Model settings saved"
            }
        }
        ModelLeft => {
            if ko {
                "모델 설정은 그대로예요"
            } else {
                "Model settings left as they were"
            }
        }
        ModelDeclined => {
            if ko {
                "모델 설정을 저장하지 않았어요"
            } else {
                "Model settings not saved"
            }
        }
        ModelCancelled => {
            if ko {
                "모델 질문을 취소했어요 — 저장한 것은 없어요"
            } else {
                "Model questions cancelled — nothing saved"
            }
        }
        ModelProblem => {
            if ko {
                "모델 설정 문제"
            } else {
                "Model settings problem"
            }
        }
        Retired => {
            if ko {
                "옮겼어요 — 날짜 백업으로"
            } else {
                "Retired — moved to a dated backup:"
            }
        }
        HomeFailed => {
            if ko {
                "Go 항목 옮기기가 끝나지 않았어요"
            } else {
                "Retiring the Go items did not finish"
            }
        }
        Switch => {
            if ko {
                "moai 전환 스크립트"
            } else {
                "moai switch script"
            }
        }
        SwitchReplace => {
            if ko {
                "Rust 런처 링크로 바꿔요 · 옛 파일은 moai.before-<UTC> 로 남겨요"
            } else {
                "→ a link to the Rust launcher · the old script is kept as moai.before-<UTC>"
            }
        }
        SwitchLeft => {
            if ko {
                "건드리지 않아요 — 아는 스크립트가 아니에요"
            } else {
                "left as it is — not a script this update knows"
            }
        }
        SwitchHeld => {
            if ko {
                "기다려요 — 이 빌드가 상태 폴더의 versions/<v>/bin/ 안에 없어요. 그쪽에 설치하고 미리보기를 다시 하세요"
            } else {
                "waits — this build is not inside the state folder's versions/<v>/bin/, so no launcher link can be made; install it there, then preview again"
            }
        }
        SwitchNext => {
            if ko {
                "전환 스크립트는 따로 확인해요:"
            } else {
                "the switch script is replaced by a link on its own:"
            }
        }
        SwitchDone => {
            if ko {
                "전환 스크립트를 Rust 런처 링크로 바꿨어요 — 옛 파일:"
            } else {
                "Switch script replaced by a link to the Rust launcher — the old file:"
            }
        }
        SwitchReverted => {
            if ko {
                "전환 스크립트를 저장해 둔 옛 파일로 되돌렸어요"
            } else {
                "Switch script put back from the saved old file"
            }
        }
        SwitchFailed => {
            if ko {
                "전환 스크립트 바꾸기가 끝나지 않았어요"
            } else {
                "Replacing the switch script did not finish"
            }
        }
        GitHooks => {
            if ko {
                "git 훅"
            } else {
                "git hooks"
            }
        }
        GitHooksNext => {
            if ko {
                "git 훅은 따로 확인해요:"
            } else {
                "the git hooks are confirmed on their own:"
            }
        }
        GitHooksDone => {
            if ko {
                "git 훅을 바꿨어요 — 은퇴 보관:"
            } else {
                "Git hooks applied — the retire record:"
            }
        }
        GitHooksFailed => {
            if ko {
                "git 훅 바꾸기가 끝나지 않았어요"
            } else {
                "Applying the git hooks did not finish"
            }
        }
    }
}

/// `n` with its unit word: `3개` / `3`.
fn count(lang: Lang, n: usize) -> String {
    if lang == Lang::Ko {
        format!("{n}개")
    } else {
        n.to_string()
    }
}

/// `word n` in the language's order: `최신 28개`, `28 up to date`.
fn counted(lang: Lang, word: W, n: usize) -> String {
    if lang == Lang::Ko {
        format!("{} {}", w(lang, word), count(lang, n))
    } else {
        format!("{n} {}", w(lang, word))
    }
}

/// The label of a part the run receipt names.
fn part_label(lang: Lang, part: &str) -> String {
    let word = match part {
        "skills" => W::Skills,
        "agents" => W::Agents,
        "routing" => W::Routing,
        "style" => W::Style,
        "bin_names" => W::BinNames,
        "hooks" => W::Hooks,
        "keys" => W::Keys,
        "cleanup" => W::Cleanup,
        "home" => W::Home,
        "switch" => W::Switch,
        "git_hooks" => W::GitHooks,
        other => return other.to_string(),
    };
    w(lang, word).to_string()
}

// --- rows ----------------------------------------------------------------------------------

/// The state a row shows: a symbol and a word, never color alone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Mark {
    Ok,
    Skip,
    Update,
    Warn,
    Error,
}

fn mark(p: &Painter, m: Mark) -> String {
    match m {
        Mark::Ok => p.mark(Token::Ok),
        Mark::Warn => p.mark(Token::Warn),
        Mark::Error => p.mark(Token::Error),
        Mark::Update => p.paint(Token::Info, if p.unicode { "↑" } else { "^" }),
        Mark::Skip => p.paint(Token::Muted, if p.unicode { "–" } else { "-" }),
    }
}

struct Row {
    mark: Mark,
    label: String,
    text: String,
}

/// The row label and reason of one `skipped` entry. The label is the part and the host, on the
/// preview and the apply screens alike; the reason keeps the command's text, with the HOME
/// prefix folded for the screen (SPEC-20261202-update-install-inspect-output REQ-4).
fn skipped_row(lang: Lang, s: &Value, home: &str) -> (String, String) {
    let part = s["part"].as_str().unwrap_or("");
    let host = s["host"].as_str().unwrap_or("");
    let label = format!("{part} {host}").trim().to_string();
    let reason = fold_home(home, s["reason"].as_str().unwrap_or(""));
    (label, format!("{}: {reason}", w(lang, W::Skipped)))
}

/// One row of the `notices` list (SPEC-20261122-output-style-install-checks): something to
/// know that is no skipped write, with its own word and a warning mark.
fn notice_rows(lang: Lang, v: &Value, home: &str) -> Vec<Row> {
    v["notices"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|n| {
            let part = n["part"].as_str().unwrap_or("");
            let host = n["host"].as_str().unwrap_or("");
            // A notice that says it carries no warning (the `claude_folders` notice of a plain
            // setup) is information, not a warning mark.
            let mark = if n["warning"] == serde_json::json!(false) {
                Mark::Ok
            } else {
                Mark::Warn
            };
            row(
                mark,
                format!("{part} {host}").trim().to_string(),
                format!(
                    "{}: {}",
                    w(lang, W::Notice),
                    fold_home(home, n["reason"].as_str().unwrap_or(""))
                ),
            )
        })
        .collect()
}

fn row(mark: Mark, label: String, text: String) -> Row {
    Row { mark, label, text }
}

/// Counts of a file list's `action`s: (unchanged, create, update, conflict, other blocked).
fn tally(files: &[Value]) -> (usize, usize, usize, usize, usize) {
    let mut t = (0, 0, 0, 0, 0);
    for f in files {
        match f["action"].as_str().unwrap_or("") {
            "unchanged" => t.0 += 1,
            "create" | "append" | "merge" | "set" => t.1 += 1,
            "update" | "replace" | "replace_copy" | "retire" => t.2 += 1,
            "conflict" => t.3 += 1,
            // Counted on its own by the skill rows (`removed_count`), never as "other".
            "remove" => {}
            _ => t.4 += 1,
        }
    }
    t
}

/// How many files of a plan's list a confirmed update moves into the backup folder because the
/// new package dropped them (SPEC-20261207-update-output D-4).
fn removed_count(files: &[Value]) -> usize {
    files
        .iter()
        .filter(|f| f["action"].as_str() == Some("remove"))
        .count()
}

fn tally_text(lang: Lang, t: (usize, usize, usize, usize, usize)) -> (Mark, String) {
    let mut parts = Vec::new();
    if t.0 > 0 {
        parts.push(counted(lang, W::UpToDate, t.0));
    }
    if t.1 > 0 {
        parts.push(counted(lang, W::New, t.1));
    }
    if t.2 > 0 {
        parts.push(counted(lang, W::ToUpdate, t.2));
    }
    if t.3 > 0 {
        parts.push(counted(lang, W::Conflict, t.3));
    }
    if t.4 > 0 {
        parts.push(counted(lang, W::Skipped, t.4));
    }
    let mark = if t.3 > 0 || t.4 > 0 {
        Mark::Warn
    } else if t.1 + t.2 > 0 {
        Mark::Update
    } else {
        Mark::Ok
    };
    (mark, parts.join(" · "))
}

/// The labels of the rows still open — in conflict, skipped for a reason that is not a plain note,
/// or blocked — once each, in the order the rows are shown.
/// `label` added to `open` once: the layer the end screen drew as a warning.
fn note_open(open: &mut Vec<String>, label: &str) {
    if !open.iter().any(|l| l == label) {
        open.push(label.to_string());
    }
}

fn open_labels(rows: &[Row]) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for r in rows
        .iter()
        .filter(|r| matches!(r.mark, Mark::Warn | Mark::Error))
    {
        if !labels.contains(&r.label) {
            labels.push(r.label.clone());
        }
    }
    labels
}

/// The `file: key = value` rows of the style targets that change something: one per key of the
/// plan's `keys`, in its order. A target that is `unchanged` writes no key and shows none. A
/// string value is shown as its text; any other value as JSON.
fn style_key_rows(lang: Lang, targets: &[Value]) -> Vec<Row> {
    let mut rows = Vec::new();
    for t in targets
        .iter()
        .filter(|t| t["action"].as_str() != Some("unchanged"))
    {
        let file = t["path"].as_str().unwrap_or("");
        let file = file.rsplit('/').next().unwrap_or(file);
        for k in t["keys"].as_array().into_iter().flatten() {
            let value = match &k["value"] {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            rows.push(row(
                Mark::Update,
                w(lang, W::Style).into(),
                format!("{file}: {} = {value}", k["key"].as_str().unwrap_or("")),
            ));
        }
    }
    rows
}

fn blocked_row(lang: Lang, label: String, reason: &Value, home: &str) -> Row {
    let reason = reason.as_str().unwrap_or("");
    row(
        Mark::Error,
        label,
        format!("{}: {}", w(lang, W::Blocked), fold_home(home, reason)),
    )
}

/// The next action a routing or agents conflict row shows (REQ-4, D-5): the apply command when
/// the host carries a conflict-replace flag for that file (the agents and the rules layers carry
/// one since SPEC-20261207-update-conflict-replace; their rows hand in the host only when the
/// offer names the row's file), else the manual guidance. That guidance ends in the compare
/// command `diff` against the new file's folded path (SPEC-20261205-update-conflict-visibility
/// D-3); the row already names the conflicting file's folded path in front of it, and the screen
/// pins count one occurrence of the file per row, so the command carries the new file alone.
fn conflict_next_text(lang: Lang, host: &Value, digest: &str, new_file: &str) -> String {
    if let Some(flag) = host["conflict_replace"]["apply_flag"]
        .as_str()
        .filter(|f| !f.is_empty())
    {
        return format!("moai update --confirm {digest} {flag}");
    }
    if lang == Lang::Ko {
        format!("해결하려면 내 파일과 새 파일을 비교해 하나를 고르세요: diff {new_file}")
    } else {
        format!("to resolve, compare yours with the new file and keep one: diff {new_file}")
    }
}

/// What an agents or rules row hands to [`conflict_next_text`] (SPEC-20261207-update-conflict-
/// replace REQ-7): the host when its `conflict_replace` offer names a file for which `named`
/// answers true, else an empty value, so a conflict the offer leaves out keeps its `diff`
/// guidance (a flat agent file, a rules file that is a link).
fn offer_host(host: &Value, named: impl Fn(&str) -> bool) -> &Value {
    static NO_OFFER: Value = Value::Null;
    let offered = host["conflict_replace"]["files"]
        .as_array()
        .is_some_and(|files| files.iter().any(|f| f["path"].as_str().is_some_and(&named)));
    if offered {
        host
    } else {
        &NO_OFFER
    }
}

/// The `검사` rows of a preview, one per layer (skills per host).
fn preview_rows(v: &Value, lang: Lang, home: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for h in v["plan"]["hosts"].as_array().into_iter().flatten() {
        let label = format!(
            "{} {}",
            w(lang, W::Skills),
            h["host"].as_str().unwrap_or("")
        );
        if h["preflight"].as_str() != Some("ok") {
            rows.push(blocked_row(lang, label, &h["blocked_reason"], home));
            continue;
        }
        let host_files = h["files"].as_array().map_or(&[][..], |a| a);
        let (m, text) = tally_text(lang, tally(host_files));
        // SPEC-20261207-update-output REQ-4: the files the new package dropped show as removed.
        let (m, text) = match removed_count(host_files) {
            0 => (m, text),
            n => {
                let removed = counted(lang, W::ToRemove, n);
                let text = if text.is_empty() {
                    removed
                } else {
                    format!("{text} · {removed}")
                };
                (m.max(Mark::Update), text)
            }
        };
        // SPEC-20261125-update-screen-facts REQ-3: the files the update will adopt are counted.
        let adopt_n = h["adopt"]["files"].as_array().map_or(0, Vec::len);
        let (m, text) = if adopt_n > 0 {
            (
                m.max(Mark::Update),
                format!("{text} · {}", counted(lang, W::ToAdopt, adopt_n)),
            )
        } else {
            (m, text)
        };
        rows.push(row(m, label.clone(), text));
        // Card C-67 (audit N1): `--allow-older` goes back to an older build; say so per host.
        if let Some(w) = h["going_back"].as_str() {
            rows.push(row(Mark::Warn, label, w.to_string()));
        }
    }
    // Agents: one row over the hosts.
    let hosts: Vec<&Value> = v["agents"]["hosts"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    if !hosts.is_empty() {
        let mut all = (0, 0, 0, 0, 0);
        let mut names = Vec::new();
        let mut blocked = Vec::new();
        for h in &hosts {
            let name = h["host"].as_str().unwrap_or("");
            if h["preflight"].as_str() != Some("ok") {
                blocked.push(format!(
                    "{name} {}: {}",
                    w(lang, W::Blocked),
                    h["blocked_reason"].as_str().unwrap_or("")
                ));
                continue;
            }
            let files = h["files"].as_array().map_or(&[][..], |a| a);
            let t = tally(files);
            all = (
                all.0 + t.0,
                all.1 + t.1,
                all.2 + t.2,
                all.3 + t.3,
                all.4 + t.4,
            );
            names.push(format!("{name} {}", files.len()));
        }
        let (mut m, text) = tally_text(lang, all);
        // REQ-5: an open agents row is listed under the closing wording, which carries no em
        // dash, so the separator is the middle dot here too.
        let mut text = format!("{} · {text}", names.join(" · "));
        // REQ-4: each conflicting agents file is named on the row with its next action. The part
        // names the file by its home-folded path in the host's agents dir (the plan's `dir`; a
        // host without one keeps the bare name), and the guidance ends in the compare command
        // against the installed agents source: the envelope's `agents_dir` plus the file name,
        // folded (SPEC-20261205-update-conflict-visibility D-3).
        let digest = v["plan_digest"].as_str().unwrap_or("");
        let agents_src = v["agents_dir"].as_str().unwrap_or("");
        let conflicts: Vec<String> = hosts
            .iter()
            .filter(|h| h["preflight"].as_str() == Some("ok"))
            .flat_map(|h| {
                h["files"]
                    .as_array()
                    .map_or(&[][..], |a| a)
                    .iter()
                    .filter(|f| f["action"].as_str() == Some("conflict"))
                    .map(|f| {
                        let name = f["file"].as_str().unwrap_or("");
                        let file = match h["dir"].as_str().filter(|d| !d.is_empty()) {
                            Some(dir) => fold_home(home, &format!("{dir}/{name}")),
                            None => name.to_string(),
                        };
                        format!(
                            "{} {}: {}",
                            file,
                            w(lang, W::Conflict),
                            conflict_next_text(
                                lang,
                                offer_host(h, |p| p == name),
                                digest,
                                &fold_home(home, &format!("{agents_src}/{name}"))
                            )
                        )
                    })
            })
            .collect();
        if !conflicts.is_empty() {
            text = format!("{text} · {}", conflicts.join(" · "));
        }
        if !blocked.is_empty() {
            m = Mark::Error;
            text = format!("{text} · {}", blocked.join(" · "));
        }
        rows.push(row(m, w(lang, W::Agents).into(), text));
    }
    // Routing: the files and their state.
    let mut parts = Vec::new();
    let mut flow_notes: Vec<String> = Vec::new();
    // The folded flow paths already named by a waiting notice (D-4): linked clones of the same
    // flow file carry the same path, so the path decides and the file is named once.
    let mut waited: Vec<String> = Vec::new();
    let mut worst = Mark::Ok;
    let routing_hosts: Vec<&Value> = v["routing"]["hosts"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let action_of = |h: &Value| h["section"]["action"].as_str().unwrap_or("").to_string();
    // `agents::section_plan`: create (new file), append (block added to an existing file),
    // merge (owned block rewritten), unchanged, conflict.
    let state = |action: &str| -> (Mark, &'static str) {
        match action {
            "unchanged" => (Mark::Ok, w(lang, W::UpToDate)),
            "create" | "append" => (Mark::Update, w(lang, W::New)),
            "merge" | "update" => (Mark::Update, w(lang, W::ToUpdate)),
            "conflict" => (Mark::Warn, w(lang, W::Conflict)),
            // A file held out of this run (the routing file is a conflict, so the flow file
            // waits) shows its held state, never a linked mark or a plain skipped word (D-3).
            "held" => (Mark::Warn, w(lang, W::Held)),
            _ => (Mark::Warn, w(lang, W::Skipped)),
        }
    };
    // A profile's `linked` row carries the path of the default folder's row (the one file moai
    // keeps): the index of that default row, when it is in the list.
    let default_row_of = |h: &Value| -> Option<usize> {
        let path = h["section"]["path"].as_str().filter(|p| !p.is_empty())?;
        routing_hosts.iter().position(|d| {
            d["preflight"].as_str() == Some("ok")
                && d["section"]["path"].as_str() == Some(path)
                && !matches!(action_of(d).as_str(), "linked" | "not_linked")
        })
    };
    // The default rows that carry the note of a profile read through a link: only a default row
    // that is `Ok` does, so a problem on the one real copy is never shown as fine.
    let mut noted = vec![false; routing_hosts.len()];
    for h in &routing_hosts {
        if h["preflight"].as_str() == Some("ok") && action_of(h) == "linked" {
            if let Some(i) = default_row_of(h) {
                noted[i] |= state(&action_of(routing_hosts[i])).0 == Mark::Ok;
            }
        }
    }
    for (idx, h) in routing_hosts.iter().enumerate() {
        let file = short(h["file"].as_str().unwrap_or(""));
        if h["preflight"].as_str() != Some("ok") {
            worst = worst.max(Mark::Error);
            parts.push(format!(
                "{file} {}: {}",
                w(lang, W::Blocked),
                fold_home(home, h["blocked_reason"].as_str().unwrap_or(""))
            ));
            continue;
        }
        let action = action_of(h);
        let mut folded = false;
        let (m, word) = match action.as_str() {
            // A link to the file moai keeps in the default folder: no second copy is written. It
            // is that folder's entry with a note when that entry is `Ok`, it folds away with that
            // entry when it is `Ok` or in conflict (D-2: one file in conflict is one row), and it
            // shows that entry's state otherwise (a held file shows held, D-3).
            "linked" => match default_row_of(h) {
                Some(i) => {
                    let s = state(&action_of(routing_hosts[i]));
                    folded = s.0 == Mark::Ok || action_of(routing_hosts[i]) == "conflict";
                    s
                }
                None => (Mark::Ok, w(lang, W::LinkedFile)),
            },
            // A folder with its own `rules` folder: a warning with the row's reason and next step.
            "not_linked" => (Mark::Warn, w(lang, W::NotLinked)),
            // D-2: the conversion keeps a consumed copy's conflict on the profile's row; one that
            // names the same file as an earlier default row folds into that one conflict row.
            "conflict" if default_row_of(h).is_some_and(|i| i != idx) => {
                folded = true;
                (Mark::Warn, w(lang, W::Conflict))
            }
            other => state(other),
        };
        worst = worst.max(m);
        if action == "not_linked" {
            let reason = h["section"]["detail"]
                .as_str()
                .filter(|d| !d.trim().is_empty())
                .unwrap_or_else(|| w(lang, W::NoCopyHere));
            parts.push(format!("{file} {word}: {}", fold_home(home, reason)));
        } else if folded {
            // Shown on the default entry.
        } else if noted[idx] {
            parts.push(format!("{file} {word} {}", w(lang, W::LinkedNote)));
        } else if action == "conflict" {
            // One part per real file: the row names the conflicting file's home-folded path
            // (SPEC-20261202-update-install-inspect-output REQ-3, REQ-4) and the next action
            // that resolves it (SPEC-20261203-update-screen-cleanup D-5), not only the mark.
            let path = h["section"]["path"]
                .as_str()
                .filter(|p| !p.is_empty())
                .unwrap_or(file.as_str());
            // The new file is the installed package's routing source: the envelope's `package`
            // (the installed version folder's skills/moai) plus the source's path inside it,
            // folded whole at print (SPEC-20261205-update-conflict-visibility D-3).
            let package = v["package"].as_str().unwrap_or("");
            let new_file = fold_home(home, &format!("{package}/{}", crate::home_routing::SOURCE));
            parts.push(format!(
                "{} {word}: {}",
                fold_home(home, path),
                conflict_next_text(
                    lang,
                    offer_host(h, |p| path.ends_with(&format!("/{p}"))),
                    v["plan_digest"].as_str().unwrap_or(""),
                    &new_file,
                )
            ));
        } else {
            parts.push(format!("{file} {word}"));
        }
        // The flow rule's own detail, such as an earlier build's file left in place for the user
        // to delete, is a line of its own. A held flow's waiting notice is composed from the
        // flow file's home-folded path and the waiting wording (D-1: the JSON detail and the
        // screen tell the same fact), named once per real file however many profile folders read
        // it through a link (D-4); any other detail renders verbatim, as it always has.
        if let Some(detail) = h["flow"]["detail"].as_str() {
            let held_path = (h["flow"]["action"].as_str() == Some("held"))
                .then(|| h["flow"]["path"].as_str())
                .flatten()
                .filter(|p| !p.is_empty());
            if let Some(p) = held_path {
                let folded = fold_home(home, p);
                if !waited.contains(&folded) {
                    waited.push(folded.clone());
                    flow_notes.push(format!("{folded} waits until that is resolved"));
                }
            } else {
                flow_notes.push(detail.to_string());
            }
        }
    }
    if !parts.is_empty() {
        rows.push(row(worst, w(lang, W::Routing).into(), parts.join(" · ")));
    }
    for note in flow_notes {
        rows.push(row(Mark::Skip, w(lang, W::Routing).into(), note));
    }
    // Output style.
    // A blocked target (`home_style`: a symlink, an unreadable file) is an error row with its
    // file and the refusal, never folded into a count.
    if let Some(targets) = v["style"]["targets"].as_array().filter(|t| !t.is_empty()) {
        let (blocked, rest): (Vec<Value>, Vec<Value>) = targets
            .iter()
            .cloned()
            .partition(|t| t["action"].as_str() == Some("blocked"));
        if !rest.is_empty() {
            let (m, text) = tally_text(lang, tally(&rest));
            rows.push(row(m, w(lang, W::Style).into(), text));
        }
        // SPEC-20261120-reply-language-rule REQ-10: each settings key a target would write, with
        // its value, so the person sees what the yes agrees to (one row per key, plan order).
        rows.extend(style_key_rows(lang, &rest));
        for t in &blocked {
            let label = format!(
                "{} {}",
                w(lang, W::Style),
                short(t["path"].as_str().unwrap_or(""))
            );
            rows.push(blocked_row(lang, label, &t["detail"], home));
        }
    }
    // Command names.
    let b = &v["bin_names"];
    if let Some(state) = b["state"].as_str() {
        let label = w(lang, W::BinNames).to_string();
        rows.push(match state {
            "outside_layout" => row(
                Mark::Skip,
                label,
                format!("{}: {}", w(lang, W::Skipped), w(lang, W::OutsideLayout)),
            ),
            "unchanged" => row(Mark::Ok, label, w(lang, W::UpToDate).into()),
            "create" | "replace_copy" => {
                row(Mark::Update, label, format!("moai {}", w(lang, W::Linked)))
            }
            _ => blocked_row(lang, label, &b["reason"], home),
        });
    }
    // Hooks.
    let hk = &v["hooks"];
    let hook_hosts = hk["hosts"].as_array().map_or(&[][..], |a| a);
    if hook_hosts.is_empty() {
        if let Some(s) = hk["skipped"].as_array().and_then(|s| s.first()) {
            let reason = s["reason"].as_str().unwrap_or("");
            // The two reasons `update_hooks` gives most often, in the screen's language; any
            // other reason is shown as the result has it.
            let reason = match reason {
                "no MoAI hook set is installed in this project" => {
                    w(lang, W::NoHookSet).to_string()
                }
                "not inside a git work tree" => w(lang, W::NotGitTree).to_string(),
                other => other.to_string(),
            };
            rows.push(row(
                Mark::Skip,
                w(lang, W::Hooks).into(),
                format!("{}: {reason}", w(lang, W::Skipped)),
            ));
        }
    } else {
        let (m, text) = tally_text(lang, tally(hook_hosts));
        rows.push(row(m, w(lang, W::Hooks).into(), text));
    }
    rows.extend(key_rows(v, lang));
    for s in v["skipped"].as_array().into_iter().flatten() {
        let (label, text) = skipped_row(lang, s, home);
        rows.push(row(Mark::Skip, label, text));
    }
    rows.extend(notice_rows(lang, v, home));
    // #2872 stage 2: Go leftovers the cleanup would archive (confirmed apart, never by the y).
    let c = &v["cleanup"];
    if c["confirm_token"].is_string() && v["cleanup_result"].is_null() {
        let n = |k: &str| c["counts"][k].as_u64().unwrap_or(0) as usize;
        rows.push(row(
            Mark::Warn,
            w(lang, W::Cleanup).into(),
            format!(
                "{} · {}",
                counted(lang, W::Archive, n("archive")),
                counted(lang, W::Keep, n("keep"))
            ),
        ));
    }
    // #2871 U2b: the Go items a `--confirm-home` run would move (confirmed apart, never by the
    // y); a blocked part says so.
    let h = &v["home"];
    if h.is_object() && v["home_result"].is_null() {
        let n = |k: &str| h["counts"][k].as_u64().unwrap_or(0) as usize;
        let text = if h["confirm_token"].is_string() {
            format!(
                "{} · {}",
                counted(lang, W::Retire, n("retire")),
                counted(lang, W::Keep, n("keep"))
            )
        } else if h["action"] == "blocked" {
            w(lang, W::Blocked).to_string()
        } else {
            // Go items exist but every movable one is in use: nothing is offered now.
            format!(
                "{} · {}",
                counted(lang, W::Keep, n("keep")),
                counted(lang, W::Skipped, n("skip-in-use"))
            )
        };
        rows.push(row(Mark::Warn, w(lang, W::Home).into(), text));
    }
    // The switch script a `--confirm-switch` run would replace by a link to the Rust launcher
    // (confirmed apart, never by the y); an unknown file is shown as left alone, and a known one
    // without a launcher shown to be Rust as waiting.
    let s = &v["switch"];
    if s.is_object() && v["switch_result"].is_null() {
        let (mark, word) = if s["confirm_token"].is_string() {
            (Mark::Update, W::SwitchReplace)
        } else if s["action"].as_str() == Some("held") {
            (Mark::Warn, W::SwitchHeld)
        } else {
            (Mark::Skip, W::SwitchLeft)
        };
        rows.push(row(mark, w(lang, W::Switch).into(), w(lang, word).into()));
    }
    // SPEC-20261121-go-path-removal: the git hooks a `--confirm-git-hooks` run would retire and
    // install (confirmed apart, never by the y); shown only when something changes.
    let g = &v["git_hooks"];
    if g.is_object() && v["git_hooks_result"].is_null() {
        let go = g["go_hooks"].as_array().map(Vec::len).unwrap_or(0);
        let install = g["install"].as_array().map(Vec::len).unwrap_or(0);
        let kept = g["kept"].as_array().map(Vec::len).unwrap_or(0);
        let text = format!(
            "{} · {} · {}",
            counted(lang, W::Retire, go),
            counted(lang, W::Installed, install),
            counted(lang, W::Keep, kept)
        );
        rows.push(row(Mark::Update, w(lang, W::GitHooks).into(), text));
    }
    // SPEC-20261128-home-tidy-update-step: what `--confirm-tidy` can run (never by the y).
    rows.extend(tidy::check_row(v, lang));
    rows
}

/// #2871 I2 S3: one plain line per legacy key file — provider, the file (its folder and name)
/// and what the keys layer does with it. Never a value: the result carries none.
fn key_rows(v: &Value, lang: Lang) -> Vec<Row> {
    let mut rows = Vec::new();
    for r in v["keys"]["rows"].as_array().into_iter().flatten() {
        let source = r["source"].as_str().unwrap_or("");
        let mut parts = source.rsplit('/');
        let name = parts.next().unwrap_or("");
        let file = match parts.next() {
            Some(dir) if !dir.is_empty() => format!("{dir}/{name}"),
            _ => name.to_string(),
        };
        let (m, action) = match r["action"].as_str().unwrap_or("") {
            "import" => (Mark::Update, w(lang, W::KeyImport).to_string()),
            "already_in_vault" => (Mark::Ok, w(lang, W::KeyInVault).to_string()),
            _ => (
                Mark::Skip,
                format!(
                    "{}: {}",
                    w(lang, W::KeyKeep),
                    r["reason"].as_str().unwrap_or("")
                ),
            ),
        };
        rows.push(row(
            m,
            w(lang, W::Keys).into(),
            format!("{} {file} — {action}", r["provider"].as_str().unwrap_or("")),
        ));
    }
    rows
}

/// A path with the user's folder as `~` is shown by the caller; here only the file name.
fn short(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// The view HOME's own prefix in `s` folded to `~`, the one match [`Out::home`] has always
/// used (the home itself, or a path under it), applied at every place it occurs as a path:
/// a reason or a detail keeps its JSON value and is folded only when printed
/// (SPEC-20261202-update-install-inspect-output REQ-4, D-3). A name that merely contains the
/// home (`/data/home/u`) is never folded.
fn fold_home(view_home: &str, s: &str) -> String {
    let h = view_home.trim_end_matches('/');
    if h.is_empty() {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(h) {
        let after = &rest[i + h.len()..];
        // A path boundary on the left too: the character before the match must not continue a
        // longer name, and the match itself must end at a `/` (or the end of the string).
        let start = match rest[..i].chars().next_back() {
            None => true,
            Some(c) => !(c.is_alphanumeric() || c == '/' || c == '_' || c == '-' || c == '.'),
        };
        if start && (after.is_empty() || after.starts_with('/')) {
            out.push_str(&rest[..i]);
            out.push('~');
            // A link into the HOME's `.claude` folder is shown as the path of its target
            // (SPEC-20261207-update-output D-3).
            if let Some((shown, used)) = through_link(h, after) {
                out.push_str(&shown);
                rest = &after[used..];
                continue;
            }
        } else {
            out.push_str(&rest[..i + h.len()]);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The first link on the path `home` + `after` whose target is inside `home/.claude`: the text
/// that replaces the path up to and including the link (it starts with `/.claude`, the `~`
/// goes before it) and how many bytes of `after` it replaces. `after` starts with `/`. The path
/// is read segment by segment (a name may hold a space); the last segment of a sentence ends at
/// a space, so `…/CLAUDE.md conflict: …` finds `CLAUDE.md`. A missing or unreadable link, or a
/// target outside `.claude`, gives `None`, and the caller keeps the path as it is
/// (SPEC-20261207-update-output REQ-3, REQ-7).
fn through_link(home: &str, after: &str) -> Option<(String, usize)> {
    use std::path::Path;
    // A path already inside `.claude` is shown as it is, a link there included.
    let inside = after
        .strip_prefix("/.claude")
        .is_some_and(|r| r.is_empty() || r.starts_with(['/', ' ']));
    if !after.starts_with('/') || inside {
        return None;
    }
    let claude = std::fs::canonicalize(Path::new(home).join(".claude")).ok()?;
    let mut from = 1;
    loop {
        let ends: Vec<usize> = match after[from..].find('/') {
            Some(i) => vec![from + i],
            None => after[from..]
                .match_indices(' ')
                .map(|(i, _)| from + i)
                .chain(std::iter::once(after.len()))
                .collect(),
        };
        let last = after[from..].find('/').is_none();
        for end in ends {
            let end = from
                + after[from..end]
                    .trim_end_matches([',', ';', ':', ')', '"', '\''])
                    .len();
            if end <= from {
                continue;
            }
            let path = format!("{home}{}", &after[..end]);
            match std::fs::symlink_metadata(&path) {
                Err(_) => {
                    if !last {
                        return None;
                    }
                }
                Ok(m) if m.file_type().is_symlink() => {
                    let target = std::fs::canonicalize(&path).ok()?;
                    let rel = target.strip_prefix(&claude).ok()?;
                    let rel = rel.to_string_lossy();
                    let shown = if rel.is_empty() {
                        "/.claude".to_string()
                    } else {
                        format!("/.claude/{rel}")
                    };
                    return Some((shown, end));
                }
                Ok(_) => {}
            }
        }
        if last {
            return None;
        }
        from += after[from..].find('/')? + 1;
    }
}

// --- drawing -------------------------------------------------------------------------------

fn cells(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// `s` cut to `max` cells with `…` (or `...`) inside the limit.
fn cut(s: &str, max: usize, unicode: bool) -> String {
    if cells(s) <= max {
        return s.to_string();
    }
    let dots = if unicode { "…" } else { "..." };
    let room = max.saturating_sub(cells(dots));
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if used + cw > room {
            break;
        }
        used += cw;
        out.push(c);
    }
    out.push_str(dots);
    out
}

/// Lines of `text` (already safe) wrapped to `width` cells after `indent` spaces; the first
/// line starts at `first` cells. A word longer than the room is never cut.
fn wrap(text: &str, first: usize, indent: usize, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut room = width.saturating_sub(first).max(8);
    for word in text.split(' ') {
        let need = if cur.is_empty() {
            cells(word)
        } else {
            cells(&cur) + 1 + cells(word)
        };
        if need > room && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            room = width.saturating_sub(indent).max(8);
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    // A single word longer than the room keeps its own line whole, so a path or a command in
    // the text can be copied: the line is wider than the screen and the terminal folds it
    // (SPEC-20261207-update-output D-1).
    lines
}

struct Out<'a> {
    v: &'a View,
    buf: String,
}

impl Out<'_> {
    fn p(&self) -> &Painter {
        &self.v.painter
    }
    fn lang(&self) -> Lang {
        self.v.painter.lang
    }
    fn home(&self, s: &str) -> String {
        fold_home(&self.v.home, s)
    }
    fn blank(&mut self) {
        self.buf.push('\n');
    }
    /// One line of muted context, cut to the width.
    fn muted(&mut self, text: &str) {
        for l in wrap(&visible(text), 2, 2, self.v.width) {
            let line = format!("  {}\n", self.p().paint(Token::Muted, &l));
            self.buf.push_str(&line);
        }
    }
    fn heading(&mut self, word: W) {
        let line = format!("{}\n", self.p().paint(Token::Strong, w(self.lang(), word)));
        self.buf.push_str(&line);
    }
    /// C-513 S7: what the run receipt says after the head: the written skill files that read back
    /// as written, and the parts left to apply with the one command that continues the run.
    ///
    /// `open` names the layers the screen drew as a warning, so a layer left in conflict or kept
    /// for the person to choose is named even when the record's `held` does not list it; the
    /// layers a rerun applies stay on their own line (SPEC-20261207-update-output D-2).
    fn run_lines(&mut self, run: &Value, open: &[String]) {
        if !run.is_object() {
            return;
        }
        let lang = self.lang();
        let checked = run["files_checked"].as_u64().unwrap_or(0) as usize;
        if checked > 0 && run["files_not_matching"].as_u64() == Some(0) {
            let line = if lang == Lang::Ko {
                format!("쓴 스킬 파일 {checked}개를 다시 읽었고 해시가 모두 맞아요")
            } else {
                format!("{checked} written skill files read back, every hash matches")
            };
            self.muted(&line);
        }
        let mut left: Vec<String> = Vec::new();
        for p in run["remaining"].as_array().into_iter().flatten() {
            let label = part_label(lang, p.as_str().unwrap_or(""));
            if !left.contains(&label) {
                left.push(label);
            }
        }
        if !left.is_empty() {
            self.status(
                Mark::Warn,
                &format!("{}: {}", w(lang, W::Remaining), left.join(", ")),
            );
            self.muted(w(lang, W::RemainingNext));
        }
        // Layers a rerun does not change: in conflict, or a file of the person's kept.
        let mut held: Vec<String> = Vec::new();
        let named = run["held"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| part_label(lang, p.as_str().unwrap_or("")))
            .chain(open.iter().cloned());
        for label in named {
            if !left.contains(&label) && !held.contains(&label) {
                held.push(label);
            }
        }
        if !held.is_empty() {
            self.status(
                Mark::Warn,
                &format!("{}: {}", w(lang, W::HeldParts), held.join(", ")),
            );
        }
    }
    /// A status line at the left edge: mark, then the sentence.
    fn status(&mut self, m: Mark, text: &str) {
        let safe = visible(text);
        let lines = wrap(&safe, 2, 2, self.v.width);
        for (i, l) in lines.iter().enumerate() {
            let line = if i == 0 {
                format!(
                    "{} {}\n",
                    mark(self.p(), m),
                    self.p().paint(Token::Strong, l)
                )
            } else {
                format!("  {}\n", self.p().paint(Token::Strong, l))
            };
            self.buf.push_str(&line);
        }
    }
    /// Rows with their labels in one column.
    fn rows(&mut self, rows: &[Row]) {
        let label_w = rows.iter().map(|r| cells(&r.label)).max().unwrap_or(0);
        let narrow = self.v.width < 60;
        for r in rows {
            let label = visible(&r.label);
            let text = visible(&r.text);
            let m = mark(self.p(), r.mark);
            if narrow {
                // Label on the mark line, text below it.
                let head = cut(&label, self.v.width.saturating_sub(4), self.p().unicode);
                let line = format!("  {m} {head}\n");
                self.buf.push_str(&line);
                for l in wrap(&text, 4, 4, self.v.width) {
                    self.buf.push_str(&format!("    {l}\n"));
                }
                continue;
            }
            let pad = " ".repeat(label_w.saturating_sub(cells(&label)));
            let first = 2 + 2 + label_w + 2;
            let lines = wrap(&text, first, first, self.v.width);
            for (i, l) in lines.iter().enumerate() {
                let line = if i == 0 {
                    format!("  {m} {label}{pad}  {l}\n")
                } else {
                    format!("{}{l}\n", " ".repeat(first))
                };
                self.buf.push_str(&line);
            }
        }
    }
    fn header(&mut self, v: &Value) {
        let lang = self.lang();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Accent),
            self.p().paint(Token::Strong, "MoAI update")
        );
        self.buf.push_str(&line);
        let plan = &v["plan"];
        // The version the execution link points to wins over the receipt's source version.
        let from = v["installed_version"]
            .as_str()
            .or_else(|| plan["source_version"].as_str())
            .unwrap_or(w(lang, W::NotInstalled));
        let to = plan["target_version"]
            .as_str()
            .or_else(|| v["result"]["package_version"].as_str())
            .unwrap_or("?");
        let arrow = if from == to {
            "="
        } else if self.p().unicode {
            "→"
        } else {
            "->"
        };
        if !plan.is_null() {
            // The execution link's version is a fact about the state folder's link, not about
            // what is installed: when it differs from the running build the side is named as
            // the link (SPEC-20261202-update-install-inspect-output REQ-1); equal or missing
            // keeps today's wording (REQ-2).
            let from_word = if v["installed_version"].is_string() && from != to {
                w(lang, W::Link)
            } else {
                w(lang, W::Installed)
            };
            self.muted(&format!(
                "{} {from} {arrow} {} {to}",
                from_word,
                w(lang, W::Package)
            ));
        } else {
            self.muted(&format!("{} {to}", w(lang, W::Package)));
        }
        let mut ctx = format!("HOME {}", self.home(&self.v.home.clone()));
        if let Some(pr) = &self.v.project {
            ctx.push_str(&format!(
                " · {} {}",
                w(lang, W::ProjectWord),
                self.home(&pr.path)
            ));
        }
        self.muted(&ctx);
    }
    fn project_line(&mut self) {
        let lang = self.lang();
        if let Some(Project {
            go_items: Some(n), ..
        }) = &self.v.project
        {
            let rows = [row(
                Mark::Warn,
                w(lang, W::ProjectWord).into(),
                format!("{} {}", w(lang, W::GoPending), count(lang, *n)),
            )];
            self.rows(&rows);
        }
    }
    /// #2872 stage 2: the cleanup is confirmed with its own token, never by the `y`; the command
    /// is shown whole so it can be copied.
    fn cleanup_next(&mut self, v: &Value) {
        let Some(flag) = v["cleanup"]["apply_flag"].as_str() else {
            return;
        };
        if !v["cleanup_result"].is_null() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Info),
            visible(w(self.lang(), W::CleanupNext))
        );
        self.buf.push_str(&line);
        let line = format!(
            "  {}\n",
            self.p()
                .paint(Token::Code, &visible(&format!("moai update {flag}")))
        );
        self.buf.push_str(&line);
    }
    /// #2871 U2b: the home part is confirmed with its own token, never by the `y`; the command
    /// is shown whole so it can be copied.
    fn home_next(&mut self, v: &Value) {
        let Some(flag) = v["home"]["apply_flag"].as_str() else {
            return;
        };
        if !v["home_result"].is_null() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Info),
            visible(w(self.lang(), W::HomeNext))
        );
        self.buf.push_str(&line);
        let line = format!(
            "  {}\n",
            self.p()
                .paint(Token::Code, &visible(&format!("moai update {flag}")))
        );
        self.buf.push_str(&line);
    }
    /// A home part that ran (`--confirm-home`): how many entries moved and the revert.
    fn home_done(&mut self, v: &Value, with_revert: bool) {
        let r = &v["home_result"];
        if r.is_null() {
            return;
        }
        let lang = self.lang();
        self.blank();
        if !home_ok(v) {
            let msg = r["message"]
                .as_str()
                .or(r["reason"].as_str())
                .unwrap_or(r["state"].as_str().unwrap_or(""));
            self.status(
                Mark::Error,
                &format!("{}: {}", w(lang, W::HomeFailed), visible(&self.home(msg))),
            );
            return;
        }
        let moved = r["moved"].as_u64().unwrap_or(0) as usize;
        self.status(
            Mark::Ok,
            &format!("{} {}", w(lang, W::Retired), count(lang, moved)),
        );
        if let Some(c) = v["revert"]["home"].as_str().filter(|_| with_revert) {
            let c = self.home(c);
            let line = format!(
                "  {} {}\n",
                self.p()
                    .paint(Token::Muted, &format!("{}:", w(lang, W::Revert))),
                self.p().paint(Token::Code, &visible(&c))
            );
            self.buf.push_str(&line);
        }
    }
    /// C-33 S3: the switch script is confirmed with its own token, never by the `y`; the command
    /// is shown whole so it can be copied.
    fn switch_next(&mut self, v: &Value) {
        let Some(flag) = v["switch"]["apply_flag"].as_str() else {
            return;
        };
        if !v["switch_result"].is_null() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Info),
            visible(w(self.lang(), W::SwitchNext))
        );
        self.buf.push_str(&line);
        let line = format!(
            "  {}\n",
            self.p()
                .paint(Token::Code, &visible(&format!("moai update {flag}")))
        );
        self.buf.push_str(&line);
    }
    /// SPEC-20261207-v3-stop-and-update-aside: the Go `moai` first on PATH is stopped and moved
    /// aside only with its own token, never by the `y`; the step and the command are shown whole
    /// so they can be copied.
    fn go_aside_next(&mut self, v: &Value) {
        let Some(flag) = v["go_aside"]["apply_flag"].as_str() else {
            return;
        };
        if !v["go_aside_result"].is_null() {
            return;
        }
        let ko = self.lang() == Lang::Ko;
        self.blank();
        let head = if ko {
            "PATH 의 첫 moai 가 Go 세대(v3)예요. 돌고 있으면 종료하고(SIGTERM 한 번) 백업 이름으로 옮기려면:"
        } else {
            "The first moai on PATH is the Go edition (v3). To stop it if it runs (SIGTERM once) and move it aside:"
        };
        let line = format!("{} {}\n", self.p().mark(Token::Info), visible(head));
        self.buf.push_str(&line);
        if let Some(text) = v["go_aside"]["summary"].as_str() {
            let line = format!("  {}\n", visible(text));
            self.buf.push_str(&line);
        }
        let line = format!(
            "  {}\n",
            self.p()
                .paint(Token::Code, &visible(&format!("moai update {flag}")))
        );
        self.buf.push_str(&line);
    }
    /// SPEC-20261121-go-path-removal: the git hooks are confirmed with their own token too; the
    /// command is shown whole so it can be copied.
    fn git_hooks_next(&mut self, v: &Value) {
        let Some(flag) = v["git_hooks"]["apply_flag"].as_str() else {
            return;
        };
        if !v["git_hooks_result"].is_null() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Info),
            visible(w(self.lang(), W::GitHooksNext))
        );
        self.buf.push_str(&line);
        let line = format!(
            "  {}\n",
            self.p()
                .paint(Token::Code, &visible(&format!("moai update {flag}")))
        );
        self.buf.push_str(&line);
    }
    /// SPEC-20261125-update-conflict-baseline revision 2 (REQ-13): a preview whose host has files
    /// in conflict shows the whole command that replaces them after a backup, one line per host,
    /// so it can be copied. An applied result shows none.
    fn conflict_next(&mut self, v: &Value) {
        if v["mode"].as_str() != Some("preview") {
            return;
        }
        let Some(digest) = v["plan_digest"].as_str() else {
            return;
        };
        let flags: Vec<&str> = v["plan"]["hosts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|h| h["conflict_replace"]["apply_flag"].as_str())
            .collect();
        if flags.is_empty() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Info),
            visible(w(self.lang(), W::ConflictNext))
        );
        self.buf.push_str(&line);
        for flag in flags {
            let line = format!(
                "  {}\n",
                self.p().paint(
                    Token::Code,
                    &visible(&format!("moai update --confirm {digest} {flag}"))
                )
            );
            self.buf.push_str(&line);
        }
    }
    /// Revision 2 (REQ-16): the earlier flow rule files an update removed after a backup, with the
    /// backup folder of each.
    fn flow_rule_done(&mut self, v: &Value) {
        let removed = v["routing_result"]["legacy_flow_removed"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if removed.is_empty() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Ok),
            visible(w(self.lang(), W::FlowRuleBackup))
        );
        self.buf.push_str(&line);
        for r in &removed {
            let backup = r["backup"].as_str().unwrap_or("");
            let line = format!("  {}\n", self.home(backup));
            self.buf.push_str(&line);
        }
        // Revision 3 (REQ-23): the folder that held the file and was empty afterwards.
        let folders: Vec<&str> = removed
            .iter()
            .filter_map(|r| r["folder_removed"].as_str())
            .collect();
        if folders.is_empty() {
            return;
        }
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Ok),
            visible(w(self.lang(), W::FlowRuleFolder))
        );
        self.buf.push_str(&line);
        for f in folders {
            let line = format!("  {}\n", self.home(f));
            self.buf.push_str(&line);
        }
    }
    /// Revision 3 (REQ-20): the steps left undone because the HOME's `.moai` cannot take a backup,
    /// each with the reason, from the skill hosts' plan and the routing plan.
    fn backup_blocked_note(&mut self, v: &Value) {
        let ko = self.lang() == Lang::Ko;
        let step_words = |step: &str| -> String {
            match (step, ko) {
                ("conflict-replace", true) => "충돌한 파일 바꾸기",
                ("conflict-replace", false) => "replacing the conflicting files",
                ("adopt", true) => "임자 없는 파일 넘겨받기",
                ("adopt", false) => "adopting the unowned files",
                ("backup-replace", true) => "백업한 뒤 폴더 바꾸기",
                ("backup-replace", false) => "backing up and replacing the folder",
                ("flow-rule-removal", true) => "옛 flow 규칙 파일 지우기",
                ("flow-rule-removal", false) => "removing the earlier flow rule file",
                ("remove-dropped", true) => "새 버전에서 빠진 파일 치우기",
                ("remove-dropped", false) => "moving the files the new version dropped",
                (other, _) => other,
            }
            .to_string()
        };
        let mut lines: Vec<String> = Vec::new();
        for list in [&v["plan"]["hosts"], &v["routing"]["hosts"]] {
            for h in list.as_array().into_iter().flatten() {
                for b in h["backup_blocked"].as_array().into_iter().flatten() {
                    let line = format!(
                        "{}: {}",
                        step_words(b["step"].as_str().unwrap_or("")),
                        self.home(b["reason"].as_str().unwrap_or(""))
                    );
                    if !lines.contains(&line) {
                        lines.push(line);
                    }
                }
            }
        }
        if lines.is_empty() {
            return;
        }
        self.blank();
        let head = format!(
            "{} {}\n",
            self.p().mark(Token::Warn),
            visible(w(self.lang(), W::BackupBlocked))
        );
        self.buf.push_str(&head);
        for l in lines {
            let line = format!("  {}\n", visible(&l));
            self.buf.push_str(&line);
        }
    }
    /// SPEC-20261125-update-screen-facts REQ-5, revised by SPEC-20261203-update-screen-cleanup
    /// (REQ-5, D-4): the wording says nothing was applied this run, counts the rows that still
    /// need a person and ends where their list begins; the list is the open rows themselves,
    /// drawn right below. The wording carries no em dash.
    fn nothing_left(&mut self, mark: Mark, open: &[String]) {
        let lang = self.lang();
        let n = open.len();
        let wording = if lang == Lang::Ko {
            format!(
                "이번 실행에서 적용할 것은 없어요. {}는 직접 처리해야 해요:",
                count(lang, n)
            )
        } else if n == 1 {
            "Nothing was applied in this run. 1 row needs you:".to_string()
        } else {
            format!("Nothing was applied in this run. {n} rows need you:")
        };
        self.status(mark, &wording);
    }
    /// REQ-2: one line for how the model step ended. A report that asked nothing (`ok`) has none.
    fn models_done(&mut self, v: &Value) {
        let lang = self.lang();
        let m = &v["models"];
        let (mark, text) = match m["state"].as_str() {
            Some("applied") => {
                let path = crate::update_models::settings_path(std::path::Path::new(&self.v.home));
                (
                    Mark::Ok,
                    format!(
                        "{}: {}",
                        w(lang, W::ModelSaved),
                        visible(&self.home(&path.to_string_lossy()))
                    ),
                )
            }
            Some("unchanged" | "nothing_picked") => (Mark::Ok, w(lang, W::ModelLeft).to_string()),
            Some("declined") => (Mark::Skip, w(lang, W::ModelDeclined).to_string()),
            Some("cancelled") => (Mark::Skip, w(lang, W::ModelCancelled).to_string()),
            Some("error") => (
                Mark::Error,
                format!(
                    "{}: {}",
                    w(lang, W::ModelProblem),
                    visible(m["message"].as_str().unwrap_or(""))
                ),
            ),
            _ => return,
        };
        self.blank();
        self.status(mark, &text);
    }
    /// Revision 2 (REQ-16): the backup folder a host's update made before it wrote (conflicting
    /// files replaced on request, adopted files), one line per host that made one.
    fn host_backup_done(&mut self, v: &Value) {
        let backups: Vec<(String, String)> = v["result"]["hosts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|h| {
                Some((
                    h["host"].as_str()?.to_string(),
                    h["backup_dir"].as_str()?.to_string(),
                ))
            })
            .collect();
        if backups.is_empty() {
            return;
        }
        self.blank();
        let line = format!(
            "{} {}\n",
            self.p().mark(Token::Ok),
            visible(w(self.lang(), W::HostBackup))
        );
        self.buf.push_str(&line);
        for (host, dir) in &backups {
            let line = format!("  {host}: {}\n", visible(&self.home(dir)));
            self.buf.push_str(&line);
        }
    }
    /// A switch part that ran (`--confirm-switch`): where the old file is kept and the revert.
    fn switch_done(&mut self, v: &Value, with_revert: bool) {
        let r = &v["switch_result"];
        if r.is_null() {
            return;
        }
        let lang = self.lang();
        self.blank();
        if !switch_ok(v) {
            let msg = r["message"]
                .as_str()
                .or(r["reason"].as_str())
                .unwrap_or(r["state"].as_str().unwrap_or(""));
            self.status(
                Mark::Error,
                &format!("{}: {}", w(lang, W::SwitchFailed), visible(&self.home(msg))),
            );
            return;
        }
        let saved = self.home(r["saved"].as_str().unwrap_or(""));
        self.status(
            Mark::Ok,
            &format!("{} {}", w(lang, W::SwitchDone), visible(&saved)),
        );
        if let Some(c) = v["revert"]["switch"].as_str().filter(|_| with_revert) {
            let line = format!(
                "  {} {}\n",
                self.p()
                    .paint(Token::Muted, &format!("{}:", w(lang, W::Revert))),
                self.p().paint(Token::Code, &visible(c))
            );
            self.buf.push_str(&line);
        }
    }
    /// A git-hook part that ran (`--confirm-git-hooks`): the retire record folder and the
    /// revert command for the project the update ran in.
    fn git_hooks_done(&mut self, v: &Value, with_revert: bool) {
        let r = &v["git_hooks_result"];
        if r.is_null() {
            return;
        }
        let lang = self.lang();
        self.blank();
        if r["state"].as_str() != Some("applied") {
            let msg = r["message"]
                .as_str()
                .or(r["reason"].as_str())
                .unwrap_or(r["state"].as_str().unwrap_or(""));
            self.status(
                Mark::Error,
                &format!(
                    "{}: {}",
                    w(lang, W::GitHooksFailed),
                    visible(&self.home(msg))
                ),
            );
            return;
        }
        let folder = self.home(r["folder"].as_str().unwrap_or(""));
        self.status(
            Mark::Ok,
            &format!("{} {}", w(lang, W::GitHooksDone), visible(&folder)),
        );
        if let Some(c) = v["revert"]["git_hooks"].as_str().filter(|_| with_revert) {
            let line = format!(
                "  {} {}\n",
                self.p()
                    .paint(Token::Muted, &format!("{}:", w(lang, W::Revert))),
                self.p().paint(Token::Code, &visible(c))
            );
            self.buf.push_str(&line);
        }
    }
    /// A cleanup that ran (`--confirm-cleanup`): how many entries were archived and the revert.
    fn cleanup_done(&mut self, v: &Value, with_revert: bool) {
        let r = &v["cleanup_result"];
        if r.is_null() {
            return;
        }
        let lang = self.lang();
        self.blank();
        // AUDIT #2908 B1: only a committed cleanup is "cleaned up". Any other result (`part`
        // gives `{"state": "error", "message"}`, also after some entries moved and the receipt
        // stayed pending) is an error with its message.
        if !cleanup_ok(v) {
            let msg = r["message"]
                .as_str()
                .or(r["reason"].as_str())
                .unwrap_or(r["state"].as_str().unwrap_or(""));
            self.status(
                Mark::Error,
                &format!(
                    "{}: {}",
                    w(lang, W::CleanupFailed),
                    visible(&self.home(msg))
                ),
            );
            return;
        }
        let moved = r["moved"].as_u64().unwrap_or(0) as usize;
        self.status(
            Mark::Ok,
            &format!("{} {}", w(lang, W::Cleaned), count(lang, moved)),
        );
        if let Some(c) = v["revert"]["cleanup"].as_str().filter(|_| with_revert) {
            let c = self.home(c);
            let line = format!(
                "  {} {}\n",
                self.p()
                    .paint(Token::Muted, &format!("{}:", w(lang, W::Revert))),
                self.p().paint(Token::Code, &visible(&c))
            );
            self.buf.push_str(&line);
        }
    }
    /// #2894 7b (U-9): the end block of a finished run and of "all up to date" — always, inside
    /// a project or not: update each existing project from a session there. Inside a MoAI
    /// project, its name and state join the block.
    fn project_next(&mut self) {
        let lang = self.lang();
        self.blank();
        let text = w(lang, W::ProjectNext);
        let lines = wrap(text, 2, 2, self.v.width);
        for (i, l) in lines.iter().enumerate() {
            let lead = if i == 0 {
                format!("{} ", self.p().mark(Token::Info))
            } else {
                "  ".to_string()
            };
            let line = format!("{lead}{}\n", self.p().paint(Token::Strong, l));
            self.buf.push_str(&line);
        }
        if let Some(pr) = self.v.project.clone() {
            let state = match pr.go_items {
                Some(n) => format!("{} {}", w(lang, W::GoWaiting), count(lang, n)),
                None => w(lang, W::SessionChecks).to_string(),
            };
            let text = format!("{}: {} — {state}", w(lang, W::ThisFolder), pr.name());
            for l in wrap(&visible(&text), 2, 2, self.v.width) {
                let line = format!("  {}\n", self.p().paint(Token::Strong, &l));
                self.buf.push_str(&line);
            }
        }
    }
    /// The closing notice (REQ-3, REQ-6): a blank line and the four lines, as plain text and
    /// never cut to the width, so an address stays whole. It comes only after a screen that
    /// ends with nothing left to do, and only when a language was set for this run.
    fn star_notice(&mut self, v: &Value) {
        let Some(code) = NOTICE_LANGUAGE.with(std::cell::Cell::get) else {
            return;
        };
        if !nothing_waits(v) {
            return;
        }
        NOTICE_AT.with(|c| c.set(Some(self.buf.len())));
        self.blank();
        for line in notice_lines(code) {
            self.buf.push_str(line);
            self.buf.push('\n');
        }
    }
    /// The files that change, per layer; unchanged ones are only counted above.
    fn changes(&mut self, v: &Value) {
        let lang = self.lang();
        let mut groups: Vec<(String, Vec<(Mark, String)>)> = Vec::new();
        for h in v["plan"]["hosts"].as_array().into_iter().flatten() {
            if h["preflight"].as_str() != Some("ok") {
                continue;
            }
            let items: Vec<(Mark, String)> = h["files"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|f| {
                    // A skill file the new package dropped is listed: the update moves it away.
                    file_change(f, "path").or_else(|| {
                        (f["action"].as_str() == Some("remove"))
                            .then(|| (Mark::Update, f["path"].as_str().unwrap_or("").to_string()))
                    })
                })
                .collect();
            if !items.is_empty() {
                groups.push((
                    format!(
                        "{} {}",
                        w(lang, W::Skills),
                        h["host"].as_str().unwrap_or("")
                    ),
                    items,
                ));
            }
        }
        let mut agent_items = Vec::new();
        for h in v["agents"]["hosts"].as_array().into_iter().flatten() {
            for f in h["files"].as_array().into_iter().flatten() {
                if let Some((m, name)) = file_change(f, "file") {
                    agent_items.push((m, format!("{} {name}", h["host"].as_str().unwrap_or(""))));
                }
            }
        }
        if !agent_items.is_empty() {
            groups.push((w(lang, W::Agents).into(), agent_items));
        }
        let routing: Vec<(Mark, String)> = v["routing"]["hosts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|h| h["preflight"].as_str() == Some("ok"))
            .filter_map(|h| {
                let m = change_mark(h["section"]["action"].as_str().unwrap_or(""))?;
                Some((m, self.home(h["file"].as_str().unwrap_or(""))))
            })
            .collect();
        if !routing.is_empty() {
            groups.push((w(lang, W::Routing).into(), routing));
        }
        let style: Vec<(Mark, String)> = v["style"]["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| {
                let m = change_mark(t["action"].as_str().unwrap_or(""))?;
                Some((m, self.home(t["path"].as_str().unwrap_or(""))))
            })
            .collect();
        if !style.is_empty() {
            groups.push((w(lang, W::Style).into(), style));
        }
        let b = &v["bin_names"];
        if matches!(b["state"].as_str(), Some("create" | "replace_copy")) {
            groups.push((
                w(lang, W::BinNames).into(),
                vec![(Mark::Update, self.home(b["alias"].as_str().unwrap_or("")))],
            ));
        }
        for h in v["hooks"]["hosts"].as_array().into_iter().flatten() {
            if let Some(m) = change_mark(h["action"].as_str().unwrap_or("")) {
                groups.push((
                    w(lang, W::Hooks).into(),
                    vec![(m, h["host"].as_str().unwrap_or("").to_string())],
                ));
            }
        }
        let keys: Vec<(Mark, String)> = v["keys"]["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["action"].as_str() == Some("import"))
            .map(|_| {
                (
                    Mark::Update,
                    self.home(v["keys"]["destination"].as_str().unwrap_or("")),
                )
            })
            .collect();
        if !keys.is_empty() {
            groups.push((w(lang, W::Keys).into(), keys));
        }
        if groups.is_empty() {
            return;
        }
        self.blank();
        self.heading(W::Changes);
        // Two skill hosts with the same files: the second says so instead of repeating them.
        let label_w = groups.iter().map(|(l, _)| cells(l)).max().unwrap_or(0);
        let mut prev: Option<Vec<String>> = None;
        const SHOWN: usize = 6;
        for (label, items) in &groups {
            let names: Vec<String> = items.iter().map(|(_, n)| n.clone()).collect();
            let label_s = visible(label).into_owned();
            let pad = " ".repeat(label_w.saturating_sub(cells(&label_s)));
            let first = 2 + label_w + 2;
            let narrow = self.v.width < 60;
            if prev.as_ref() == Some(&names) && label.starts_with(w(lang, W::Skills)) {
                let text = if lang == Lang::Ko {
                    format!("{} {}", w(lang, W::SameAs), count(lang, items.len()))
                } else {
                    format!("the same {} files", items.len())
                };
                if narrow {
                    self.buf.push_str(&format!("  {label_s}\n    {text}\n"));
                } else {
                    self.buf.push_str(&format!("  {label_s}{pad}  {text}\n"));
                }
                continue;
            }
            for (i, (m, name)) in items.iter().take(SHOWN).enumerate() {
                let lead = if narrow {
                    if i == 0 {
                        self.buf.push_str(&format!("  {label_s}\n"));
                    }
                    "    ".to_string()
                } else if i == 0 {
                    format!("  {label_s}{pad}  ")
                } else {
                    " ".repeat(first)
                };
                let room = self.v.width.saturating_sub(cells(&lead) + 2);
                let shown = cut(&visible(name), room, self.p().unicode);
                self.buf
                    .push_str(&format!("{lead}{} {shown}\n", mark(self.p(), *m)));
            }
            if items.len() > SHOWN {
                let lead = if narrow {
                    "    ".to_string()
                } else {
                    " ".repeat(first)
                };
                let more = if lang == Lang::Ko {
                    format!(
                        "… {} {}",
                        w(lang, W::More),
                        count(lang, items.len() - SHOWN)
                    )
                } else {
                    format!("… {} {}", items.len() - SHOWN, w(lang, W::More))
                };
                self.buf.push_str(&format!("{lead}{more}\n"));
            }
            if label.starts_with(w(lang, W::Skills)) {
                prev = Some(names);
            }
        }
    }
}

fn change_mark(action: &str) -> Option<Mark> {
    match action {
        "create" | "append" | "merge" | "set" | "update" | "replace" | "replace_copy"
        | "retire" => Some(Mark::Update),
        "conflict" => Some(Mark::Warn),
        _ => None,
    }
}

fn file_change(f: &Value, key: &str) -> Option<(Mark, String)> {
    let m = change_mark(f["action"].as_str().unwrap_or(""))?;
    Some((m, f[key].as_str().unwrap_or("").to_string()))
}

fn writes(v: &Value) -> bool {
    v["nothing_to_apply"].as_bool() == Some(false)
}

/// The screen shown before `[y/N]` (on stderr): head, the check rows, the changes.
pub fn question(preview: &Value, view: &View) -> String {
    let mut o = Out {
        v: view,
        buf: String::new(),
    };
    o.header(preview);
    o.blank();
    o.heading(W::Checking);
    let rows = preview_rows(preview, o.lang(), &view.home);
    o.rows(&rows);
    o.project_line();
    o.changes(preview);
    o.blank();
    o.buf
}

/// The screen printed on stdout when the command ends.
pub fn screen(result: &Value, asked: Asked, view: &View) -> String {
    NOTICE_AT.with(|c| c.set(None));
    if result["mode"].as_str() == Some("applied") {
        return applied(result, view);
    }
    if result["mode"].as_str() == Some("revert_switch") {
        return reverted_switch(result, view);
    }
    if result["mode"].as_str() == Some("go_aside") {
        return go_aside_done(result, view);
    }
    let mut o = Out {
        v: view,
        buf: String::new(),
    };
    let lang = o.lang();
    let rows = preview_rows(result, lang, &view.home);
    let blocked = rows.iter().any(|r| r.mark == Mark::Error);
    let open = open_labels(&rows);
    match asked {
        // The question already showed the head, rows and changes: one line now.
        Asked::No => {
            o.status(Mark::Skip, w(lang, W::NotWritten));
            o.cleanup_next(result);
            o.home_next(result);
            o.tidy_next(result);
            o.switch_next(result);
            o.go_aside_next(result);
            o.git_hooks_next(result);
            o.conflict_next(result);
            o.models_done(result);
            o.backup_blocked_note(result);
            return o.buf;
        }
        Asked::Stale => {
            o.status(Mark::Warn, w(lang, W::StaleRefused));
            o.blank();
        }
        Asked::NotAsked | Asked::Yes => {}
    }
    o.header(result);
    o.blank();
    if !writes(result) && !blocked {
        // REQ-5, REQ-6: a row in conflict or skipped is open, so the screen never calls the run
        // up to date above it.
        if open.is_empty() {
            o.status(Mark::Ok, w(lang, W::AllUpToDate));
        } else {
            o.nothing_left(Mark::Warn, &open);
        }
        // SPEC-20261202-update-install-inspect-output REQ-6: the counts line labels what each
        // number is — the files checked per layer, the routing folders.
        let mut totals = Vec::new();
        for h in result["plan"]["hosts"].as_array().into_iter().flatten() {
            totals.push(format!(
                "{} {} {} {}",
                w(lang, W::Skills),
                h["host"].as_str().unwrap_or(""),
                h["files"].as_array().map_or(0, Vec::len),
                w(lang, W::Checked)
            ));
        }
        let agents: usize = result["agents"]["hosts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|h| h["files"].as_array().map_or(0, Vec::len))
            .sum();
        totals.push(format!(
            "{} {agents} {}",
            w(lang, W::Agents),
            w(lang, W::Checked)
        ));
        let routing = result["routing"]["hosts"].as_array().map_or(0, Vec::len);
        totals.push(if lang == Lang::Ko {
            format!("{} {} {routing}", w(lang, W::Routing), w(lang, W::Folders))
        } else {
            format!("{} {routing} {}", w(lang, W::Routing), w(lang, W::Folders))
        });
        o.muted(&totals.join(" · "));
        let others: Vec<Row> = rows
            .into_iter()
            .filter(|r| matches!(r.mark, Mark::Skip | Mark::Warn))
            .collect();
        if !others.is_empty() {
            o.blank();
            o.rows(&others);
        }
        o.cleanup_done(result, true);
        o.cleanup_next(result);
        o.home_done(result, true);
        o.home_next(result);
        o.tidy_done(result, true);
        o.tidy_next(result);
        o.switch_done(result, true);
        o.switch_next(result);
        o.go_aside_next(result);
        o.git_hooks_done(result, true);
        o.git_hooks_next(result);
        o.conflict_next(result);
        o.models_done(result);
        o.backup_blocked_note(result);
        o.project_next();
        // A stale answer was refused: the run is not finished, whatever the preview says.
        if open.is_empty() && asked != Asked::Stale {
            o.star_notice(result);
        }
        return o.buf;
    }
    o.heading(W::Checking);
    o.rows(&rows);
    o.project_line();
    if writes(result) {
        o.changes(result);
    }
    o.blank();
    if blocked && !writes(result) {
        o.nothing_left(Mark::Error, &open);
    } else if let Some(cmd) = result["confirm_with"].as_str() {
        let line = format!(
            "{} {}\n",
            o.p().mark(Token::Info),
            visible(w(lang, W::NextConfirm))
        );
        o.buf.push_str(&line);
        let line = format!("  {}\n", o.p().paint(Token::Code, &visible(cmd)));
        o.buf.push_str(&line);
    }
    o.cleanup_done(result, true);
    o.cleanup_next(result);
    o.home_done(result, true);
    o.home_next(result);
    o.tidy_done(result, true);
    o.tidy_next(result);
    o.switch_done(result, true);
    o.switch_next(result);
    o.go_aside_next(result);
    o.git_hooks_done(result, true);
    o.git_hooks_next(result);
    o.conflict_next(result);
    o.models_done(result);
    o.backup_blocked_note(result);
    o.buf
}

/// The end of `--revert-switch`: the saved old script is back in place. It has no preview, no
/// layer rows and no next step, so it gets its own one-line screen instead of the preview's.
fn reverted_switch(v: &Value, view: &View) -> String {
    let mut o = Out {
        v: view,
        buf: String::new(),
    };
    let lang = o.lang();
    if v["switch_result"]["state"].as_str() == Some("reverted") {
        o.status(Mark::Ok, w(lang, W::SwitchReverted));
    } else {
        let state = v["switch_result"]["state"].as_str().unwrap_or("");
        o.status(
            Mark::Error,
            &format!("{}: {}", w(lang, W::SwitchFailed), visible(state)),
        );
    }
    o.buf
}

/// The end of `--confirm-go-aside` (SPEC-20261207-v3-stop-and-update-aside): which processes got
/// SIGTERM, which still run, where the Go file went and the command that puts it back.
fn go_aside_done(v: &Value, view: &View) -> String {
    let mut o = Out {
        v: view,
        buf: String::new(),
    };
    let ko = o.lang() == Lang::Ko;
    let r = &v["go_aside_result"];
    let pids = |key: &str| -> String {
        r[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .map(|p| format!("pid {p}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if r["state"].as_str() == Some("applied") {
        let line = if ko {
            format!(
                "Go moai 를 옮겼어요, 아무것도 지우지 않았어요: {}",
                r["saved_as"].as_str().unwrap_or("")
            )
        } else {
            format!(
                "Moved the Go moai aside, nothing was deleted: {}",
                r["saved_as"].as_str().unwrap_or("")
            )
        };
        o.status(Mark::Ok, &visible(&line));
    } else {
        let line = if ko {
            format!(
                "Go moai 를 옮기지 못했어요: {}",
                r["error"].as_str().unwrap_or("")
            )
        } else {
            format!(
                "Could not move the Go moai: {}",
                r["error"].as_str().unwrap_or("")
            )
        };
        o.status(Mark::Error, &visible(&line));
    }
    for (key, ko_word, en_word) in [
        ("signalled", "SIGTERM 을 보낸 프로세스", "Sent SIGTERM to"),
        (
            "no_longer_that_file",
            "더 이상 그 파일이 아니라 건드리지 않은 프로세스",
            "Left alone (no longer that file)",
        ),
        (
            "still_running",
            "10초 뒤에도 돌고 있는 프로세스(다시 건드리지 않아요)",
            "Still running after 10 seconds (not signalled again)",
        ),
    ] {
        let list = pids(key);
        if !list.is_empty() {
            let line = format!("  {}: {}\n", if ko { ko_word } else { en_word }, list);
            o.buf.push_str(&line);
        }
    }
    if let Some(undo) = r["undo"].as_str() {
        let line = format!(
            "  {} {}\n",
            if ko {
                "되돌리려면:"
            } else {
                "To undo it:"
            },
            o.p().paint(Token::Code, &visible(undo))
        );
        o.buf.push_str(&line);
    }
    o.buf
}

/// The end of a confirmed run: what each layer did, how to revert.
fn applied(v: &Value, view: &View) -> String {
    let mut o = Out {
        v: view,
        buf: String::new(),
    };
    let lang = o.lang();
    let mut rows = Vec::new();
    let mut total = 0usize;
    let mut bad = false;
    // The layers drawn as a warning: the end screen names them (`Out::run_lines`).
    let mut open: Vec<String> = Vec::new();
    for h in v["result"]["hosts"].as_array().into_iter().flatten() {
        let label = format!(
            "{} {}",
            w(lang, W::Skills),
            h["host"].as_str().unwrap_or("")
        );
        let files = h["files"].as_array().map_or(&[][..], |a| a);
        // The result lists unchanged and conflicting files too: count only what was written.
        let n = files
            .iter()
            .filter(|f| f["published"].as_bool() == Some(true))
            .count();
        // `update::apply_update` host statuses: applied, replaced (backup then replace) and
        // unchanged (nothing to write) are healthy; conflict, blocked and failed are not.
        match h["status"].as_str().unwrap_or("") {
            "applied" | "replaced" => {
                total += n;
                let mut text = format!("{} {}", count(lang, n), w(lang, W::Changed));
                // REQ-7: the files the run adopted.
                if let Some(a) = h["adopted"].as_u64().filter(|a| *a > 0) {
                    text = format!("{text} · {}", counted(lang, W::Adopted, a as usize));
                }
                rows.push(row(Mark::Ok, label.clone(), text));
                // Files of the host that stayed in conflict while others were written are named,
                // so the run does not end as if everything were done.
                let left: Vec<&str> = files
                    .iter()
                    .filter(|f| f["action"].as_str() == Some("conflict"))
                    .filter_map(|f| f["path"].as_str())
                    .collect();
                if !left.is_empty() {
                    bad = true;
                    note_open(&mut open, w(lang, W::Skills));
                    let shown = left.iter().take(4).copied().collect::<Vec<_>>().join(", ");
                    let more = left.len().saturating_sub(4);
                    let tail = if more > 0 {
                        format!(" +{more}")
                    } else {
                        String::new()
                    };
                    rows.push(row(
                        Mark::Warn,
                        label,
                        format!("{}: {shown}{tail}", counted(lang, W::Conflict, left.len())),
                    ));
                }
            }
            "unchanged" => {}
            "conflict" => {
                bad = true;
                note_open(&mut open, w(lang, W::Skills));
                let c = files
                    .iter()
                    .filter(|f| f["action"].as_str() == Some("conflict"))
                    .count();
                rows.push(row(Mark::Warn, label, counted(lang, W::Conflict, c)));
            }
            _ => {
                bad = true;
                note_open(&mut open, w(lang, W::Skills));
                // A failed host names its error on the file that failed, not as a reason.
                let reason = h["blocked_reason"]
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| {
                        files
                            .iter()
                            .find_map(|f| f["error"].as_str().map(str::to_string))
                    })
                    .unwrap_or_default();
                rows.push(blocked_row(lang, label, &Value::String(reason), &view.home));
            }
        }
    }
    let mut part = |label: W, r: &Value, rows: &mut Vec<Row>| {
        let label = w(lang, label).to_string();
        match r["state"].as_str() {
            Some("applied") => {
                let n = r["written"].as_array().map_or(0, Vec::len);
                total += n;
                rows.push(row(
                    Mark::Ok,
                    label,
                    format!("{} {}", count(lang, n), w(lang, W::Changed)),
                ));
            }
            // SPEC-20261124-update-flat-agent-ownership REQ-10: a file of the person's was kept
            // (a flat agent file that is not ours): what was written, what was kept, and the run
            // ends partly applied.
            Some("partial") => {
                bad = true;
                note_open(&mut open, &label);
                let n = r["written"].as_array().map_or(0, Vec::len);
                let kept = r["kept"].as_array().map_or(0, Vec::len);
                total += n;
                rows.push(row(
                    Mark::Warn,
                    label,
                    format!(
                        "{} {} · {}",
                        count(lang, n),
                        w(lang, W::Changed),
                        counted(lang, W::KeptMine, kept)
                    ),
                ));
            }
            // A host whose folder is blocked (a link) writes nothing and answers `unchanged`; its
            // reason is on the row and the run ends partly applied, never on Done.
            Some("unchanged") | None => {
                if r["blocked"].as_array().is_some_and(|b| !b.is_empty()) {
                    bad = true;
                    note_open(&mut open, &label);
                    let msg = r["reason"].as_str().unwrap_or("blocked");
                    rows.push(row(Mark::Warn, label, msg.to_string()));
                }
            }
            Some("skipped") => rows.push(row(Mark::Skip, label, w(lang, W::Skipped).into())),
            Some(other) => {
                bad = true;
                note_open(&mut open, &label);
                let msg = r["message"]
                    .as_str()
                    .or(r["reason"].as_str())
                    .unwrap_or(other);
                rows.push(row(Mark::Warn, label, msg.to_string()));
            }
        }
    };
    part(W::Agents, &v["agents_result"], &mut rows);
    part(W::Routing, &v["routing_result"], &mut rows);
    part(W::Style, &v["style_result"], &mut rows);
    part(W::BinNames, &v["bin_names_result"], &mut rows);
    part(W::Hooks, &v["hooks_result"], &mut rows);
    part(W::Keys, &v["keys_result"], &mut rows);
    for s in v["skipped"].as_array().into_iter().flatten() {
        let (label, text) = skipped_row(lang, s, &view.home);
        rows.push(row(Mark::Skip, label, text));
    }
    // C-513 S7: a written skill file that did not read back as written is named by its row.
    let run = &v["run"];
    for f in run["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["check"].as_str() != Some("match"))
    {
        bad = true;
        rows.push(row(
            Mark::Warn,
            format!(
                "{} {}",
                part_label(lang, f["part"].as_str().unwrap_or("skills")),
                f["host"].as_str().unwrap_or("")
            ),
            format!(
                "{}: {} ({})",
                f["path"].as_str().unwrap_or(""),
                w(lang, W::NotMatching),
                f["check"].as_str().unwrap_or("")
            ),
        ));
    }
    rows.extend(notice_rows(lang, v, &view.home));
    // A blank line after the answer typed at the question.
    o.blank();
    o.heading(W::Applying);
    o.rows(&rows);
    o.blank();
    // A cleanup that did not commit leaves the run partly applied (AUDIT #2908 B1).
    bad |= !cleanup_ok(v);
    bad |= !home_ok(v);
    bad |= !switch_ok(v);
    bad |= !git_hooks_ok(v);
    bad |= !tidy::ok(v);
    // The run receipt has the last word on the head: a part left open or a file that does not
    // read back as written ends the run partly applied.
    if run.is_object() {
        bad |= run["status"].as_str() != Some("complete");
    }
    let head = if bad { W::Partial } else { W::Done };
    let m = if bad { Mark::Warn } else { Mark::Ok };
    let total = if lang == Lang::Ko {
        count(lang, total)
    } else {
        format!("{total} {}", w(lang, W::Changed))
    };
    o.status(m, &format!("{} — {total}", w(lang, head)));
    o.run_lines(run, &open);
    // Last applied first, from the one order `update::revert_order` holds; the cleanup and home
    // commands are in it (their status rows follow, without a second revert line).
    let reverts: Vec<String> = crate::update::revert_order(&v["revert"])
        .into_iter()
        .filter_map(|k| v["revert"][k].as_str())
        // The result's own sentence keeps `<HOME>` for machines; the person sees the real folder.
        .map(|c| o.home(&c.replace("<HOME>", &o.v.home)))
        .collect();
    // Revert commands stay whole (never cut) so they can be copied.
    for c in &reverts {
        let line = format!(
            "  {} {}\n",
            o.p()
                .paint(Token::Muted, &format!("{}:", w(lang, W::Revert))),
            o.p().paint(Token::Code, &visible(c))
        );
        o.buf.push_str(&line);
    }
    if reverts.iter().any(|c| c.contains("<reference>")) {
        o.muted(w(lang, W::ReferenceNote));
    }
    let reload = v["result"]["hosts"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|h| h["reload_required"].as_str() == Some("yes"));
    if reload {
        o.muted(w(lang, W::Reload));
    }
    o.cleanup_done(v, false);
    o.home_done(v, false);
    o.switch_done(v, false);
    // A switch the update did not confirm still waits for its own token.
    o.switch_next(v);
    o.go_aside_next(v);
    o.git_hooks_done(v, false);
    // Its restore command is already among the revert lines above.
    o.tidy_done(v, false);
    o.flow_rule_done(v);
    o.host_backup_done(v);
    o.models_done(v);
    // A partly applied run ends with what failed, not the next step (#2894 7b).
    if !bad {
        o.project_next();
        o.star_notice(v);
    }
    o.buf
}

// --- the running process ------------------------------------------------------------------

/// Whether this run shows screens: stdout is a terminal, `--json` was not given and
/// `MOAI_OUTPUT` is not `quiet` (D3-U). Everything else keeps the envelope byte for byte.
pub fn wants_screens(json_flag: bool) -> bool {
    use std::io::IsTerminal;
    !json_flag
        && std::io::stdout().is_terminal()
        && crate::ui_summary::output_mode(std::env::var_os("MOAI_OUTPUT").as_deref())
            != crate::ui_summary::OutputMode::Quiet
}

/// Whether the question can be asked: stdin and stderr are both terminals (the rule of
/// `progress::ask_terminal`).
pub fn can_ask() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// The MoAI project holding `cwd`, looked for in `cwd` and its parents but never in `home`
/// itself (HOME holds the installed state, which is not a project). Which generation owns the
/// folder is `state_root::classify`'s verdict (#2725): `go` — and a stopped or mixed move — is a
/// project still to move, counted with the read-only `go_state::plan`; `rust`, or an earlier
/// project state folder (`state_root::is_new_project` false), is a project of this generation.
/// Reads only.
pub fn project_here(cwd: &std::path::Path, home: &std::path::Path) -> Option<Project> {
    for dir in cwd.ancestors() {
        if dir == home {
            continue;
        }
        let path = dir.display().to_string();
        match crate::state_root::classify(dir).generation {
            "go" | "mixed" | "interrupted" => {
                let moves = crate::go_state::plan(dir)
                    .map(|p| p.items.iter().filter(|i| i.action == "move").count())
                    .unwrap_or(0);
                return Some(Project {
                    path,
                    go_items: Some(moves),
                });
            }
            "rust" => {
                return Some(Project {
                    path,
                    go_items: None,
                })
            }
            "none" if !crate::state_root::is_new_project(dir) => {
                return Some(Project {
                    path,
                    go_items: None,
                })
            }
            _ => {}
        }
    }
    None
}

/// The view for `stream` in this process: its painter (`MOAI_OUTPUT=plain` drops color and
/// UTF-8 symbols, not the language), its width, HOME and the project of the current folder.
pub fn view_for(stream: crate::ui::Stream) -> View {
    let env = crate::ui::Env::from_process();
    let normal = || Painter::for_stream(stream, crate::ui::ColorFlag::Auto);
    let painter = match crate::ui_summary::output_mode(std::env::var_os("MOAI_OUTPUT").as_deref()) {
        crate::ui_summary::OutputMode::Plain => Painter::plain().with_lang(normal().lang),
        _ => normal(),
    };
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let cwd = std::env::current_dir().unwrap_or_default();
    View {
        painter,
        width: crate::ui::width(stream, &env)
            .unwrap_or(crate::ui_summary::DEFAULT_WIDTH)
            .max(20),
        home: home.display().to_string(),
        project: project_here(&cwd, &home),
    }
}
