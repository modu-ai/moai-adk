---
id: SPEC-20261128-instruction-file-languages
title: "Instruction files in ja and zh: the CLAUDE.md managed block, REVIEW.md and the personal file in every supported conversation language, and the first launch in the installed language"
status: draft
revision: 1
created: 2026-11-28
parent: null
---

# 지침 파일을 ja·zh 로도: 관리 구역은 지원하는 모든 대화 언어로

## Intent

`moai agents-apply` 와 `moai update` 가 만드는 `CLAUDE.md` 의 관리 구역(facts block), `REVIEW.md` 의 관리 구역과 제목, 개인 파일 `CLAUDE.local.md` 의 첫 글은 지금 en·ko 두 갈래뿐이에요. 언어 코드를 받는 곳(`src/language.rs` 의 `CODES`)은 en·ko·ja·zh 를 알지만, 지침 파일 쪽은 `src/agents.rs:220` 이 en·ko 밖의 요청 언어를 `invalid agents request` 로 거절하고, 프로파일의 `language.instruction_files` 가 ja·zh 이면 `instruction_language`(`src/agents.rs:351`)가 그 값을 버리고 요청 언어로 돌아가요. 첫 실행 자동 초기화(`src/launcher_init.rs:478`)는 설치된 대화 언어를 읽지 않고 `"en"` 을 고정해요. 그래서 일본어·중국어 사용자는 설치 때 언어를 골라도 지침 파일이 영어로 나와요(설치 흐름 보고서 G12, 사용자 선택: 카드 노트 4681 — ja·zh 관리 구역 글을 더하고, 첫 실행 초기화는 설치된 대화 언어를 쓴다).

카드 제목의 `AGENTS.md`·`REVIEW.md` 대상 가운데 `AGENTS.md` 는 `CLAUDE.md` 로 읽어요(사용자 확정 설계, 카드 노트 5208: 팀 지침 정본은 `CLAUDE.md`, 개인은 `CLAUDE.local.md`). 호스트는 Claude Code 하나만 남아요(Codex 철수, 2026-11-21).

이 SPEC 은 두 가지를 해요. 하나는 지침 파일 글을 한 표(`src/instruction_text.rs`)에 모아 en·ko·ja·zh 를 같은 꼴로 두고, 언어를 더하는 일이 표에 한 줄을 더하는 일이 되게 하는 것이에요. 다른 하나는 그 표를 `agents.rs`·`language.rs`·`versioning.rs` 의 갈래가 쓰게 하고, 요청 검증과 첫 실행 초기화가 같은 언어 목록을 쓰게 하는 것이에요. en·ko 의 출력은 바이트까지 그대로예요.

### What exists (tip `91e33ab108`)

- `src/agents.rs`: `validate`(`:220`)는 `en`·`ko` 만 받아요. `instruction_language`(`:351`)가 프로파일의 `instruction_files`, 다음 `user_chat`, 다음 요청 언어 순으로 고르는데 `en`·`ko` 로 거르는 걸림이 `:357` 에 있어요. 글은 `render_agents`(`:435`)의 `ko` 불리언, `render_review`(`:381`)와 `review_heading`(`:367`)의 `ko`, `render_local`(`:500`)의 `match`, `writing_line`(`:413`)의 `ui == "ko"`, `is_generated_local`(`:527`)의 `["en", "ko"]` 로 갈라져요. 시험(`:2954`)도 `["en", "ko"]` 둘뿐이에요.
- `src/language.rs`: `CODES` 는 en·ko·ja·zh 와 영어·한국어 이름을 가져요. `render_lines`(`:190`)와 `reply_sentence`(`:219`)와 항목 이름(`label_en`·`label_ko`)과 `code_name`(`:142`)은 `ui == "ko"` 아니면 영어예요.
- `src/versioning.rs:820` `render_line` 의 라벨이 `ko` 아니면 영어예요.
- `src/generation.rs:285` 가 en·ko 밖의 요청 언어를 거절하고, `src/project_update.rs:911` 이 `instruction_files` 를 en·ko 로 걸러서 그 밖은 `en` 으로 돌려요.
- `src/launcher_init.rs:475` `agents()` 가 `GenerationRequest.language` 를 `"en"` 으로 고정해요. 설치된 대화 언어는 HOME 상태 폴더에 있고 `language::home_conversation_supported(home)`(`src/language.rs:317`)가 `CODES` 안의 값만 줘요.
- 생성되는 프로젝트 에이전트·스킬 파일의 글(`src/generation.rs` 의 `render_workflow_skill`·`render_claude_role`·`render_project_skill` 등, ko 갈래 포함)은 이 SPEC 밖이에요(Non-goals).

