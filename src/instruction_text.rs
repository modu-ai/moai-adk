//! The texts of the instruction files the generator writes, one entry per language code of
//! [`crate::language::CODES`] (SPEC-20261128-instruction-file-languages D-1): the `CLAUDE.md`
//! managed block, the `REVIEW.md` section and heading, the first text of `CLAUDE.local.md`, and
//! the language rows (writing languages, reply sentence, versioning label) the block carries.
//! A language is one entry of [`LANGS`], not a branch in the renderers; a code without an entry
//! is refused by a test, and a code the renderers do not know reads as English.
//!
//! The `en` and `ko` entries are the strings the renderers held before the table existed, byte
//! for byte (`tests/instruction_languages.rs` pins them). Placeholders are `{name}` words filled
//! by [`fill`] in one pass, so a value that itself contains a placeholder is never filled twice.

/// All texts of one language. Templates hold `{name}` placeholders; the rest is plain text.
pub struct Lang {
    pub code: &'static str,
    /// The managed block's heading line and the blank line after it.
    pub block_heading: &'static str,
    /// `{id}`, `{tools}`.
    pub project: &'static str,
    pub checks: &'static str,
    /// `{specs}`.
    pub specs_cards: &'static str,
    /// `{scripts}`.
    pub scripts: &'static str,
    /// `{flow}`, `{branch}`.
    pub flow_branch: &'static str,
    /// `{flow}`.
    pub flow_plain: &'static str,
    /// The heading line of a `REVIEW.md` this tool creates, with the blank line after it.
    pub review_heading: &'static str,
    /// The managed section's heading, its sentence and the blank line after them.
    pub review_head: &'static str,
    pub review_blocks: &'static str,
    pub review_protected: &'static str,
    /// The whole first-creation text of `CLAUDE.local.md`.
    pub local_text: &'static str,
    /// The writing-language line of the block: `{rows}`.
    pub writing: &'static str,
    /// What joins the rows inside [`Lang::writing`].
    pub row_join: &'static str,
    /// One row of the language list: `{label}`, `{name}`, `{code}`. Starts with `- `.
    pub row: &'static str,
    /// The versioning line: `{scheme}`.
    pub versioning: &'static str,
    /// `{profile_rel}`.
    pub lines_head: &'static str,
    pub lines_tail: &'static str,
    /// `{name}`: the language's name in this language.
    pub reply: &'static str,
    /// The name of each code of `CLAUDE.md`'s language list, in the order of
    /// [`crate::language::CODES`].
    pub names: [&'static str; 4],
    /// The label of each language item, in the order of [`crate::language::ITEMS`].
    pub item_labels: [&'static str; 9],
}

/// One entry per code of [`crate::language::CODES`], in that order.
pub const LANGS: [Lang; 4] = [
    Lang {
        code: "en",
        block_heading: "## MoAI project facts (managed block)\n\n",
        project: "Project `{id}` · tools: {tools}.\n",
        checks: "Checks: `moai check affected`.\n",
        specs_cards: "SPECs: `{specs}` · cards: `moai card list`.\n",
        scripts: "New project scripts go in `{scripts}` (create it when it is missing).\n",
        flow_branch: "Work flow: {flow} (integration branch `{branch}`).\n",
        flow_plain: "Work flow: {flow}.\n",
        review_heading: "# Review instructions\n\n",
        review_head: "## Project review rules (managed section)\n\nFrom the `/moai project` interview. Rules written outside this section are never touched by MoAI.\n\n",
        review_blocks: "- Always stop in review: ",
        review_protected: "- Never change without asking first: ",
        local_text: "# Personal supplement\n\nResponse language: English\n\n<!-- Personal file Claude Code loads next to CLAUDE.md. Keep secrets out; never share it in the repo. -->\n",
        writing: "Writing language: {rows}; everything else English.\n",
        row_join: "; ",
        row: "- {label}: {name} (`{code}`)\n",
        versioning: "Versioning: {scheme}.\n",
        lines_head: "Writing language by item (`language` in `{profile_rel}`):\n",
        lines_tail: "All other writing (instruction files, skills and rules, messages between agents, code comments, issue and PR records) is in English unless a line above says otherwise.\n",
        reply: "Reply to the user and ask questions in {name}.",
        names: ["English", "Korean", "Japanese", "Chinese"],
        item_labels: [
            "Conversation with the user",
            "Reports to the user",
            "Issue and PR records",
            "Commit messages",
            "Messages between agents",
            "Instruction files (CLAUDE.md, CLAUDE.local.md, rules)",
            "Skill instructions",
            "Code comments",
            "Documents (reports and SPEC documents)",
        ],
    },
    Lang {
        code: "ko",
        block_heading: "## MoAI 프로젝트 사실 (관리 구간)\n\n",
        project: "프로젝트 `{id}` · 도구: {tools}.\n",
        checks: "검사: `moai check affected`.\n",
        specs_cards: "SPEC: `{specs}` · 카드: `moai card list`.\n",
        scripts: "새 프로젝트 스크립트는 `{scripts}`에 두세요(없으면 그때 만드세요).\n",
        flow_branch: "작업 흐름: {flow} (통합 브랜치 `{branch}`).\n",
        flow_plain: "작업 흐름: {flow}.\n",
        review_heading: "# 검토 지침\n\n",
        review_head: "## 프로젝트 리뷰 규칙 (관리 구간)\n\n`/moai project` 인터뷰 답이다. 이 구간 밖에 적은 규칙은 MoAI가 건드리지 않는다.\n\n",
        review_blocks: "- 리뷰에서 항상 막는다: ",
        review_protected: "- 먼저 묻지 않고 바꾸지 않는다: ",
        local_text: "# 개인 작업 보충\n\n응답 언어: 한국어\n\n<!-- Claude Code가 CLAUDE.md 옆에서 함께 읽는 개인 파일. 비밀값을 넣지 않으며 repo에 공유하지 않는다. -->\n",
        writing: "작성 언어: {rows}; 그 밖은 영어.\n",
        row_join: "; ",
        row: "- {label}: {name} (`{code}`)\n",
        versioning: "버전 규칙: {scheme}.\n",
        lines_head: "항목별 작성 언어(`{profile_rel}`의 `language`):\n",
        lines_tail: "그 밖의 글(지침 파일, 스킬·규칙, 에이전트 간 메시지, 코드 주석, Issue·PR 기록)은 위에 따로 적지 않으면 영어로 써요.\n",
        reply: "사용자에게는 {name}로 답하고 질문하세요.",
        names: ["영어", "한국어", "일본어", "중국어"],
        item_labels: [
            "사용자 대화",
            "사용자 보고",
            "Issue·PR 기록",
            "커밋 메시지",
            "에이전트 간 메시지",
            "지침 파일(CLAUDE.md, CLAUDE.local.md, 규칙)",
            "skill 지침",
            "코드 주석",
            "문서(보고서·SPEC)",
        ],
    },
    Lang {
        code: "ja",
        block_heading: "## MoAI プロジェクト情報(管理ブロック)\n\n",
        project: "プロジェクト `{id}` · ツール: {tools}。\n",
        checks: "チェック: `moai check affected`。\n",
        specs_cards: "SPEC: `{specs}` · カード: `moai card list`。\n",
        scripts: "新しいプロジェクトスクリプトは `{scripts}` に置いてください(なければそのとき作成してください)。\n",
        flow_branch: "作業フロー: {flow}(統合ブランチ `{branch}`)。\n",
        flow_plain: "作業フロー: {flow}。\n",
        review_heading: "# レビュー方針\n\n",
        review_head: "## プロジェクトのレビュールール(管理セクション)\n\n`/moai project` のインタビュー回答です。このセクションの外に書いたルールは MoAI が変更しません。\n\n",
        review_blocks: "- レビューで必ず止める: ",
        review_protected: "- 確認なしに変更しない: ",
        local_text: "# 個人用の補足\n\n応答言語: 日本語\n\n<!-- Claude Code が CLAUDE.md と並べて読む個人用ファイル。秘密情報を入れず、リポジトリで共有しない。 -->\n",
        writing: "作成言語: {rows}; それ以外は英語。\n",
        row_join: "; ",
        row: "- {label}: {name} (`{code}`)\n",
        versioning: "バージョン規則: {scheme}。\n",
        lines_head: "項目ごとの作成言語(`{profile_rel}` の `language`):\n",
        lines_tail: "それ以外の文書(指示ファイル、スキルとルール、エージェント間メッセージ、コードコメント、Issue と PR の記録)は、上に書かれていなければ英語で書きます。\n",
        reply: "ユーザーへの返答と質問は{name}で行ってください。",
        names: ["英語", "韓国語", "日本語", "中国語"],
        item_labels: [
            "ユーザーとの会話",
            "ユーザーへの報告",
            "Issue と PR の記録",
            "コミットメッセージ",
            "エージェント間メッセージ",
            "指示ファイル(CLAUDE.md, CLAUDE.local.md, ルール)",
            "スキルの指示",
            "コードコメント",
            "ドキュメント(報告書と SPEC)",
        ],
    },
    Lang {
        code: "zh",
        block_heading: "## MoAI 项目信息（受管区块）\n\n",
        project: "项目 `{id}` · 工具：{tools}。\n",
        checks: "检查：`moai check affected`。\n",
        specs_cards: "SPEC：`{specs}` · 卡片：`moai card list`。\n",
        scripts: "新的项目脚本放在 `{scripts}`（不存在时再创建）。\n",
        flow_branch: "工作流程：{flow}（集成分支 `{branch}`）。\n",
        flow_plain: "工作流程：{flow}。\n",
        review_heading: "# 评审说明\n\n",
        review_head: "## 项目评审规则（受管区块）\n\n来自 `/moai project` 访谈。此区块之外编写的规则 MoAI 不会改动。\n\n",
        review_blocks: "- 评审中一律拦截：",
        review_protected: "- 未经询问不得修改：",
        local_text: "# 个人补充\n\n回复语言：中文\n\n<!-- Claude Code 与 CLAUDE.md 一起读取的个人文件。不要放入机密信息，也不要在仓库中共享。 -->\n",
        writing: "写作语言：{rows}；其余为英文。\n",
        row_join: "；",
        row: "- {label}：{name}（`{code}`）\n",
        versioning: "版本规则：{scheme}。\n",
        lines_head: "按项目划分的写作语言（`{profile_rel}` 中的 `language`）：\n",
        lines_tail: "其他文字（指令文件、技能与规则、智能体之间的消息、代码注释、Issue 与 PR 记录）除上文另有说明外一律使用英文。\n",
        reply: "请用{name}回复用户并提问。",
        names: ["英语", "韩语", "日语", "中文"],
        item_labels: [
            "与用户的对话",
            "向用户的报告",
            "Issue 与 PR 记录",
            "提交信息",
            "智能体之间的消息",
            "指令文件（CLAUDE.md, CLAUDE.local.md, 规则）",
            "技能说明",
            "代码注释",
            "文档（报告与 SPEC）",
        ],
    },
];

/// The entry for `code`; an unknown code reads as English, as the renderers did before.
pub fn for_code(code: &str) -> &'static Lang {
    LANGS
        .iter()
        .find(|lang| lang.code == code)
        .unwrap_or(&LANGS[0])
}

/// `template` with every `{key}` of `values` replaced, in one pass: text a value carries is never
/// searched for a placeholder, and a `{word}` that is no key stays as it is.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let key = &after[..close];
                match values.iter().find(|(k, _)| *k == key) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(&rest[open..open + close + 2]),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{CODES, ITEMS};

