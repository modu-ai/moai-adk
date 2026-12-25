//! The screen language of `moai update` and the model questions, and every fixed phrase those
//! screens draw, in four languages (SPEC-20261225-update-screen-language REQ-1, REQ-2, REQ-10,
//! D-1).
//!
//! The language is its own type, not [`crate::ui_text::Lang`] (D-1). A run sets it once with
//! [`set_run_lang`]; a painter asks [`screen_lang`], which follows the painter's own `En`/`Ko`
//! while nothing is set.
//!
//! A [`Phrase`] has one field per language and no default, so a phrase with a language missing
//! does not build. `en` is the sentence the screen drew before this table, byte for byte; a
//! `{name}` stands for a value that [`Phrase::fill`] puts in.
//!
//! The JSON of a result stays English. [`state_sentence`] and [`notice_reason`] recognise the
//! fixed state sentences moai wrote there and say them in the screen language; anything else,
//! a failure reason or an error message among them, comes back as it was (D-2, REQ-6, REQ-7).

use crate::ui_text::Lang;
use serde_json::Value;

/// The language the screens of one run are written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenLang {
    En,
    Ko,
    Ja,
    Zh,
}

impl ScreenLang {
    /// The language a language tag stands for, by the rule of the closing notice: the part before
    /// the first `-`, `_`, `.` or `@` picks `ko`, `ja` or `zh`; every other tag is English.
    pub fn from_code(tag: &str) -> Self {
        let primary = tag.split(['-', '_', '.', '@']).next().unwrap_or("");
        if primary.eq_ignore_ascii_case("ko") {
            ScreenLang::Ko
        } else if primary.eq_ignore_ascii_case("ja") {
            ScreenLang::Ja
        } else if primary.eq_ignore_ascii_case("zh") {
            ScreenLang::Zh
        } else {
            ScreenLang::En
        }
    }

    /// The tag [`ScreenLang::from_code`] reads back as this language.
    pub fn code(self) -> &'static str {
        match self {
            ScreenLang::En => "en",
            ScreenLang::Ko => "ko",
            ScreenLang::Ja => "ja",
            ScreenLang::Zh => "zh",
        }
    }
}

impl From<Lang> for ScreenLang {
    fn from(lang: Lang) -> Self {
        match lang {
            Lang::En => ScreenLang::En,
            Lang::Ko => ScreenLang::Ko,
        }
    }
}

thread_local! {
    /// The screen language of the run on this thread. None: no run set one.
    static RUN_LANG: std::cell::Cell<Option<ScreenLang>> = const { std::cell::Cell::new(None) };
}

/// Sets the screen language of the run on this thread.
pub fn set_run_lang(lang: ScreenLang) {
    RUN_LANG.with(|cell| cell.set(Some(lang)));
}

/// Takes the run's screen language away again.
pub fn clear_run_lang() {
    RUN_LANG.with(|cell| cell.set(None));
}

/// The run's screen language; `None` while none is set.
pub fn run_lang() -> Option<ScreenLang> {
    RUN_LANG.with(std::cell::Cell::get)
}

/// The language a screen is drawn in: the run's, else the painter's own.
pub fn screen_lang(painter: Lang) -> ScreenLang {
    run_lang().unwrap_or_else(|| painter.into())
}

/// One screen phrase in the four screen languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phrase {
    pub en: &'static str,
    pub ko: &'static str,
    pub ja: &'static str,
    pub zh: &'static str,
}

impl Phrase {
    /// The phrase as `lang` says it, placeholders not filled.
    pub fn in_lang(self, lang: ScreenLang) -> &'static str {
        match lang {
            ScreenLang::En => self.en,
            ScreenLang::Ko => self.ko,
            ScreenLang::Ja => self.ja,
            ScreenLang::Zh => self.zh,
        }
    }

    /// [`Phrase::in_lang`] with each `{name}` replaced by its value, made safe for a terminal by
    /// [`crate::ui::visible`], as [`crate::ui_text::fill`] does it: one pass, so a value that
    /// holds `{other}` is not expanded again, and a placeholder without a value stays as written.
    pub fn fill(self, lang: ScreenLang, values: &[(&str, &str)]) -> String {
        let mut out = String::new();
        let mut rest = self.in_lang(lang);
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}').map(|i| open + i) else {
                break;
            };
            out.push_str(&rest[..open]);
            let name = &rest[open + 1..close];
            match values.iter().find(|(n, _)| *n == name) {
                Some((_, value)) => out.push_str(&crate::ui::visible(value)),
                None => out.push_str(&rest[open..=close]),
            }
            rest = &rest[close + 1..];
        }
        out.push_str(rest);
        out
    }
}

/// Declares each phrase as a constant and lists all of them in [`ALL`].
macro_rules! phrases {
    ($($name:ident { en: $en:literal, ko: $ko:literal, ja: $ja:literal, zh: $zh:literal $(,)? })*) => {
        $(
            pub const $name: Phrase = Phrase { en: $en, ko: $ko, ja: $ja, zh: $zh };
        )*
        /// Every phrase with its name, for the completeness checks.
        pub const ALL: &[(&str, Phrase)] = &[$((stringify!($name), $name)),*];
    };
}