## Interview

- Q1: 관리 구역 글을 어떤 언어까지 더하나요? → A: ja·zh 두 벌을 더하고, 첫 실행 자동 초기화는 설치된 대화 언어를 써요(사용자 선택, 카드 노트 4681, 리더 기록 2026-11-20T23:28:27Z).
- Q2: 정본 파일은요? → A: `CLAUDE.md`(팀)와 `CLAUDE.local.md`(개인). `AGENTS*.md` 를 만들지 않아요(사용자 확정, 노트 5208).

## Non-goals

- 생성되는 프로젝트 에이전트·스킬 파일(`src/generation.rs` 의 워크플로 스킬, 역할, 프로젝트 스킬, 참조 스킬)의 ja·zh 글: 요청 언어가 ja·zh 여도 이 파일들은 영어 갈래로 나가요(지금 en·ko 밖은 모두 영어라서 새 동작이 아니에요). 이 SPEC 은 그 요청을 거절하지 않게만 해요(REQ-8).
- UI 문구(`src/ui_text.rs`), 도움말, 깃허브 이슈 템플릿(`src/github_templates.rs` 의 `FORM_LANGUAGES`).
- 이 저장소 자체의 언어 설정(en)과 이 저장소의 `CLAUDE.md` 관리 구역 글: 바뀌지 않아요(en 출력은 바이트까지 같아요).
- ja·zh 글을 원어민이 읽어 확인하는 일: 하지 않아요(Risks).
- `language` 항목 이름과 코드 목록(`CODES`)을 더하거나 바꾸는 일.

## Requirements

- REQ-1: The agents generator shall accept as request language and as profile instruction language every code of `language::CODES`, and no other · failure: none — a request with another code is refused as before with `invalid agents request; no values were logged`.
- REQ-2: The instruction texts the generator writes (the `CLAUDE.md` managed block; the `REVIEW.md` managed section with its heading; the `CLAUDE.local.md` first-creation text) shall be rendered from one text table that holds an entry for each code of `language::CODES` · failure: none — a code without a table entry is an error of the build, found by a test (REQ-7).
- REQ-3: The language rows of the managed block (the writing-language rows; the reply-language sentence; the versioning row) shall be rendered in the instruction language with the names of the languages and of the language items in that language · failure: none — an unknown code renders in English as before.
- REQ-4: The renderings for `en` and `ko` shall stay byte-identical to the tip's · failure: none — a test pins them.
- REQ-5: When the launcher initializes a project on its first run, it shall render `CLAUDE.md` in the installed conversation language when that is a code of `language::CODES` · failure: none — an absent or unsupported installed language renders in English as before.
- REQ-6: The update step shall read a profile `language.instruction_files` of any code of `language::CODES` as the instruction language of the generation request · failure: none — a missing or unknown value is English as before.
- REQ-7: The text table shall have a test that fails when a code of `language::CODES` has no entry or an entry has an empty text · failure: none — the test is the guard.
- REQ-8: The generation request validation shall accept every code of `language::CODES` · failure: none — a request with another code is refused as before with `invalid generation request; no values were logged`.
- REQ-9: The recognition of a generated personal file shall cover the first-creation text of each language of the table · failure: none — a file the user changed is still not recognized as generated.

## Acceptance