    fn texts(lang: &Lang) -> Vec<(&'static str, &'static str)> {
        vec![
            ("block_heading", lang.block_heading),
            ("project", lang.project),
            ("checks", lang.checks),
            ("specs_cards", lang.specs_cards),
            ("scripts", lang.scripts),
            ("flow_branch", lang.flow_branch),
            ("flow_plain", lang.flow_plain),
            ("review_heading", lang.review_heading),
            ("review_head", lang.review_head),
            ("review_blocks", lang.review_blocks),
            ("review_protected", lang.review_protected),
            ("local_text", lang.local_text),
            ("writing", lang.writing),
            ("row_join", lang.row_join),
            ("row", lang.row),
            ("versioning", lang.versioning),
            ("lines_head", lang.lines_head),
            ("lines_tail", lang.lines_tail),
            ("reply", lang.reply),
        ]
    }

    /// REQ-7: every code of `CODES` has an entry, in the order of `CODES`, and no text is empty.
    #[test]
    fn every_code_has_a_complete_entry() {
        assert_eq!(LANGS.len(), CODES.len());
        for (lang, (code, en, ko)) in LANGS.iter().zip(CODES) {
            assert_eq!(lang.code, *code);
            for (name, text) in texts(lang) {
                assert!(!text.trim().is_empty(), "{code}: {name} is empty");
            }
            assert_eq!(lang.names.len(), CODES.len(), "{code}");
            assert_eq!(lang.item_labels.len(), ITEMS.len(), "{code}");
            for name in lang.names {
                assert!(!name.is_empty(), "{code}");
            }
            for label in lang.item_labels {
                assert!(!label.is_empty(), "{code}");
            }
            // The entry names its own language as the table's `CODES` row does.
            let own = CODES.iter().position(|(c, _, _)| c == code).unwrap();
            if *code == "en" {
                assert_eq!(lang.names[own], *en);
            }
            if *code == "ko" {
                assert_eq!(lang.names[own], *ko);
            }
        }
    }

    /// The `en` and `ko` names and item labels are the ones `CODES` and `ITEMS` hold, so the two
    /// sources cannot drift apart.
    #[test]
    fn en_and_ko_agree_with_the_language_tables() {
        for (index, (_, en, ko)) in CODES.iter().enumerate() {
            assert_eq!(for_code("en").names[index], *en);
            assert_eq!(for_code("ko").names[index], *ko);
        }
        for (index, item) in ITEMS.iter().enumerate() {
            assert_eq!(for_code("en").item_labels[index], item.label_en);
            assert_eq!(for_code("ko").item_labels[index], item.label_ko);
        }
    }

    #[test]
    fn an_unknown_code_reads_as_english() {
        assert_eq!(for_code("fr").code, "en");
        assert_eq!(for_code("").code, "en");
    }

    #[test]
    fn fill_replaces_once_and_keeps_unknown_words() {
        assert_eq!(
            fill("a {x} b {y} c {z}", &[("x", "1"), ("y", "{x}")]),
            "a 1 b {x} c {z}"
        );
        assert_eq!(fill("open { only", &[("x", "1")]), "open { only");
    }
}