phrases! {
    // --- the word table of the update screens: `w()`, src/update_tux.rs:383-1041 ------------

    INSTALLED {
        en: "installed",
        ko: "설치본",
        ja: "インストール済み",
        zh: "已安装",
    }
    PACKAGE {
        en: "package",
        ko: "패키지",
        ja: "パッケージ",
        zh: "软件包",
    }
    LINK {
        en: "link",
        ko: "링크",
        ja: "リンク",
        zh: "链接",
    }
    NOT_INSTALLED {
        en: "none",
        ko: "없음",
        ja: "なし",
        zh: "无",
    }
    PROJECT_WORD {
        en: "project",
        ko: "프로젝트",
        ja: "プロジェクト",
        zh: "项目",
    }
    CHECKING {
        en: "Checking",
        ko: "검사",
        ja: "確認",
        zh: "检查",
    }
    CHANGES {
        en: "Changes",
        ko: "바뀔 것",
        ja: "変更内容",
        zh: "将要更改",
    }
    APPLYING {
        en: "Applied",
        ko: "적용",
        ja: "適用",
        zh: "已应用",
    }
    SKILLS {
        en: "skills",
        ko: "스킬",
        ja: "スキル",
        zh: "技能",
    }
    AGENTS {
        en: "agents",
        ko: "에이전트",
        ja: "エージェント",
        zh: "代理",
    }
    ROUTING {
        en: "routing",
        ko: "라우팅",
        ja: "ルーティング",
        zh: "路由",
    }
    CHECKED {
        en: "checked",
        ko: "검사",
        ja: "確認",
        zh: "已检查",
    }
    FOLDERS {
        en: "folders",
        ko: "폴더",
        ja: "フォルダー",
        zh: "文件夹",
    }
    // Parts that only a `skipped` or notice row names; `en` is the part id, so that the English
    // row stays as the result has it.
    STYLE_PART {
        en: "style",
        ko: "출력 스타일",
        ja: "出力スタイル",
        zh: "输出样式",
    }
    LANGUAGE_RULE {
        en: "language",
        ko: "언어 규칙",
        ja: "言語ルール",
        zh: "语言规则",
    }
    GUARD {
        en: "guard",
        ko: "가드",
        ja: "ガード",
        zh: "防护",
    }
    STYLE {
        en: "output style",
        ko: "출력 스타일",
        ja: "出力スタイル",
        zh: "输出样式",
    }
    BIN_NAMES {
        en: "command names",
        ko: "실행 파일 이름",
        ja: "コマンド名",
        zh: "命令名",
    }
    HOOKS {
        en: "hooks",
        ko: "훅",
        ja: "フック",
        zh: "钩子",
    }
    KEYS {
        en: "keys",
        ko: "키",
        ja: "キー",
        zh: "密钥",
    }
    KEY_IMPORT {
        en: "import into the vault (original kept)",
        ko: "금고로 가져오기(원본 유지)",
        ja: "保管庫に取り込み（元のファイルは残す）",
        zh: "导入密钥库（保留原文件）",
    }
    KEY_IN_VAULT {
        en: "already in the vault",
        ko: "이미 금고에 있음",
        ja: "保管庫に登録済み",
        zh: "已在密钥库中",
    }
    KEY_KEEP {
        en: "keep",
        ko: "그대로 둠",
        ja: "そのまま",
        zh: "保持不变",
    }
    REMAINING {
        en: "left to apply",
        ko: "남은 부분",
        ja: "未適用の項目",
        zh: "待应用部分",
    }
    HELD_PARTS {
        en: "left in conflict",
        ko: "충돌로 남은 부분",
        ja: "競合で残った項目",
        zh: "因冲突未处理的部分",
    }
    REMAINING_NEXT {
        en: "Fix the cause and run moai update again: it applies only what is left",
        ko: "원인을 고친 뒤 moai update 를 다시 실행하면 남은 부분만 이어서 적용해요",
        ja: "原因を直してから moai update を再実行すると、残りの部分だけが適用されます",
        zh: "解决原因后再次运行 moai update，只会应用剩余部分",
    }
    NOT_MATCHING {
        en: "read back differently from what was written",
        ko: "쓴 뒤 다시 읽은 내용이 달라요",
        ja: "書き込み後に読み直した内容が一致しません",
        zh: "写入后读回的内容不一致",
    }
    UP_TO_DATE {
        en: "up to date",
        ko: "최신",
        ja: "最新",
        zh: "已是最新",
    }
    TO_UPDATE {
        en: "to update",
        ko: "갱신",
        ja: "更新予定",
        zh: "待更新",
    }
    NEW {
        en: "new",
        ko: "새로",
        ja: "新規",
        zh: "新增",
    }
    CONFLICT {
        en: "conflict",
        ko: "충돌",
        ja: "競合",
        zh: "冲突",
    }
    SKIPPED {
        en: "skipped",
        ko: "건너뜀",
        ja: "スキップ",
        zh: "已跳过",
    }
    NOTICE {
        en: "notice",
        ko: "알림",
        ja: "お知らせ",
        zh: "提示",
    }
    BLOCKED {
        en: "blocked",
        ko: "막힘",
        ja: "ブロック",
        zh: "受阻",
    }
    OUTSIDE_LAYOUT {
        en: "running outside the version folders",
        ko: "버전 폴더 밖에서 실행 중",
        ja: "バージョンフォルダーの外で実行中",
        zh: "在版本文件夹之外运行",
    }
    NO_HOOK_SET {
        en: "no MoAI hook set in this project",
        ko: "이 프로젝트에 MoAI 훅 없음",
        ja: "このプロジェクトに MoAI のフックはありません",
        zh: "此项目中没有 MoAI 钩子",
    }
    NOT_GIT_TREE {
        en: "not inside a git work tree",
        ko: "git 작업 트리 밖이에요",
        ja: "git の作業ツリー内ではありません",
        zh: "不在 git 工作树中",
    }
    ALL_UP_TO_DATE {
        en: "Everything is up to date",
        ko: "모두 최신이에요",
        ja: "すべて最新です",
        zh: "全部已是最新",
    }
    NOT_WRITTEN {
        en: "Nothing was written.",
        ko: "쓰지 않았어요.",
        ja: "何も書き込んでいません。",
        zh: "未写入任何内容。",
    }
    NEXT_CONFIRM {
        en: "next: run it again in a terminal to answer, or",
        ko: "다음: 터미널에서 다시 실행해 답하거나",
        ja: "次の手順: ターミナルで再実行して回答するか、",
        zh: "下一步：在终端中重新运行并回答，或者",
    }
    STALE_REFUSED {
        en: "The plan changed after the preview; nothing was written — here is the new one",
        ko: "확인 사이에 계획이 바뀌어 쓰지 않았어요 — 새 미리보기예요",
        ja: "プレビューの後に計画が変わったため、何も書き込んでいません — 新しいプレビューです",
        zh: "预览之后计划发生了变化，未写入任何内容 — 以下是新的预览",
    }
    DONE {
        en: "Done",
        ko: "다 바꿨어요",
        ja: "完了",
        zh: "已完成",
    }
    PARTIAL {
        en: "Partly applied",
        ko: "일부만 바꿨어요",
        ja: "一部のみ適用しました",
        zh: "仅部分应用",
    }
    REVERT {
        en: "revert",
        ko: "되돌리기",
        ja: "元に戻す",
        zh: "撤销",
    }
    RELOAD {
        en: "running sessions need /reload",
        ko: "실행 중인 세션은 /reload 가 필요해요",
        ja: "実行中のセッションでは /reload が必要です",
        zh: "正在运行的会话需要 /reload",
    }
    SAME_AS {
        en: "the same files",
        ko: "같은 파일",
        ja: "同じファイル",
        zh: "相同的文件",
    }
    MORE {
        en: "more",
        ko: "외",
        ja: "ほか",
        zh: "另有",
    }
    GO_PENDING {
        en: "not moved yet (Go generation) — items to move:",
        ko: "아직 이전 전(Go 세대) — 옮길 항목",
        ja: "未移行（Go 世代）— 移行する項目:",
        zh: "尚未迁移（Go 版本）— 待迁移项目：",
    }
    PROJECT_NEXT {
        en: "Next: in each existing project, run /moai\u{a0}update in a session there to update the project's settings.",
        ko: "다음: 기존 프로젝트는 각 프로젝트의 세션에서 /moai\u{a0}update 를 실행해 프로젝트 설정을 꼭 업데이트하세요.",
        ja: "次の手順: 既存の各プロジェクトでは、そのプロジェクトのセッションで /moai\u{a0}update を実行し、プロジェクト設定を必ず更新してください。",
        zh: "下一步：在每个已有项目中，打开该项目的会话并运行 /moai\u{a0}update，务必更新项目设置。",
    }
    THIS_FOLDER {
        en: "this folder",
        ko: "이 폴더",
        ja: "このフォルダー",
        zh: "此文件夹",
    }
    GO_WAITING {
        en: "Go generation · waiting to move:",
        ko: "Go 세대 · 이전 대기",
        ja: "Go 世代 · 移行待ち:",
        zh: "Go 版本 · 等待迁移：",
    }
    SESSION_CHECKS {
        en: "MoAI project · the session's /moai update checks its settings",
        ko: "MoAI 프로젝트 · 설정 확인은 세션의 /moai update 가 해요",
        ja: "MoAI プロジェクト · 設定の確認はセッションの /moai update が行います",
        zh: "MoAI 项目 · 设置由会话中的 /moai update 检查",
    }
    CHANGED {
        en: "changed",
        ko: "바뀜",
        ja: "変更",
        zh: "已更改",
    }
    KEPT_MINE {
        en: "kept",
        ko: "내 것 유지",
        ja: "自分の版を保持",
        zh: "保留我的版本",
    }
    LINKED {
        en: "link",
        ko: "연결",
        ja: "リンク",
        zh: "链接",
    }
    LINKED_FILE {
        en: "linked",
        ko: "링크로 이어짐(같은 파일)",
        ja: "リンク済み（同じファイル）",
        zh: "已链接（同一文件）",
    }
    LINKED_NOTE {
        en: "(this folder is read through a link)",
        ko: "(이 프로필은 링크로 읽어요)",
        ja: "（このフォルダーはリンク経由で読み込まれます）",
        zh: "（此文件夹通过链接读取）",
    }
    NOT_LINKED {
        en: "not linked",
        ko: "링크 안 됨",
        ja: "未リンク",
        zh: "未链接",
    }
    NO_COPY_HERE {
        en: "moai keeps one copy in the default folder and writes none in this folder",
        ko: "moai는 기본 폴더에 사본 하나만 두고 이 폴더에는 쓰지 않아요",
        ja: "moai はデフォルトフォルダーにコピーを1つだけ置き、このフォルダーには書き込みません",
        zh: "moai 只在默认文件夹中保留一份副本，不向此文件夹写入",
    }
    REFERENCE_NOTE {
        en: "<reference> is the note that records who allowed the revert",
        ko: "<reference> 자리에는 되돌리기를 허락한 근거를 적어요",
        ja: "<reference> には、元に戻すことを誰が許可したかの記録を指定します",
        zh: "<reference> 处填写记录是谁允许撤销的依据",
    }
    CLEANUP {
        en: "cleanup (Go leftovers)",
        ko: "정리(Go 남은 것)",
        ja: "クリーンアップ（Go の残り）",
        zh: "清理（Go 遗留文件）",
    }
    ARCHIVE {
        en: "to archive",
        ko: "보관",
        ja: "アーカイブ予定",
        zh: "待归档",
    }
    KEEP {
        en: "kept",
        ko: "유지",
        ja: "保持",
        zh: "保留",
    }
    CLEANUP_NEXT {
        en: "the cleanup is confirmed on its own:",
        ko: "정리는 따로 확인해요:",
        ja: "クリーンアップは別に確認します:",
        zh: "清理需单独确认：",
    }
    CLEANED {
        en: "Cleaned up — archived:",
        ko: "정리했어요 — 보관",
        ja: "クリーンアップしました — アーカイブ:",
        zh: "清理完成 — 已归档：",
    }
    CLEANUP_FAILED {
        en: "Cleanup did not finish",
        ko: "정리가 끝나지 않았어요",
        ja: "クリーンアップが完了しませんでした",
        zh: "清理未完成",
    }
    HOME {
        en: "Go items (~/.moai)",
        ko: "Go 항목(~/.moai)",
        ja: "Go の項目（~/.moai）",
        zh: "Go 条目（~/.moai）",
    }
    RETIRE {
        en: "to retire",
        ko: "이동",
        ja: "退避予定",
        zh: "待移出",
    }
    HOME_NEXT {
        en: "the Go items are retired on their own:",
        ko: "Go 항목은 따로 확인해요:",
        ja: "Go の項目は別に確認します:",
        zh: "Go 条目需单独确认：",
    }
    CONFLICT_NEXT {
        en: "the conflicting files can be replaced after a backup (optional):",
        ko: "충돌한 파일은 백업을 만든 뒤 패키지 파일로 바꿀 수 있어요(선택):",
        ja: "競合したファイルは、バックアップを作成してからパッケージのファイルに置き換えられます（任意）:",
        zh: "冲突的文件可在备份后替换为软件包中的文件（可选）：",
    }
    FLOW_RULE_BACKUP {
        en: "Removed the earlier flow rule file — backup:",
        ko: "옛 flow 규칙 파일을 지웠어요 — 백업:",
        ja: "以前の flow ルールファイルを削除しました — バックアップ:",
        zh: "已删除旧的 flow 规则文件 — 备份：",
    }
    FLOW_RULE_FOLDER {
        en: "Removed the empty folder it left:",
        ko: "남은 빈 폴더도 치웠어요:",
        ja: "残った空のフォルダーも削除しました:",
        zh: "遗留的空文件夹也已删除：",
    }
    BACKUP_BLOCKED {
        en: "Backup folder unusable — left undone:",
        ko: "백업 폴더를 쓸 수 없어요 — 하지 않은 일:",
        ja: "バックアップフォルダーが使えません — 実行しなかった作業:",
        zh: "备份文件夹不可用 — 未执行的操作：",
    }
    HOST_BACKUP {
        en: "Backup folder made before the update wrote:",
        ko: "바꾸기 전에 만든 백업 폴더:",
        ja: "更新で書き込む前に作成したバックアップフォルダー:",
        zh: "更新写入前创建的备份文件夹：",
    }
    TO_REMOVE {
        en: "to remove",
        ko: "제거",
        ja: "削除予定",
        zh: "待删除",
    }
    TO_ADOPT {
        en: "to adopt",
        ko: "기록 예정",
        ja: "登録予定",
        zh: "待登记",
    }
    ADOPTED {
        en: "adopted",
        ko: "기록함",
        ja: "登録済み",
        zh: "已登记",
    }
    HELD {
        en: "held",
        ko: "보류",
        ja: "保留",
        zh: "暂缓",
    }
    MODEL_SAVED {
        en: "Model settings saved",
        ko: "모델 설정을 저장했어요",
        ja: "モデル設定を保存しました",
        zh: "模型设置已保存",
    }
    MODEL_LEFT {
        en: "Model settings left as they were",
        ko: "모델 설정은 그대로예요",
        ja: "モデル設定は変更していません",
        zh: "模型设置保持原样",
    }
    MODEL_DECLINED {
        en: "Model settings not saved",
        ko: "모델 설정을 저장하지 않았어요",
        ja: "モデル設定は保存していません",
        zh: "模型设置未保存",
    }
    MODEL_CANCELLED {
        en: "Model questions cancelled — nothing saved",
        ko: "모델 질문을 취소했어요 — 저장한 것은 없어요",
        ja: "モデルの質問を中止しました — 何も保存していません",
        zh: "已取消模型问题 — 未保存任何内容",
    }
    MODEL_PROBLEM {
        en: "Model settings problem",
        ko: "모델 설정 문제",
        ja: "モデル設定の問題",
        zh: "模型设置问题",
    }
    RETIRED {
        en: "Retired — moved to a dated backup:",
        ko: "옮겼어요 — 날짜 백업으로",
        ja: "退避しました — 日付付きのバックアップに移動:",
        zh: "已移出 — 移至带日期的备份：",
    }
    HOME_FAILED {
        en: "Retiring the Go items did not finish",
        ko: "Go 항목 옮기기가 끝나지 않았어요",
        ja: "Go の項目の退避が完了しませんでした",
        zh: "Go 条目移出未完成",
    }
    SWITCH {
        en: "moai switch script",
        ko: "moai 전환 스크립트",
        ja: "moai 切り替えスクリプト",
        zh: "moai 切换脚本",
    }
    SWITCH_REPLACE {
        en: "→ a link to the Rust launcher · the old script is kept as moai.before-<UTC>",
        ko: "Rust 런처 링크로 바꿔요 · 옛 파일은 moai.before-<UTC> 로 남겨요",
        ja: "→ Rust ランチャーへのリンクにします · 古いスクリプトは moai.before-<UTC> として残します",
        zh: "→ 改为指向 Rust 启动器的链接 · 旧脚本保留为 moai.before-<UTC>",
    }
    SWITCH_LEFT {
        en: "left as it is — not a script this update knows",
        ko: "건드리지 않아요 — 아는 스크립트가 아니에요",
        ja: "そのままにします — この更新が認識できるスクリプトではありません",
        zh: "保持原样 — 本次更新无法识别该脚本",
    }
    SWITCH_HELD {
        en: "waits — this build is not inside the state folder's versions/<v>/bin/, so no launcher link can be made; install it there, then preview again",
        ko: "기다려요 — 이 빌드가 상태 폴더의 versions/<v>/bin/ 안에 없어요. 그쪽에 설치하고 미리보기를 다시 하세요",
        ja: "待機中 — このビルドは状態フォルダーの versions/<v>/bin/ にないため、ランチャーのリンクを作れません。そこにインストールしてから、もう一度プレビューしてください",
        zh: "等待中 — 此构建不在状态文件夹的 versions/<v>/bin/ 内，无法创建启动器链接；请安装到该位置后重新预览",
    }
    SWITCH_NEXT {
        en: "the switch script is replaced by a link on its own:",
        ko: "전환 스크립트는 따로 확인해요:",
        ja: "切り替えスクリプトは別に確認します:",
        zh: "切换脚本需单独确认：",
    }
    SWITCH_DONE {
        en: "Switch script replaced by a link to the Rust launcher — the old file:",
        ko: "전환 스크립트를 Rust 런처 링크로 바꿨어요 — 옛 파일:",
        ja: "切り替えスクリプトを Rust ランチャーへのリンクに置き換えました — 古いファイル:",
        zh: "切换脚本已替换为指向 Rust 启动器的链接 — 旧文件：",
    }
    SWITCH_REVERTED {
        en: "Switch script put back from the saved old file",
        ko: "전환 스크립트를 저장해 둔 옛 파일로 되돌렸어요",
        ja: "保存しておいた古いファイルから切り替えスクリプトを復元しました",
        zh: "已用保存的旧文件恢复切换脚本",
    }
    SWITCH_FAILED {
        en: "Replacing the switch script did not finish",
        ko: "전환 스크립트 바꾸기가 끝나지 않았어요",
        ja: "切り替えスクリプトの置き換えが完了しませんでした",
        zh: "切换脚本替换未完成",
    }
    GIT_HOOKS {
        en: "git hooks",
        ko: "git 훅",
        ja: "git フック",
        zh: "git 钩子",
    }
    GIT_HOOKS_NEXT {
        en: "the git hooks are confirmed on their own:",
        ko: "git 훅은 따로 확인해요:",
        ja: "git フックは別に確認します:",
        zh: "git 钩子需单独确认：",
    }
    GIT_HOOKS_DONE {
        en: "Git hooks applied — the retire record:",
        ko: "git 훅을 바꿨어요 — 사용하지 않는 훅 보관:",
        ja: "git フックを適用しました — 退避の記録:",
        zh: "git 钩子已应用 — 移出记录：",
    }
    GIT_HOOKS_FAILED {
        en: "Applying the git hooks did not finish",
        ko: "git 훅 바꾸기가 끝나지 않았어요",
        ja: "git フックの適用が完了しませんでした",
        zh: "git 钩子应用未完成",
    }

    // --- counts and composed lines ----------------------------------------------------------

    // `count`, src/update_tux.rs:1043-1050.
    COUNT {
        en: "{n}",
        ko: "{n}개",
        ja: "{n}件",
        zh: "{n} 个",
    }
    // `counted`, src/update_tux.rs:1052-1059; `{word}` is one of the words above.
    COUNTED {
        en: "{n} {word}",
        ko: "{word} {n}개",
        ja: "{word} {n}件",
        zh: "{word} {n} 个",
    }
    // The changed files of one host row, src/update_tux.rs:3111, 3177, 3195.
    HOST_CHANGED {
        en: "{n} changed",
        ko: "{n}개 바뀜",
        ja: "{n}件変更",
        zh: "已更改 {n} 个",
    }
    // The total in the closing status line, src/update_tux.rs:3275-3280.
    HEAD_TOTAL {
        en: "{n} changed",
        ko: "{n}개",
        ja: "{n}件",
        zh: "共 {n} 个",
    }
    // The totals line, src/update_tux.rs:2891-2915.
    TOTAL_SKILLS {
        en: "skills {host} {n} checked",
        ko: "스킬 {host} {n} 검사",
        ja: "スキル {host} {n}件確認",
        zh: "技能 {host} 已检查 {n} 个",
    }
    TOTAL_AGENTS {
        en: "agents {n} checked",
        ko: "에이전트 {n} 검사",
        ja: "エージェント {n}件確認",
        zh: "代理已检查 {n} 个",
    }
    TOTAL_ROUTING {
        en: "routing {n} folders",
        ko: "라우팅 폴더 {n}",
        ja: "ルーティングのフォルダー {n}件",
        zh: "路由文件夹 {n} 个",
    }
    // src/update_tux.rs:2749-2753.
    SAME_FILES {
        en: "the same {n} files",
        ko: "같은 파일 {n}개",
        ja: "同じファイル {n}件",
        zh: "相同的 {n} 个文件",
    }
    // src/update_tux.rs:2783-2791.
    MORE_NAMES {
        en: "… {n} more",
        ko: "… 외 {n}개",
        ja: "… ほか {n}件",
        zh: "… 另有 {n} 个",
    }
    // `nothing_left`, src/update_tux.rs:2402-2411: the caller picks ONE when the count is 1.
    NOTHING_LEFT_ONE {
        en: "Nothing was applied in this run. 1 row needs you:",
        ko: "이번 실행에서 적용할 것은 없어요. 1개는 직접 처리해야 해요:",
        ja: "今回の実行で適用したものはありません。1件は手動での対応が必要です:",
        zh: "本次运行未应用任何内容。有 1 项需要您处理：",
    }
    NOTHING_LEFT_MANY {
        en: "Nothing was applied in this run. {n} rows need you:",
        ko: "이번 실행에서 적용할 것은 없어요. {n}개는 직접 처리해야 해요:",
        ja: "今回の実行で適用したものはありません。{n}件は手動での対応が必要です:",
        zh: "本次运行未应用任何内容。有 {n} 项需要您处理：",
    }

    // --- lines written outside the word table, src/update_tux.rs -----------------------------

    // `conflict_next_text`, src/update_tux.rs:1276-1281.
    CONFLICT_RESOLVE {
        en: "to resolve, compare yours with the new file and keep one: diff {new_file}",
        ko: "해결하려면 내 파일과 새 파일을 비교해 하나를 고르세요: diff {new_file}",
        ja: "解決するには、自分のファイルと新しいファイルを比べてどちらかを残します: diff {new_file}",
        zh: "解决方法：比较您的文件和新文件，保留其中一个：diff {new_file}",
    }
    // The held flow rule note, src/update_tux.rs:1558.
    WAITS_UNTIL_RESOLVED {
        en: "{file} waits until that is resolved",
        ko: "{file} 파일은 그 문제가 해결될 때까지 기다려요",
        ja: "{file} は、それが解決されるまで保留します",
        zh: "{file} 需等该问题解决后再处理",
    }
    // `run_lines`, src/update_tux.rs:1954-1959.
    FILES_READ_BACK {
        en: "{checked} written skill files read back, every hash matches",
        ko: "쓴 스킬 파일 {checked}개를 다시 읽었고 해시가 모두 맞아요",
        ja: "書き込んだスキルファイル {checked}件を読み直し、すべてのハッシュが一致しました",
        zh: "已读回写入的 {checked} 个技能文件，哈希全部一致",
    }
    // `go_aside_next`, src/update_tux.rs:2226-2230.
    GO_ASIDE_HEAD {
        en: "The first moai on PATH is the Go edition (v3). To stop it if it runs (SIGTERM once) and move it aside:",
        ko: "PATH 의 첫 moai 가 Go 세대(v3)예요. 돌고 있으면 종료하고(SIGTERM 한 번) 백업 이름으로 옮기려면:",
        ja: "PATH の先頭の moai は Go 版（v3）です。実行中なら停止し（SIGTERM を1回）、別名に退避するには:",
        zh: "PATH 中的第一个 moai 是 Go 版本（v3）。如需停止正在运行的进程（发送一次 SIGTERM）并将其移到一旁：",
    }
    // `go_aside_done`, src/update_tux.rs:3022-3075.
    GO_MOVED {
        en: "Moved the Go moai aside, nothing was deleted: {path}",
        ko: "Go moai 를 옮겼어요, 아무것도 지우지 않았어요: {path}",
        ja: "Go 版の moai を退避しました。何も削除していません: {path}",
        zh: "已将 Go 版 moai 移到一旁，未删除任何内容：{path}",
    }
    GO_MOVE_FAILED {
        en: "Could not move the Go moai: {error}",
        ko: "Go moai 를 옮기지 못했어요: {error}",
        ja: "Go 版の moai を退避できませんでした: {error}",
        zh: "无法移动 Go 版 moai：{error}",
    }
    SIGNALLED {
        en: "Sent SIGTERM to",
        ko: "SIGTERM 을 보낸 프로세스",
        ja: "SIGTERM を送ったプロセス",
        zh: "已发送 SIGTERM 的进程",
    }
    LEFT_ALONE {
        en: "Left alone (no longer that file)",
        ko: "더 이상 그 파일이 아니라 건드리지 않은 프로세스",
        ja: "そのファイルではなくなったため、何もしなかったプロセス",
        zh: "未处理的进程（已不再是该文件）",
    }
    STILL_RUNNING {
        en: "Still running after 10 seconds (not signalled again)",
        ko: "10초 뒤에도 돌고 있는 프로세스(다시 건드리지 않아요)",
        ja: "10秒後も実行中のプロセス（再送はしません）",
        zh: "10 秒后仍在运行的进程（不再发送信号）",
    }
    TO_UNDO {
        en: "To undo it:",
        ko: "되돌리려면:",
        ja: "元に戻すには:",
        zh: "撤销方法：",
    }
    // `backup_blocked_note`, `step_words`, src/update_tux.rs:2347-2363.
    STEP_CONFLICT_REPLACE {
        en: "replacing the conflicting files",
        ko: "충돌한 파일 바꾸기",
        ja: "競合したファイルの置き換え",
        zh: "替换冲突文件",
    }
    STEP_ADOPT {
        en: "adopting the unowned files",
        ko: "주인 없는 파일 넘겨받기",
        ja: "所有者のないファイルの引き継ぎ",
        zh: "接管无归属的文件",
    }
    STEP_BACKUP_REPLACE {
        en: "backing up and replacing the folder",
        ko: "백업한 뒤 폴더 바꾸기",
        ja: "フォルダーのバックアップと置き換え",
        zh: "备份并替换文件夹",
    }
    STEP_FLOW_RULE_REMOVAL {
        en: "removing the earlier flow rule file",
        ko: "옛 flow 규칙 파일 지우기",
        ja: "以前の flow ルールファイルの削除",
        zh: "删除旧的 flow 规则文件",
    }
    STEP_REMOVE_DROPPED {
        en: "moving the files the new version dropped",
        ko: "새 버전에서 빠진 파일 치우기",
        ja: "新しいバージョンで削除されたファイルの退避",
        zh: "移走新版本中已去掉的文件",
    }

    // --- tidy, src/update_tux/tidy.rs ---------------------------------------------------------

    // `check_row`, src/update_tux/tidy.rs:80-108.
    TIDY_SCOPE_ALL {
        en: "~/.moai (all projects)",
        ko: "~/.moai (모든 프로젝트)",
        ja: "~/.moai（すべてのプロジェクト）",
        zh: "~/.moai（所有项目）",
    }
    TIDY_COUNTS {
        en: "{scope}: {archive} to archive · {delete} to delete · {held} held · {kept} kept",
        ko: "{scope}: 보관 {archive}개 · 삭제 {delete}개 · 보류 {held}개 · 유지 {kept}개",
        ja: "{scope}: アーカイブ予定 {archive}件 · 削除予定 {delete}件 · 保留 {held}件 · 保持 {kept}件",
        zh: "{scope}：待归档 {archive} 个 · 待删除 {delete} 个 · 暂缓 {held} 个 · 保留 {kept} 个",
    }
    TIDY_PARTLY_SCANNED {
        en: " · partly scanned",
        ko: " · 일부만 훑었어요",
        ja: " · 一部のみスキャン",
        zh: " · 仅扫描了一部分",
    }
    // `tidy_next`, src/update_tux/tidy.rs:120-209.
    TIDY_CANDIDATES {
        en: "what tidy can archive or delete:",
        ko: "tidy가 보관하거나 지울 수 있는 항목:",
        ja: "tidy でアーカイブまたは削除できる項目:",
        zh: "tidy 可归档或删除的项目：",
    }
    TIDY_PROJECT_TAG {
        en: " · project {project}",
        ko: " · 프로젝트 {project}",
        ja: " · プロジェクト {project}",
        zh: " · 项目 {project}",
    }
    TIDY_RECENT {
        en: " · changed in the last 24 hours",
        ko: " · 24시간 안에 바뀜",
        ja: " · 24時間以内に変更あり",
        zh: " · 24 小时内有改动",
    }
    TIDY_PROJECT_GROUP {
        en: "project {label}",
        ko: "프로젝트 {label}",
        ja: "プロジェクト {label}",
        zh: "项目 {label}",
    }
    // `Msg::MoreRows` of src/ui_text.rs:311-312, as src/update_tux/tidy.rs:168-172 draws it.
    MORE_ROWS {
        en: "{ellipsis} {count} more",
        ko: "{ellipsis} 외 {count}개",
        ja: "{ellipsis} ほか {count}件",
        zh: "{ellipsis} 另有 {count} 个",
    }
    TIDY_UNCONFIRMABLE {
        en: "the walk reached only part of the folder, so this list cannot be confirmed; preview again when the machine is idle.",
        ko: "일부만 훑어서 이 목록은 확인할 수 없어요. 컴퓨터가 바쁘지 않을 때 미리보기를 다시 해 주세요.",
        ja: "フォルダーの一部しか走査できなかったため、この一覧は確定できません。マシンに余裕があるときに、もう一度プレビューしてください。",
        zh: "仅扫描到文件夹的一部分，因此无法确认此列表；请在电脑空闲时重新预览。",
    }
    TIDY_PICK {
        en: "the items you pick are run on their own (one --tidy-pick each):",
        ko: "고른 항목만 따로 실행해요(항목마다 --tidy-pick 하나씩):",
        ja: "選んだ項目だけを別に実行します（項目ごとに --tidy-pick を1つ）:",
        zh: "仅单独执行您选择的项目（每项一个 --tidy-pick）：",
    }
    // `tidy_done`, src/update_tux/tidy.rs:224-267.
    TIDY_DONE {
        en: "Tidy done",
        ko: "tidy 완료",
        ja: "tidy が完了しました",
        zh: "tidy 已完成",
    }
    TIDY_PARTLY_DONE {
        en: "Tidy partly done",
        ko: "tidy 일부만 완료",
        ja: "tidy は一部のみ完了しました",
        zh: "tidy 仅部分完成",
    }
    TIDY_NOT_FINISHED {
        en: "Tidy did not finish",
        ko: "tidy 실패",
        ja: "tidy が完了しませんでした",
        zh: "tidy 未完成",
    }
    TIDY_NO_RECEIPT {
        en: "The tidy receipt file was not written",
        ko: "tidy receipt 파일을 쓰지 못했어요",
        ja: "tidy のレシートファイルを書き込めませんでした",
        zh: "未能写入 tidy 回执文件",
    }
    // The action and state words a tidy row prints from the result
    // (src/update_tux/tidy.rs:131-135, 249-257). "skipped" and "kept" are SKIPPED and KEEP.
    TIDY_ARCHIVE {
        en: "archive",
        ko: "보관",
        ja: "アーカイブ",
        zh: "归档",
    }
    TIDY_DELETE {
        en: "delete",
        ko: "삭제",
        ja: "削除",
        zh: "删除",
    }
    TIDY_ARCHIVED {
        en: "archived",
        ko: "보관 완료",
        ja: "アーカイブ済み",
        zh: "已归档",
    }
    TIDY_DELETED {
        en: "deleted",
        ko: "삭제 완료",
        ja: "削除済み",
        zh: "已删除",
    }
    // Archived, then only part of the source could be removed (src/tidy/apply.rs).
    TIDY_PARTLY_REMOVED {
        en: "partly_removed",
        ko: "일부만 삭제",
        ja: "一部のみ削除",
        zh: "仅部分删除",
    }
    TIDY_ITEM_FAILED {
        en: "failed",
        ko: "실패",
        ja: "失敗",
        zh: "失败",
    }

    // --- the model, effort, permission mode and keep questions, src/model_effort_questions.rs --

    // Line 74.
    Q_TOOLS {
        en: "Which coding tools do you want to set up?",
        ko: "어떤 코딩 도구를 설정할까요?",
        ja: "どのコーディングツールを設定しますか？",
        zh: "要设置哪些编程工具？",
    }
    // Line 117; a role question (lines 252-259) fills `{tool}` with "Claude (leader)".
    Q_MODEL {
        en: "{tool}: which model?",
        ko: "{tool}: 어떤 모델을 쓸까요?",
        ja: "{tool}: どのモデルを使いますか？",
        zh: "{tool}：使用哪个模型？",
    }
    // Line 144.
    Q_EFFORT {
        en: "{tool}: which effort for that model?",
        ko: "{tool}: 그 모델의 effort는 어느 것으로 할까요?",
        ja: "{tool}: そのモデルの effort はどれにしますか？",
        zh: "{tool}：该模型使用哪个 effort（推理强度）？",
    }
    // Lines 166-170.
    Q_ACCESS {
        en: "Permission mode of a plain `moai cc`.\n`moai cc` uses the account of your Claude Code login; `moai glm` uses the GLM key saved by moai and always starts in the permission bypass, whatever you pick here. The role runs (-l, -a) also keep starting in the permission bypass.\nIn which permission mode should `moai cc` start?",
        ko: "역할 없이 실행하는 `moai cc`의 권한 모드예요.\n`moai cc`는 Claude Code에 로그인한 계정을 써요. `moai glm`은 moai에 저장한 GLM 키를 쓰고, 여기서 무엇을 고르든 항상 권한 우회(bypass)로 시작해요. 역할 실행(-l, -a)도 계속 권한 우회로 시작해요.\n`moai cc`를 어떤 권한 모드로 시작할까요?",
        ja: "ロールを指定しない `moai cc` の権限モードです。\n`moai cc` は Claude Code にログインしているアカウントを使います。`moai glm` は moai に保存した GLM キーを使い、ここで何を選んでも常に権限バイパスで起動します。ロール実行（-l, -a）も引き続き権限バイパスで起動します。\n`moai cc` をどの権限モードで起動しますか？",
        zh: "不带角色直接运行 `moai cc` 时的权限模式。\n`moai cc` 使用您登录 Claude Code 的账号；`moai glm` 使用 moai 保存的 GLM 密钥，无论这里选择什么，都始终以绕过权限（bypass）模式启动。角色运行（-l, -a）同样继续以绕过权限模式启动。\n`moai cc` 应以哪种权限模式启动？",
    }
    // Lines 176-177.
    Q_ACCESS_AUTO {
        en: "Auto mode (recommended): most actions run without asking; a classifier model blocks risky ones such as curl|bash, production deploys, force pushes and secret writes",
        ko: "자동 모드(권장): 대부분의 작업은 묻지 않고 실행해요. curl|bash, 프로덕션 배포, 강제 푸시, 비밀 값 쓰기처럼 위험한 작업은 분류 모델이 막아요",
        ja: "自動モード（推奨）: ほとんどの操作は確認なしで実行します。curl|bash、本番環境へのデプロイ、強制プッシュ、シークレットの書き込みといった危険な操作は、分類モデルがブロックします",
        zh: "自动模式（推荐）：大多数操作无需询问直接执行；分类模型会拦截 curl|bash、生产环境部署、强制推送和写入密钥等高风险操作",
    }
    // Lines 182-183; the quoted warning is `BYPASS_WARNING` (line 153) and stays in English.
    Q_ACCESS_FULL {
        en: "Permission bypass: every tool call runs without asking and nothing blocks a risky one; Claude Code's documentation says \"Isolated containers and VMs only\"",
        ko: "권한 우회: 모든 도구 호출을 묻지 않고 실행하고, 위험한 호출도 아무것도 막지 않아요. Claude Code 문서의 경고는 \"Isolated containers and VMs only\"(격리된 컨테이너와 VM에서만 쓰세요)예요",
        ja: "権限バイパス: すべてのツール呼び出しを確認なしで実行し、危険な呼び出しも一切ブロックされません。Claude Code のドキュメントには \"Isolated containers and VMs only\"（隔離されたコンテナと VM でのみ使用すること）とあります",
        zh: "绕过权限：所有工具调用无需询问直接执行，危险调用也没有任何拦截；Claude Code 文档的警告是 \"Isolated containers and VMs only\"（仅限在隔离的容器和虚拟机中使用）",
    }
    // Lines 264-268.
    Q_KEEP {
        en: "Keep these model settings, or set them again?",
        ko: "이 모델 설정을 그대로 둘까요, 다시 설정할까요?",
        ja: "このモデル設定を維持しますか、設定し直しますか？",
        zh: "保留这些模型设置，还是重新设置？",
    }
    Q_KEEP_THEM {
        en: "Keep them",
        ko: "그대로 두기",
        ja: "維持する",
        zh: "保留",
    }
    Q_SET_AGAIN {
        en: "Set them again",
        ko: "다시 설정하기",
        ja: "設定し直す",
        zh: "重新设置",
    }
    // `show_saved`, lines 276-294.
    Q_IN_USE {
        en: "Model settings in use now:",
        ko: "지금 쓰는 모델 설정:",
        ja: "現在使用中のモデル設定:",
        zh: "当前使用的模型设置：",
    }
    Q_SOURCE_SAVED {
        en: "saved",
        ko: "저장한 값",
        ja: "保存済み",
        zh: "已保存",
    }
    Q_SOURCE_DEFAULT {
        en: "default",
        ko: "기본값",
        ja: "デフォルト",
        zh: "默认",
    }
    Q_UNSUPPORTED {
        en: "  saved but not supported: {path}",
        ko: "  저장돼 있지만 지원하지 않음: {path}",
        ja: "  保存されていますが未対応: {path}",
        zh: "  已保存但不受支持：{path}",
    }
    // `show`, lines 316-329; the `: ` after a hint is the caller's.
    Q_DEFAULT_MARK {
        en: " (default)",
        ko: " (기본값)",
        ja: " (デフォルト)",
        zh: " (默认)",
    }
    Q_HINT_MANY {
        en: "Numbers separated by commas, Enter for the default",
        ko: "번호를 쉼표로 구분해 입력하세요. Enter는 기본값이에요",
        ja: "番号をカンマ区切りで入力してください。Enter でデフォルト",
        zh: "输入编号，用逗号分隔；按 Enter 使用默认值",
    }
    Q_HINT_ONE {
        en: "One number, Enter for the default",
        ko: "번호 하나를 입력하세요. Enter는 기본값이에요",
        ja: "番号を1つ入力してください。Enter でデフォルト",
        zh: "输入一个编号；按 Enter 使用默认值",
    }
    // `ask`, line 371.
    Q_NOT_A_NUMBER {
        en: "That is not one of the numbers above.",
        ko: "위에 있는 번호가 아니에요.",
        ja: "上の番号のいずれでもありません。",
        zh: "这不是上面列出的编号。",
    }

    // --- the GLM key step, `glm_key_step_in`, src/model_effort_questions.rs:916-1020 ----------

    KEY_WORKSPACE_UNRESOLVED {
        en: "The workspace of this folder could not be resolved, so the glm key entry was skipped (once it resolves, run `moai key-set glm --prompt` in the project).",
        ko: "이 폴더의 작업 공간을 확인할 수 없어 glm 키 입력을 건너뛰었어요(확인되면 프로젝트에서 `moai key-set glm --prompt` 를 실행하세요).",
        ja: "このフォルダーのワークスペースを特定できないため、glm キーの入力をスキップしました（特定できるようになったら、プロジェクトで `moai key-set glm --prompt` を実行してください）。",
        zh: "无法确定此文件夹所属的工作区，已跳过 glm 密钥输入（可确定后，请在项目中运行 `moai key-set glm --prompt`）。",
    }
    KEY_PROJECT_BOUND {
        en: "This project uses the GLM key named {name}; change it with `moai key-use glm <name>`.",
        ko: "이 프로젝트는 {name} 이름의 GLM 키를 써요. 바꾸려면 `moai key-use glm <name>` 을 실행하세요.",
        ja: "このプロジェクトは {name} という名前の GLM キーを使っています。変更するには `moai key-use glm <name>` を実行してください。",
        zh: "此项目使用名为 {name} 的 GLM 密钥；如需更改，请运行 `moai key-use glm <name>`。",
    }
    KEY_NOT_ASKED {
        en: "No glm key was asked for or written: {reason} (next: {next})",
        ko: "glm 키는 묻지도 쓰지도 않았어요: {reason} (다음: {next})",
        ja: "glm キーの確認も書き込みも行いませんでした: {reason}（次の手順: {next}）",
        zh: "未询问也未写入 glm 密钥：{reason}（下一步：{next}）",
    }
    // `{shared_new}` and `{shared_kept}` take the two KEY_SHARED_* phrases outside a project and
    // nothing inside one; each language carries its own spacing before them.
    KEY_SHARED_NEW {
        en: " This folder is not inside a project, so the key is shared by every project.",
        ko: " 이 폴더는 프로젝트 안이 아니라서 모든 프로젝트가 이 키를 함께 써요.",
        ja: "このフォルダーはプロジェクト内にないため、キーはすべてのプロジェクトで共有されます。",
        zh: "此文件夹不在项目中，因此该密钥由所有项目共用。",
    }
    KEY_SHARED_KEPT {
        en: " This folder is not inside a project, so the key, old or new, is shared by every project.",
        ko: " 이 폴더는 프로젝트 안이 아니라서 기존 키든 새 키든 모든 프로젝트가 함께 써요.",
        ja: "このフォルダーはプロジェクト内にないため、既存のキーでも新しいキーでも、すべてのプロジェクトで共有されます。",
        zh: "此文件夹不在项目中，因此无论旧密钥还是新密钥，都由所有项目共用。",
    }
    KEY_SHARED_UNREADABLE {
        en: "The shared GLM key in the key vault cannot be read. This folder is not inside a project, so the key is shared by every project. Press Enter to leave it as it is, or type n to enter a new one.",
        ko: "키 금고의 공용 GLM 키를 읽을 수 없어요. 이 폴더는 프로젝트 안이 아니라서 모든 프로젝트가 이 키를 함께 써요. 그대로 두려면 Enter를, 새 키를 넣으려면 n을 입력하세요.",
        ja: "キー保管庫の共有 GLM キーを読み取れません。このフォルダーはプロジェクト内にないため、キーはすべてのプロジェクトで共有されます。そのままにするには Enter を押し、新しいキーを入力するには n と入力してください。",
        zh: "无法读取密钥库中的共享 GLM 密钥。此文件夹不在项目中，因此该密钥由所有项目共用。按 Enter 保持不变，或输入 n 以输入新密钥。",
    }
    KEY_PRESENT {
        en: "A GLM key is already in the key vault.{shared_kept} Press Enter to keep it, or type n to enter a new one.",
        ko: "키 금고에 GLM 키가 이미 있어요.{shared_kept} 그대로 쓰려면 Enter를, 새 키를 넣으려면 n을 입력하세요.",
        ja: "キー保管庫には GLM キーがすでにあります。{shared_kept}そのまま使うには Enter を押し、新しいキーを入力するには n と入力してください。",
        zh: "密钥库中已有 GLM 密钥。{shared_kept}按 Enter 保留，或输入 n 以输入新密钥。",
    }
    KEY_NEEDED {
        en: "The glm pick needs a GLM API key.{shared_new} The input is hidden on a terminal and is stored only in the key vault; press Enter to skip.",
        ko: "glm을 고르려면 GLM API 키가 필요해요.{shared_new} 터미널에서는 입력이 보이지 않고, 키 금고에만 저장해요. 건너뛰려면 Enter를 누르세요.",
        ja: "glm を使うには GLM API キーが必要です。{shared_new}ターミナルでは入力内容は表示されず、キー保管庫にのみ保存されます。スキップするには Enter を押してください。",
        zh: "选择 glm 需要 GLM API 密钥。{shared_new}在终端中输入内容不会显示，且仅保存在密钥库中；按 Enter 跳过。",
    }
    KEY_NONE_ENTERED {
        en: "No key was entered; the key entry was skipped.",
        ko: "키를 입력하지 않아 키 입력을 건너뛰었어요.",
        ja: "キーが入力されなかったため、キーの入力をスキップしました。",
        zh: "未输入密钥，已跳过密钥输入。",
    }
    KEY_SKIPPED {
        en: "The key entry was skipped: {reason}",
        ko: "키 입력을 건너뛰었어요: {reason}",
        ja: "キーの入力をスキップしました: {reason}",
        zh: "已跳过密钥输入：{reason}",
    }
    KEY_NOT_STORED {
        en: "The key could not be stored: {reason}",
        ko: "키를 저장하지 못했어요: {reason}",
        ja: "キーを保存できませんでした: {reason}",
        zh: "无法保存密钥：{reason}",
    }
    // The hidden prompt line, `Msg::KeySetPrompt` of src/ui_text.rs:356-357, drawn by
    // src/key_prompt.rs:134-145.
    KEY_PROMPT {
        en: "Enter the {provider} key (hidden: nothing shows while you type)",
        ko: "{provider} 키를 입력하세요(숨김: 입력하는 동안 아무것도 보이지 않아요)",
        ja: "{provider} キーを入力してください（非表示: 入力中は何も表示されません）",
        zh: "请输入 {provider} 密钥（隐藏输入：输入时不显示任何内容）",
    }

    // --- the save preview and the alias pin, src/update_models.rs ----------------------------

    // `preview`, lines 142-182.
    PREVIEW_HEAD {
        en: "Model settings that would be saved:",
        ko: "저장할 모델 설정:",
        ja: "保存するモデル設定:",
        zh: "将要保存的模型设置：",
    }
    PREVIEW_NOTHING_SAVED {
        en: "nothing saved",
        ko: "저장한 값 없음",
        ja: "未保存",
        zh: "未保存过",
    }
    PREVIEW_ACCESS {
        en: "  permission mode of `moai cc`: {from} -> {to}",
        ko: "  `moai cc`의 권한 모드: {from} -> {to}",
        ja: "  `moai cc` の権限モード: {from} -> {to}",
        zh: "  `moai cc` 的权限模式：{from} -> {to}",
    }
    PREVIEW_SPLIT {
        en: "  the single entry becomes a leader and an agent entry: {path}",
        ko: "  하나였던 항목을 leader 항목과 agent 항목으로 나눠요: {path}",
        ja: "  1つの項目を leader と agent の項目に分けます: {path}",
        zh: "  原来的单一条目将拆分为 leader 和 agent 两个条目：{path}",
    }
    PREVIEW_ALIASES {
        en: "  glm model aliases (opus, sonnet, haiku, fable): {value}",
        ko: "  glm 모델 별칭(opus, sonnet, haiku, fable): {value}",
        ja: "  glm のモデルエイリアス（opus, sonnet, haiku, fable）: {value}",
        zh: "  glm 模型别名（opus, sonnet, haiku, fable）：{value}",
    }
    PREVIEW_ALIAS_FOLLOW {
        en: "follow the launch model",
        ko: "실행 모델을 따라요",
        ja: "起動モデルに合わせる",
        zh: "跟随启动模型",
    }
    PREVIEW_ALIAS_DEFAULT {
        en: "keep the default table",
        ko: "기본 표를 유지해요",
        ja: "デフォルトの対応表を維持する",
        zh: "保留默认对照表",
    }
    PREVIEW_UNSUPPORTED_KEPT {
        en: "  saved but not supported, kept unchanged: {path}",
        ko: "  저장돼 있지만 지원하지 않아 그대로 둠: {path}",
        ja: "  保存されていますが未対応のため、変更しません: {path}",
        zh: "  已保存但不受支持，保持不变：{path}",
    }
    PREVIEW_SAVE {
        en: "Save these model settings? [y/N] ",
        ko: "이 모델 설정을 저장할까요? [y/N] ",
        ja: "このモデル設定を保存しますか？ [y/N] ",
        zh: "保存这些模型设置吗？ [y/N] ",
    }
    // `ask_alias_pin`, lines 317-323.
    ALIAS_KEEP_PINNED {
        en: "Keep the glm model aliases (opus, sonnet, haiku, fable) pinned to the launch model? [Y/n] ",
        ko: "glm 모델 별칭(opus, sonnet, haiku, fable)을 계속 실행 모델에 고정할까요? [Y/n] ",
        ja: "glm のモデルエイリアス（opus, sonnet, haiku, fable）を起動モデルに固定したままにしますか？ [Y/n] ",
        zh: "继续将 glm 模型别名（opus, sonnet, haiku, fable）固定到启动模型吗？ [Y/n] ",
    }
    ALIAS_PIN {
        en: "Pin the glm model aliases (opus, sonnet, haiku, fable) to the launch model? [y/N] ",
        ko: "glm 모델 별칭(opus, sonnet, haiku, fable)을 실행 모델에 고정할까요? [y/N] ",
        ja: "glm のモデルエイリアス（opus, sonnet, haiku, fable）を起動モデルに固定しますか？ [y/N] ",
        zh: "将 glm 模型别名（opus, sonnet, haiku, fable）固定到启动模型吗？ [y/N] ",
    }

    // --- progress lines and questions, src/ui_text.rs, src/progress.rs -----------------------

    // `Msg::UpdatePreview` and `Msg::ApplyUpdate`, src/ui_text.rs:363-366.
    MSG_UPDATE_PREVIEW {
        en: "moai update preview:",
        ko: "moai update 미리보기:",
        ja: "moai update のプレビュー:",
        zh: "moai update 预览：",
    }
    MSG_APPLY_UPDATE {
        en: "Apply this update?",
        ko: "이 업데이트를 적용할까요?",
        ja: "この更新を適用しますか？",
        zh: "应用此更新吗？",
    }
    // The update progress lines, src/ui_text.rs:432-443.
    MSG_UPDATE_CHECKING {
        en: "checking for updates…",
        ko: "확인하는 중…",
        ja: "更新を確認中…",
        zh: "正在检查更新…",
    }
    MSG_UPDATE_PACKAGE {
        en: "checking the staged package",
        ko: "패키지 확인하는 중",
        ja: "ステージしたパッケージを確認中",
        zh: "正在检查暂存的软件包",
    }
    MSG_UPDATE_LAYER {
        en: "planning skills, agents and rules",
        ko: "스킬·에이전트·규칙 계획하는 중",
        ja: "スキル・エージェント・ルールを計画中",
        zh: "正在规划技能、代理和规则",
    }
    MSG_UPDATE_HOOKS {
        en: "planning the project hooks",
        ko: "훅 계획하는 중",
        ja: "プロジェクトのフックを計画中",
        zh: "正在规划项目钩子",
    }
    MSG_UPDATE_GIT_HOOKS {
        en: "planning the git hooks",
        ko: "git 훅 계획하는 중",
        ja: "git フックを計画中",
        zh: "正在规划 git 钩子",
    }
    MSG_UPDATE_TIDY_SCAN {
        en: "scanning the state folder (tidy)",
        ko: "tidy 상태 폴더 훑는 중",
        ja: "状態フォルダーを走査中（tidy）",
        zh: "正在扫描状态文件夹（tidy）",
    }
    // `declined_question_hint`, src/progress.rs:204-215; the two question names the update
    // passes are at src/update.rs:3161 and 3582.
    HINT_DECLINED {
        en: "This command skipped a question ({question}) because this Claude Code session has no terminal to ask in. Run this command yourself at a terminal to answer it.",
        ko: "이 Claude Code 세션에는 물어볼 터미널이 없어서 이 명령이 질문({question})을 건너뛰었어요. 답하려면 터미널에서 이 명령을 직접 실행하세요.",
        ja: "この Claude Code セッションには質問できるターミナルがないため、このコマンドは質問（{question}）をスキップしました。回答するには、ターミナルでこのコマンドを自分で実行してください。",
        zh: "此 Claude Code 会话没有可用于提问的终端，因此本命令跳过了一个问题（{question}）。如需回答，请在终端中自行运行此命令。",
    }
    HINT_MODEL_QUESTIONS {
        en: "the model settings questions",
        ko: "모델 설정 질문",
        ja: "モデル設定の質問",
        zh: "模型设置问题",
    }
    HINT_AGENT_CHOICE {
        en: "the per-file keep-or-replace choice for your agent files",
        ko: "에이전트 파일별로 유지할지 바꿀지 고르기",
        ja: "エージェントファイルごとに残すか置き換えるかの選択",
        zh: "逐个选择保留或替换您的代理文件",
    }

    // --- the flat-agent conflict question, src/agent_install.rs:996-1009 ---------------------

    AGENT_DIFFERS {
        en: "{file}: your file differs from MoAI's",
        ko: "{file}: 내 파일이 MoAI 것과 달라요",
        ja: "{file}: あなたのファイルは MoAI のものと異なります",
        zh: "{file}：您的文件与 MoAI 的版本不同",
    }
    AGENT_OPTIONS {
        en: "  keep mine (k) · use MoAI's (m) · show the difference (d) [k]: ",
        ko: "  내 것 유지(k) · MoAI 것 쓰기(m) · 차이 보기(d) [k]: ",
        ja: "  自分のを残す(k) · MoAI のを使う(m) · 差分を表示(d) [k]: ",
        zh: "  保留我的(k) · 使用 MoAI 的(m) · 查看差异(d) [k]: ",
    }

    // --- fixed state sentences; each `en` is the sentence its producer writes ----------------

    // src/update.rs:2166-2198.
    S_SKILL_COPY_BLOCKED {
        en: "the {host} skill copy is blocked",
        ko: "{host} 스킬 사본이 막혀 있어요",
        ja: "{host} のスキルコピーがブロックされています",
        zh: "{host} 的技能副本受阻",
    }
    S_PACKAGE_HAS_NO {
        en: "the package has no {source}",
        ko: "패키지에 {source} 파일이 없어요",
        ja: "パッケージに {source} がありません",
        zh: "软件包中没有 {source}",
    }
    // `GATE_REASON`, src/update/run_receipt.rs:37.
    S_SKILL_COPY_NOT_APPLIED {
        en: "the skill copy did not apply",
        ko: "스킬 사본이 적용되지 않았어요",
        ja: "スキルのコピーが適用されませんでした",
        zh: "技能副本未应用",
    }
    // The `going_back` warning of a skill host, src/update.rs:1653-1658.
    S_GOING_BACK {
        en: "going back: the installed package version {installed} is newer than this build's {build}; --allow-older plans this older build over it",
        ko: "이전 버전으로 되돌려요: 설치된 패키지 버전({installed})이 이 빌드({build})보다 새것이지만, --allow-older 를 지정해서 이 이전 빌드로 덮어쓰도록 계획해요",
        ja: "ダウングレードします: インストール済みのパッケージのバージョン {installed} はこのビルドの {build} より新しいですが、--allow-older により、この古いビルドで上書きする計画です",
        zh: "版本回退：已安装的软件包版本 {installed} 比当前构建的 {build} 新；按 --allow-older，计划用这个较旧的构建覆盖它",
    }
    // `claude_folders_notice`, src/update.rs:2310-2325.
    S_FOLDERS_WARNING {
        en: "CLAUDE_CONFIG_DIR names {configured}: this update writes skills {skills}, agents {agents}, output style {style} and rules {rules}. Desktop reads {configured} only after a login shell export of CLAUDE_CONFIG_DIR and a Desktop restart, and otherwise reads {default}. To write into {default} instead, run: env -u CLAUDE_CONFIG_DIR moai update",
        ko: "CLAUDE_CONFIG_DIR이 {configured} 폴더를 가리켜요. 이번 update는 스킬 {skills}, 에이전트 {agents}, 출력 스타일 {style}, 규칙 {rules}에 써요. Desktop은 로그인 셸에서 CLAUDE_CONFIG_DIR을 export하고 Desktop을 다시 시작해야 {configured} 폴더를 읽고, 그러지 않으면 {default} 폴더를 읽어요. {default} 폴더에 쓰려면 다음을 실행하세요: env -u CLAUDE_CONFIG_DIR moai update",
        ja: "CLAUDE_CONFIG_DIR は {configured} を指しています。今回の更新は、スキル {skills}、エージェント {agents}、出力スタイル {style}、ルール {rules} に書き込みます。Desktop が {configured} を読むのは、ログインシェルで CLAUDE_CONFIG_DIR を export して Desktop を再起動した後だけで、それ以外は {default} を読みます。代わりに {default} へ書き込むには、次を実行してください: env -u CLAUDE_CONFIG_DIR moai update",
        zh: "CLAUDE_CONFIG_DIR 指向 {configured}：本次更新将写入技能 {skills}、代理 {agents}、输出样式 {style} 和规则 {rules}。只有在登录 shell 中 export CLAUDE_CONFIG_DIR 并重启 Desktop 后，Desktop 才会读取 {configured}，否则读取 {default}。如需改为写入 {default}，请运行：env -u CLAUDE_CONFIG_DIR moai update",
    }
    S_FOLDERS_PLAIN {
        en: "this update writes skills {skills}, agents {agents}, output style {style} and rules {rules}; Desktop reads {default}",
        ko: "이번 update는 스킬 {skills}, 에이전트 {agents}, 출력 스타일 {style}, 규칙 {rules}에 써요. Desktop은 {default} 폴더를 읽어요",
        ja: "今回の更新は、スキル {skills}、エージェント {agents}、出力スタイル {style}、ルール {rules} に書き込みます。Desktop は {default} を読みます",
        zh: "本次更新将写入技能 {skills}、代理 {agents}、输出样式 {style} 和规则 {rules}；Desktop 读取 {default}",
    }
    // `repoint_notice` and `guard_mode_notice`, src/update.rs:2363-2385; the two
    // mode sentences are `pending`, src/card/guard/mode.rs:398-408.
    S_GUARD_RECORD_STALE {
        en: "the guard record names {record} but the profile's integration branch is {branch}: the guard hook is withheld while the record names another branch than the profile. Preview the fix with: moai card guard-repoint",
        ko: "가드 기록의 브랜치({record})가 프로필의 통합 브랜치({branch})와 달라요. 두 브랜치가 다른 동안에는 가드 훅을 넣지 않아요. 수정 미리보기: moai card guard-repoint",
        ja: "guard の記録は {record} を指していますが、プロファイルの統合ブランチは {branch} です。記録がプロファイルと異なるブランチを指している間、guard フックは適用しません。修正のプレビュー: moai card guard-repoint",
        zh: "guard 记录指向 {record}，但配置中的集成分支是 {branch}：在记录指向与配置不同的分支期间，不启用 guard 钩子。预览修复：moai card guard-repoint",
    }
    S_GUARD_MODE_DIFFERS {
        en: "the profile declares guard mode {mode} but the active mode is {active}. Preview the change with: moai card guard-mode",
        ko: "프로필에 선언한 guard 모드({mode})와 지금 적용 중인 모드({active})가 달라요. 변경 미리보기: moai card guard-mode",
        ja: "プロファイルで宣言された guard モードは {mode} ですが、有効なモードは {active} です。変更のプレビュー: moai card guard-mode",
        zh: "配置声明的 guard 模式是 {mode}，但当前生效的模式是 {active}。预览变更：moai card guard-mode",
    }
    S_GUARD_COMMITTERS_DIFFER {
        en: "the profile lists other committers for guard mode allow than the active record. Preview the change with: moai card guard-mode",
        ko: "프로필에 적은 guard allow 모드의 커미터 목록이 적용 중인 기록과 달라요. 변경 미리보기: moai card guard-mode",
        ja: "プロファイルに記載された guard の allow モードのコミッターが、有効な記録と異なります。変更のプレビュー: moai card guard-mode",
        zh: "配置中 guard allow 模式列出的提交者与当前生效的记录不同。预览变更：moai card guard-mode",
    }
    // `notices`, src/home_style.rs:928-969. `{ours}` is the style's name, `STYLE_NAME`.
    S_STYLE_HIDDEN {
        en: "{rel} sets outputStyle \"{value}\": this project uses it, not {ours}; moai does not change project settings",
        ko: "{rel} 파일에 outputStyle \"{value}\" 설정이 있어서 이 프로젝트는 {ours} 대신 그 스타일을 써요. moai는 프로젝트 설정을 바꾸지 않아요",
        ja: "{rel} で outputStyle が \"{value}\" に設定されているため、このプロジェクトでは {ours} ではなくそのスタイルが使われます。moai はプロジェクト設定を変更しません",
        zh: "{rel} 将 outputStyle 设为 \"{value}\"：此项目使用该样式，而不是 {ours}；moai 不会修改项目设置",
    }
    S_STYLE_NOT_WRITTEN {
        en: "{path} was not written: {detail}",
        ko: "{path} 파일은 쓰지 않았어요: {detail}",
        ja: "{path} は書き込みませんでした: {detail}",
        zh: "未写入 {path}：{detail}",
    }
    S_STYLE_OLD_KEPT {
        en: "{path} is not the file MoAI installed (edited or someone else's), so it and `outputStyle` stay as they are; to use {ours}, set \"outputStyle\": \"{ours}\" in settings.json, or move that file away and run moai update again",
        ko: "{path} 파일은 MoAI가 설치한 그대로가 아니라서(수정했거나 다른 사람의 파일) 그 파일과 `outputStyle` 을 그대로 둬요. {ours} 스타일을 쓰려면 settings.json에 \"outputStyle\": \"{ours}\" 설정을 넣거나, 그 파일을 옮긴 뒤 moai update 를 다시 실행하세요",
        ja: "{path} は MoAI がインストールしたファイルではない（編集済みか他の人のもの）ため、このファイルと `outputStyle` はそのままにします。{ours} を使うには、settings.json に \"outputStyle\": \"{ours}\" を設定するか、そのファイルを移動して moai update を再実行してください",
        zh: "{path} 不是 MoAI 安装的文件（已被编辑或属于他人），因此该文件和 `outputStyle` 保持原样；如需使用 {ours}，请在 settings.json 中设置 \"outputStyle\": \"{ours}\"，或移走该文件后再次运行 moai update",
    }
    S_STYLE_CHECK {
        en: "if the style does not show up in Claude Code, `/status` lists a style file it could not load",
        ko: "Claude Code에 스타일이 보이지 않으면 `/status` 에서 불러오지 못한 스타일 파일을 확인할 수 있어요",
        ja: "Claude Code にスタイルが表示されない場合は、`/status` で読み込めなかったスタイルファイルを確認できます",
        zh: "如果 Claude Code 中没有显示该样式，`/status` 会列出未能加载的样式文件",
    }
    // The hook layer's skip reasons, src/update_hooks.rs:139, 164-186.
    S_NO_HOOK_SET {
        en: "no MoAI hook set is installed in this project",
        ko: "이 프로젝트에 MoAI 훅 없음",
        ja: "このプロジェクトに MoAI のフックはインストールされていません",
        zh: "此项目中未安装 MoAI 钩子",
    }
    S_NOT_GIT_TREE {
        en: "not inside a git work tree",
        ko: "git 작업 트리 밖이에요",
        ja: "git の作業ツリー内ではありません",
        zh: "不在 git 工作树中",
    }
    S_HOME_WORK_TREE {
        en: "the work tree is the home directory; hooks are written to a project only",
        ko: "작업 트리가 홈 디렉터리예요. 훅은 프로젝트에만 써요",
        ja: "作業ツリーがホームディレクトリです。フックはプロジェクトにのみ書き込みます",
        zh: "工作树是主目录；钩子只写入项目",
    }
    // The key row reasons, src/update_keys.rs:157-188.
    S_KEY_NONE_USABLE {
        en: "no usable key in the file",
        ko: "파일에 쓸 수 있는 키가 없어요",
        ja: "ファイルに使用できるキーがありません",
        zh: "文件中没有可用的密钥",
    }
    S_KEY_OTHER_IMPORTED {
        en: "another glm file is imported",
        ko: "다른 glm 파일을 가져와요",
        ja: "別の glm ファイルを取り込みます",
        zh: "导入的是另一个 glm 文件",
    }
    S_KEY_VAULT_UNUSABLE {
        en: "the vault's glm entry is unusable; check it with key-status glm --shared",
        ko: "금고의 glm 항목을 쓸 수 없어요. key-status glm --shared 로 확인하세요",
        ja: "保管庫の glm 項目が使用できません。key-status glm --shared で確認してください",
        zh: "密钥库中的 glm 条目无法使用；请用 key-status glm --shared 检查",
    }
    S_KEY_UNKNOWN_PROVIDER {
        en: "unknown provider: only glm is imported",
        ko: "알 수 없는 제공자예요. glm만 가져와요",
        ja: "不明なプロバイダーです。取り込むのは glm だけです",
        zh: "未知的提供方：仅导入 glm",
    }
    // The reasons of a tidy item that was passed over or kept, src/tidy/apply.rs and
    // src/tidy/archive.rs: a fixed code, alone or before the path it speaks of.
    S_TIDY_IN_USE {
        en: "in_use",
        ko: "이전 Go 버전 세션이 실행 중이에요",
        ja: "旧 Go 版のセッションが実行中です",
        zh: "旧 Go 版本的会话正在运行",
    }
    S_TIDY_IN_USE_UNKNOWN {
        en: "in_use_unknown",
        ko: "이전 Go 버전이 실행 중인지 확인할 수 없어요",
        ja: "旧 Go 版が実行中かどうか確認できません",
        zh: "无法确认旧 Go 版本是否正在运行",
    }
    S_TIDY_NO_RECEIPT {
        en: "receipt_not_written",
        ko: "실행 기록을 쓰지 못했어요",
        ja: "実行記録を書き込めませんでした",
        zh: "无法写入执行记录",
    }
    S_TIDY_SECRET_NAME {
        en: "secret_name: {path}",
        ko: "비밀 값이 들어 있을 수 있는 이름이에요: {path}",
        ja: "秘密情報を含む可能性のある名前です: {path}",
        zh: "名称可能包含密钥信息：{path}",
    }
    S_TIDY_LINK {
        en: "link: {path}",
        ko: "링크예요: {path}",
        ja: "リンクです: {path}",
        zh: "是链接：{path}",
    }
    S_TIDY_NOT_A_FOLDER {
        en: "special_file: {path} is not a folder",
        ko: "폴더가 아니에요: {path}",
        ja: "フォルダーではありません: {path}",
        zh: "不是文件夹：{path}",
    }
    S_TIDY_SPECIAL_FILE {
        en: "special_file: {path}",
        ko: "일반 파일이 아니에요: {path}",
        ja: "通常のファイルではありません: {path}",
        zh: "不是普通文件：{path}",
    }
    S_TIDY_OVER_LIMIT {
        en: "over_limit: the walk stopped at {path}",
        ko: "상한을 넘어 {path} 경로에서 확인을 멈췄어요",
        ja: "上限を超えたため {path} で確認を中止しました",
        zh: "超出上限，已在 {path} 处停止检查",
    }
    S_TIDY_UNSAFE_PATH {
        en: "unsafe_path: {path}",
        ko: "안전하지 않은 경로예요: {path}",
        ja: "安全でないパスです: {path}",
        zh: "不安全的路径：{path}",
    }
    S_TIDY_NOT_EMPTY {
        en: "not_empty: {path}",
        ko: "폴더가 비어 있지 않아요: {path}",
        ja: "フォルダーが空ではありません: {path}",
        zh: "文件夹不为空：{path}",
    }
    // The rules and flow file details, src/home_routing/rules.rs:249-265, 646-662, 736-749,
    // 784-792.
    S_RULE_RECORDED {
        en: "the file equals the current text; recorded as MoAI's own",
        ko: "파일 내용이 지금 내용과 같아서 MoAI 파일로 기록해요",
        ja: "ファイルは現在の内容と同じため、MoAI のファイルとして記録します",
        zh: "文件内容与当前文本一致，记录为 MoAI 自己的文件",
    }
    S_RULE_NOT_OURS {
        en: "the file is not the one MoAI last wrote (edited or someone else's); preserve and review",
        ko: "MoAI가 마지막으로 쓴 파일이 아니에요(수정했거나 다른 사람의 파일). 그대로 두니 확인하세요",
        ja: "MoAI が最後に書き込んだファイルではありません（編集済みか他の人のもの）。そのまま残すので確認してください",
        zh: "该文件不是 MoAI 上次写入的版本（已被编辑或属于他人）；保持原样，请检查",
    }
    S_RULE_THROUGH_LINK {
        en: "reached through a link: the file is the one planned for {dir}; no second copy",
        ko: "링크로 읽어요. {dir} 폴더에 계획한 파일과 같아서 사본을 더 두지 않아요",
        ja: "リンク経由で参照します。{dir} 向けに計画したファイルと同じなので、コピーは増やしません",
        zh: "通过链接读取：与为 {dir} 规划的是同一个文件，不再写第二份副本",
    }
    S_RULE_NOT_LINKED {
        en: "moai keeps the one copy in {dir}; it writes none here. {why}; to read it here, link {rules} to {target} or import its files from this folder's CLAUDE.md (moai makes no link and changes nothing here)",
        ko: "moai는 {dir} 폴더에 사본 하나만 두고 여기에는 쓰지 않아요. {why}. 여기서 읽으려면 {rules} 경로를 {target} 폴더에 링크하거나, 이 폴더의 CLAUDE.md에서 그 파일들을 import하세요(moai는 링크를 만들지 않고 여기서 아무것도 바꾸지 않아요)",
        ja: "moai はコピーを {dir} に1つだけ置き、ここには書き込みません。{why}。ここで読み込むには、{rules} を {target} にリンクするか、このフォルダーの CLAUDE.md からそのファイルを import してください（moai はリンクを作らず、ここでは何も変更しません）",
        zh: "moai 只在 {dir} 保留一份副本，不向这里写入。{why}。如需在此读取，请将 {rules} 链接到 {target}，或在此文件夹的 CLAUDE.md 中 import 其中的文件（moai 不创建链接，也不在此做任何更改）",
    }
    // `not_reaching`, src/home_routing/rules.rs:549-577: the `{why}` of S_RULE_NOT_LINKED.
    S_WHY_MISSING {
        en: "{path} does not exist",
        ko: "{path} 경로가 없어요",
        ja: "{path} が存在しません",
        zh: "{path} 不存在",
    }
    S_WHY_UNREADABLE {
        en: "{path} is unreadable",
        ko: "{path} 경로를 읽을 수 없어요",
        ja: "{path} を読み取れません",
        zh: "无法读取 {path}",
    }
    S_WHY_OTHER_LINK {
        en: "{path} is a link to {link}, not to {target}",
        ko: "{path} 경로는 {target} 폴더가 아니라 {link} 경로를 가리키는 링크예요",
        ja: "{path} は {target} ではなく {link} へのリンクです",
        zh: "{path} 是指向 {link} 的链接，而不是指向 {target}",
    }
    S_WHY_NOT_A_LINK {
        en: "{path} is a real folder or file, not a link",
        ko: "{path} 경로는 링크가 아니라 실제 폴더나 파일이에요",
        ja: "{path} はリンクではなく実体のフォルダーまたはファイルです",
        zh: "{path} 是实际的文件夹或文件，而不是链接",
    }
    // `{first}` is the detail the note was appended to.
    S_RULE_LEGACY_APPENDED {
        en: "{first}; an earlier build wrote {path}; it is left in place for you to delete",
        ko: "{first}; 이전 빌드가 {path} 파일을 썼어요. 직접 지울 수 있게 그대로 둬요",
        ja: "{first}; 以前のビルドが {path} を書き込みました。ご自身で削除できるよう、そのまま残します",
        zh: "{first}；旧版本写入了 {path}；保留原处，请自行删除",
    }
    S_RULE_LEGACY {
        en: "an earlier build wrote {path}; it is left in place for you to delete",
        ko: "이전 빌드가 {path} 파일을 썼어요. 직접 지울 수 있게 그대로 둬요",
        ja: "以前のビルドが {path} を書き込みました。ご自身で削除できるよう、そのまま残します",
        zh: "旧版本写入了 {path}；保留原处，请自行删除",
    }
    S_RULE_HELD {
        en: "rules/moai.md is a conflict; {file} waits until that is resolved",
        ko: "rules/moai.md가 충돌이라 {file} 파일은 해결될 때까지 기다려요",
        ja: "rules/moai.md が競合しているため、{file} は解決されるまで保留します",
        zh: "rules/moai.md 存在冲突；{file} 需等冲突解决后再处理",
    }
    // The Go `moai` preview summary, `layer_of`, src/update/go_aside.rs:375-400.
    S_GO_MOVE {
        en: "the first moai on PATH is the Go edition: {path} · {running} · it would be moved to moai.v3-backup-<UTC> in its own folder, never deleted · confirm with: moai update --confirm-go-aside {token}",
        ko: "PATH의 첫 moai는 Go 세대예요: {path} · {running} · 같은 폴더에서 moai.v3-backup-<UTC> 이름으로 옮기고 지우지 않아요 · 확인: moai update --confirm-go-aside {token}",
        ja: "PATH の先頭の moai は Go 版です: {path} · {running} · 同じフォルダー内で moai.v3-backup-<UTC> に移動し、削除はしません · 確認: moai update --confirm-go-aside {token}",
        zh: "PATH 中的第一个 moai 是 Go 版本：{path} · {running} · 将在原文件夹中移动为 moai.v3-backup-<UTC>，不会删除 · 确认方式：moai update --confirm-go-aside {token}",
    }
    S_GO_NOT_WRITABLE {
        en: "the first moai on PATH is the Go edition: {path} · its folder is not writable by you, so it is left as it is; move it yourself: mv -- '{path}' '{path}.v3-backup-<UTC>'",
        ko: "PATH의 첫 moai는 Go 세대예요: {path} · 그 폴더에 쓸 권한이 없어 그대로 둬요. 직접 옮기세요: mv -- '{path}' '{path}.v3-backup-<UTC>'",
        ja: "PATH の先頭の moai は Go 版です: {path} · そのフォルダーへの書き込み権限がないため、そのままにします。ご自身で移動してください: mv -- '{path}' '{path}.v3-backup-<UTC>'",
        zh: "PATH 中的第一个 moai 是 Go 版本：{path} · 您对其所在文件夹没有写入权限，因此保持原样；请自行移动：mv -- '{path}' '{path}.v3-backup-<UTC>'",
    }
    // The `{running}` of S_GO_MOVE, src/update/go_aside.rs:381-389.
    S_RUNNING_UNLISTED {
        en: "the processes that run it could not be listed, so none would be stopped",
        ko: "실행 중인 프로세스를 확인할 수 없어서 아무것도 종료하지 않아요",
        ja: "実行しているプロセスを一覧できないため、どれも停止しません",
        zh: "无法列出正在运行它的进程，因此不会停止任何进程",
    }
    S_RUNNING_NONE {
        en: "no process runs it",
        ko: "실행 중인 프로세스가 없어요",
        ja: "実行しているプロセスはありません",
        zh: "没有进程在运行它",
    }
    S_RUNNING_SOME {
        en: "running: {pids} (each would get SIGTERM, then up to 10 seconds of waiting; never SIGKILL)",
        ko: "실행 중: {pids} (각각 SIGTERM을 보내고 최대 10초 기다려요. SIGKILL은 보내지 않아요)",
        ja: "実行中: {pids}（それぞれに SIGTERM を送り、最大10秒待ちます。SIGKILL は送りません）",
        zh: "运行中：{pids}（向每个进程发送 SIGTERM 后最多等待 10 秒；绝不发送 SIGKILL）",
    }
}