- AC-1 (REQ-1, REQ-8): an agents request and a generation request with `language` `ja` or `zh` are accepted and one with `fr` is refused with the same refusal words as today · verify: `cargo nextest run --locked --offline --test instruction_languages ac1_`
- AC-2 (REQ-2, REQ-3): for each of `en`, `ko`, `ja`, `zh` the managed block, the REVIEW.md section with its heading and the personal file contain the text of that language only (no text of another language) and the writing, reply and versioning rows name languages in that language · verify: `cargo nextest run --locked --offline --test instruction_languages ac2_`
- AC-3 (REQ-4): the `en` and `ko` outputs of the managed block, the REVIEW.md section and heading, the personal file, `render_lines`, `reply_sentence` and `render_line` equal the strings the tip produced (recorded in the test as literals before the change) · verify: `cargo nextest run --locked --offline --test instruction_languages ac3_`
- AC-4 (REQ-5): a first run under a temporary HOME whose state folder records the conversation language `ja` writes a `CLAUDE.md` managed block in Japanese; with `zh` in Chinese; with no record, `fr` or an unreadable file in English · verify: `cargo nextest run --locked --offline --test instruction_languages ac4_`
- AC-5 (REQ-6, REQ-9): a profile with `language.instruction_files: ja` plans a Japanese managed block in `moai update`'s plan and the generated Japanese personal file is recognized as generated, an edited one is not · verify: `cargo nextest run --locked --offline --test instruction_languages ac5_`
- AC-6 (REQ-7): every code of `language::CODES` has a non-empty entry for each text of the table · verify: `cargo nextest run --locked --offline --lib instruction_text::`

## Scope

- write: `.moai/specs/SPEC-20261128-instruction-file-languages/**`, `src/instruction_text.rs` (new), `src/agents.rs`, `src/language.rs`, `src/versioning.rs`, `src/generation.rs` (the language check only), `src/project_update.rs` (the language filter only), `src/launcher_init.rs`, `src/lib.rs` (one module line, through a line lease: shared file), `tests/instruction_languages.rs` (new) and the test files that name the old en/ko-only refusal text if any fails
- read-only: `src/home_root.rs`, `src/state_root.rs`, `src/ui_text.rs`
- forbidden: the real HOME and any real project (tests use temporary HOME and projects only), a change to the `en` or `ko` bytes, `CLAUDE.md` of this repository, a change to `language::CODES`

## Plan

1. RED: the tests of AC-1 to AC-6 first (AC-3 records the tip's `en` and `ko` strings as literals and passes before and after; the others fail before the change).
2. `src/instruction_text.rs`: one struct of the texts and one table of four entries; `en` and `ko` texts move from the branches byte for byte; `ja` and `zh` are new.
3. `agents.rs`, `language.rs`, `versioning.rs` read the table; the two-way branches go away. `generation.rs` and `project_update.rs` take the code list from `language::CODES`.
4. `launcher_init.rs` reads the installed conversation language through `language::home_conversation_supported` and passes it as the request language.
5. `cargo fmt --all`, the check receipt, the READY note.

## Risks

- The ja and zh texts are plain mirrors of the ko sentences and have not been read by a native speaker (not_run). A wrong word is a text fix in the table, never a behaviour defect; the ja and zh strings are listed in the READY note for that reading.
- A project whose profile already says `language.instruction_files: ja` or `zh` (accepted by the language setting but ignored by the renderer today) gets a Japanese or Chinese managed block at its next `moai update`. The update preview shows that managed-section change before anything is written; it is the intended effect of the setting, not a silent rewrite.
- The first launch now reads one HOME file (the installed language). It is read through the bounded reader that never follows a link and gives `None` for a bad file (`src/language.rs` `home_conversation`); any failure falls back to English, so a first launch cannot fail because of it.
- `BLOCK_MAX_LINES` counts lines, not width; ja and zh lines are shorter than the en and ko ones, so the 15-line cap is not at risk.
- The Korean reply sentence particle is fixed to `로` because every Korean language name ends in a vowel (a test pins it); the new Japanese and Chinese sentences take the language name without a particle, so no such rule is needed.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | One text table (`src/instruction_text.rs`) holds every language's texts; a code without an entry fails a test. | The card's aim (a language is a row, not a branch) and the leader's request for a shape where adding a language is easy. | Keep two-way branches and add a third and fourth. |
| D-2 | The generated agent and skill files stay English for ja and zh. | The card names the managed sections and REVIEW.md; those files already fall back to English for any code other than `ko`. | Add ja and zh texts there in a later SPEC. |
| D-3 | `en` and `ko` bytes do not change; the tip's strings are recorded as literals in the test first. | The repository's own `CLAUDE.md` and every existing project use these bytes; a change would show as an update diff for every user. | none |
| D-4 | The first launch uses the installed conversation language when it is a supported code, else English. | User pick, card note 4681. | Always English as today. |
| D-5 | The text table speaks about `CLAUDE.md` and `CLAUDE.local.md` only. | User decision, card note 5208. | none |
| D-6 | The requirement set and the tests live in a new `tests/instruction_languages.rs`; the existing tests keep their asserts except the four that pinned `ja` and `zh` as having no text, which now check that `ja` and `zh` write in their own language without a warning. A code a profile cannot hold (`fr`) is refused when the profile is read, so the warning for "no managed-section text" can no longer be reached. | Smaller review; the en and ko asserts of the old tests already pin the tip's bytes; the four asserts described the behaviour this SPEC changes on purpose. | Restore the warning block of `src/agents.rs` and the four old asserts. |
| D-7 | The warning block of `src/agents.rs` and the behaviour AC-7 and AC-12 of the earlier SPEC `SPEC-20261119-language-three-questions` describe (write in the request language and warn) are removed; that SPEC is revised to revision 2 in the same change. This is the consequence of REQ-1, not a named requirement. | User decision of 2026-11-28 ("remove, and revise the earlier SPEC"), recorded on the card; the user then approved revision 2 of the earlier SPEC as drafted. The removal is one commit, so it can be reverted alone. | Revert that commit and restore the four old asserts. |

## Result

`CLAUDE.md` 관리 구간, `REVIEW.md` 와 그 제목, `CLAUDE.local.md` 첫 글이 이제 `language::CODES` 의 모든 코드(`en`·`ko`·`ja`·`zh`)로 나와요. 글은 `src/instruction_text.rs` 표 한 곳에 있고, `agents`·`language`·`versioning` 은 거기서 읽어요. 첫 실행 초기화는 설치기가 기록한 대화 언어를 써요. 아래 검증은 모두 SPEC 의 verify 명령을 적힌 그대로 head `213f4e1207` 에서 슬롯 안에서 돌린 것이고 종료 코드는 0 이에요.

- AC-1: met — `cargo nextest run --locked --offline --test instruction_languages ac1_` 2 passed(에이전트 요청과 generation 요청이 `ja`·`zh` 를 받고 `fr` 는 같은 거절 문구로 거절).
- AC-2: met — `… --test instruction_languages ac2_` 1 passed(네 언어 각각 CLAUDE.md·REVIEW.md·CLAUDE.local.md 가 자기 언어 제목만 담고 다른 언어 제목은 없음, 작성·버전 줄이 그 언어).
- AC-3: met — `… --test instruction_languages ac3_` 1 passed(`en`·`ko` 세 파일이 tip 의 바이트와 같음; 리터럴은 변경 전 tip 에서 읽어 RED 커밋 `b7634ddc57` 에 고정, 변경 전후 모두 통과).
- AC-4: met — `… --test instruction_languages ac4_` 1 passed(HOME 에 `ja`·`zh`·`ko` 가 기록되면 그 언어, `fr`·기록 없음은 영어; 임시 HOME 과 stub `claude`). 읽을 수 없는 파일(기준 글의 마지막 경우)은 이 시험이 돌리지 않았어요(not_run): 그 경우는 `language::home_conversation` 이 `None` 을 주는 기존 읽기 코드가 맡고, 이 변경은 `None` 을 영어로 읽어요.
- AC-5: met — `… --test instruction_languages ac5_` 1 passed(`project-update-plan` 의 generation 요청 언어가 네 코드 모두 프로필의 `instruction_files`, 생성된 개인 파일은 생성물로 인식되고 한 줄 더한 것은 아님).
- AC-6: met — `cargo nextest run --locked --offline --lib instruction_text::` 4 passed(모든 코드에 비지 않은 항목, 표 순서가 CODES, en·ko 이름과 항목 이름이 `CODES`·`ITEMS` 와 같음).
- 지운 것: 도달할 수 없게 된 "no managed-section text" 경고 블록(D-7). 옛 테스트 넷이 새 동작으로 바뀌었고 `language_setting`·`language_three_questions`·`instruction_languages` 29개가 통과했어요(head `7b199b3cf3`).
- not_run: ja·zh 글을 원어민이 읽는 일(Risks 첫 줄). 글 전부는 READY 노트에 적었어요.