/// The table a text is looked up in.
#[derive(Clone, Copy)]
enum Table {
    State,
    Why,
    Running,
    TidyReason,
}

impl Table {
    fn sentences(self) -> &'static [Sentence] {
        match self {
            Table::State => STATE,
            Table::Why => WHY,
            Table::Running => RUNNING,
            Table::TidyReason => TIDY_REASON,
        }
    }
}

/// A state sentence, with the placeholders whose values are sentences of another table.
struct Sentence {
    phrase: Phrase,
    nested: &'static [(&'static str, Table)],
}

const fn plain(phrase: Phrase) -> Sentence {
    Sentence {
        phrase,
        nested: &[],
    }
}

// @cc:careful: recognition matches the producers' English byte for byte, so a producer that
// changes its sentence has to change the `en` here, or the screen silently shows English.
const STATE: &[Sentence] = &[
    plain(S_SKILL_COPY_BLOCKED),
    plain(S_PACKAGE_HAS_NO),
    plain(S_SKILL_COPY_NOT_APPLIED),
    plain(S_GOING_BACK),
    plain(S_GUARD_RECORD_STALE),
    plain(S_GUARD_MODE_DIFFERS),
    plain(S_GUARD_COMMITTERS_DIFFER),
    plain(S_STYLE_HIDDEN),
    // `{detail}` is a failure reason and stays as written (D-2).
    plain(S_STYLE_NOT_WRITTEN),
    plain(S_STYLE_OLD_KEPT),
    plain(S_STYLE_CHECK),
    plain(S_NO_HOOK_SET),
    plain(S_NOT_GIT_TREE),
    plain(S_HOME_WORK_TREE),
    plain(S_KEY_NONE_USABLE),
    plain(S_KEY_OTHER_IMPORTED),
    plain(S_KEY_VAULT_UNUSABLE),
    plain(S_KEY_UNKNOWN_PROVIDER),
    plain(S_RULE_RECORDED),
    plain(S_RULE_NOT_OURS),
    plain(S_RULE_THROUGH_LINK),
    Sentence {
        phrase: S_RULE_NOT_LINKED,
        nested: &[("why", Table::Why)],
    },
    // Before the plain note: the appended form is the longer reading.
    Sentence {
        phrase: S_RULE_LEGACY_APPENDED,
        nested: &[("first", Table::State)],
    },
    plain(S_RULE_LEGACY),
    plain(S_RULE_HELD),
    Sentence {
        phrase: S_GO_MOVE,
        nested: &[("running", Table::Running)],
    },
    plain(S_GO_NOT_WRITABLE),
];

/// Read only inside S_RULE_NOT_LINKED: on their own they would match failure reasons.
const WHY: &[Sentence] = &[
    plain(S_WHY_MISSING),
    plain(S_WHY_UNREADABLE),
    plain(S_WHY_OTHER_LINK),
    plain(S_WHY_NOT_A_LINK),
];

/// Read only inside S_GO_MOVE.
const RUNNING: &[Sentence] = &[
    plain(S_RUNNING_UNLISTED),
    plain(S_RUNNING_NONE),
    plain(S_RUNNING_SOME),
];

/// Read only by [`tidy_reason`]: the bare codes would also match a failure reason elsewhere.
/// `unreadable: …` and `not_removed: …` are errors and have no entry.
const TIDY_REASON: &[Sentence] = &[
    plain(S_TIDY_IN_USE),
    plain(S_TIDY_IN_USE_UNKNOWN),
    plain(S_TIDY_NO_RECEIPT),
    plain(S_TIDY_SECRET_NAME),
    plain(S_TIDY_LINK),
    // Before the plain form: it is the longer reading.
    plain(S_TIDY_NOT_A_FOLDER),
    plain(S_TIDY_SPECIAL_FILE),
    plain(S_TIDY_OVER_LIMIT),
    plain(S_TIDY_UNSAFE_PATH),
    plain(S_TIDY_NOT_EMPTY),
];

/// Whether the whole of `text` reads as `template`; `found` gets the value of each placeholder.
/// A value is not empty, and a placeholder that comes twice holds the same value both times.
fn captures<'t>(
    template: &'static str,
    text: &'t str,
    found: &mut Vec<(&'static str, &'t str)>,
) -> bool {
    let Some(open) = template.find('{') else {
        return template == text;
    };
    let Some(close) = template[open..].find('}').map(|i| open + i) else {
        return template == text;
    };
    let Some(rest) = text.strip_prefix(&template[..open]) else {
        return false;
    };
    let name = &template[open + 1..close];
    let after = &template[close + 1..];
    let literal = &after[..after.find('{').unwrap_or(after.len())];
    let ends: Vec<usize> = if literal.is_empty() {
        vec![rest.len()]
    } else {
        rest.match_indices(literal).map(|(i, _)| i).collect()
    };
    for end in ends {
        let value = &rest[..end];
        if value.is_empty() || found.iter().any(|(n, v)| *n == name && *v != value) {
            continue;
        }
        found.push((name, value));
        if captures(after, &rest[end..], found) {
            return true;
        }
        found.pop();
    }
    false
}

/// `text` said in `lang` when a sentence of `table` reads it.
fn render(table: Table, text: &str, lang: ScreenLang) -> Option<String> {
    for sentence in table.sentences() {
        let mut found = Vec::new();
        if !captures(sentence.phrase.en, text, &mut found) {
            continue;
        }
        let values: Vec<(&str, String)> = found
            .iter()
            .map(|(name, value)| {
                let inner = sentence
                    .nested
                    .iter()
                    .find(|(n, _)| n == name)
                    .and_then(|(_, nested)| render(*nested, value, lang));
                (*name, inner.unwrap_or_else(|| value.to_string()))
            })
            .collect();
        let values: Vec<(&str, &str)> = values.iter().map(|(n, v)| (*n, v.as_str())).collect();
        return Some(sentence.phrase.fill(lang, &values));
    }
    None
}

/// A skip, held or notice sentence in the screen language. A sentence that is not recognised,
/// and every sentence in English, comes back as it was (REQ-7).
pub fn state_sentence(text: &str, lang: ScreenLang) -> String {
    if lang == ScreenLang::En {
        return text.to_string();
    }
    render(Table::State, text, lang).unwrap_or_else(|| text.to_string())
}

/// The reason of a passed over or kept tidy item in the screen language; one that is not a
/// fixed reason of moai, and every one in English, comes back as it was (REQ-7).
pub fn tidy_reason(text: &str, lang: ScreenLang) -> String {
    if lang == ScreenLang::En {
        return text.to_string();
    }
    render(Table::TidyReason, text, lang).unwrap_or_else(|| text.to_string())
}

/// The `reason` of one entry of the result's `notices`, in the screen language. The
/// `claude_folders` notice is put together again from its `folders` and `warning` fields; the
/// others are read by [`state_sentence`].
pub fn notice_reason(notice: &Value, lang: ScreenLang) -> String {
    let reason = notice["reason"].as_str().unwrap_or("");
    if lang == ScreenLang::En {
        return reason.to_string();
    }
    claude_folders(notice, reason, lang).unwrap_or_else(|| state_sentence(reason, lang))
}

/// `None` for another kind of notice, or one without the fields the sentence is made of.
fn claude_folders(notice: &Value, reason: &str, lang: ScreenLang) -> Option<String> {
    if notice["kind"].as_str() != Some("claude_folders") {
        return None;
    }
    let folders = &notice["folders"];
    let mut values = vec![
        ("skills", folders["skills"].as_str()?),
        ("agents", folders["agents"].as_str()?),
        ("style", folders["style"].as_str()?),
        ("rules", folders["rules"].as_str()?),
        // The rules folder the notice names is the default folder.
        ("default", folders["rules"].as_str()?),
    ];
    if !notice["warning"].as_bool()? {
        return Some(S_FOLDERS_PLAIN.fill(lang, &values));
    }
    // The folder `CLAUDE_CONFIG_DIR` names is in no field: it is read from the sentence.
    let (configured, _) = reason
        .strip_prefix("CLAUDE_CONFIG_DIR names ")?
        .split_once(": this update writes ")?;
    values.push(("configured", configured));
    Some(S_FOLDERS_WARNING.fill(lang, &values))
}
