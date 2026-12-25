---
id: SPEC-20261225-update-screen-language
title: "moai update 화면을 사용자 언어(ko·en·ja·zh)로 보여 줘요"
status: approved
revision: 1
created: 2026-12-25
approval: {by: user, at: 2026-12-25, basis: "사용자 승인 2026-12-25: 개정 1 그대로, 리더 채팅 AskUserQuestion 승인 (Recommended), 다음 패치에 포함", digest: "sha256:5170eccea94afb39a468507aed9709546c2bf21a98a050d565bb0ae9d178d9b0"}
---

# moai update 화면을 사용자 언어(ko·en·ja·zh)로 보여 줘요

## Intent

`moai update` 화면에 영어와 사용자 언어가 섞여 나와요. 질문과 목록은 항상 영어이고 마지막 안내만 사용자 언어예요. 화면 전체를 ko·en·ja·zh 중 하나로 통일하고, 그 밖의 언어는 영어로 보여 줘요.

원인은 코드로 확인했어요(`61aa3f60fa`). `src/ui.rs:405` `ui_lang`이 항상 영어를 돌려줘요. 화면 언어 타입 `ui_text::Lang`에는 En과 Ko만 있고, 화면 문구는 대부분 `lang == Lang::Ko` 두 갈래라 한국어 문구도 실행에서는 쓰이지 않아요. 4개 언어는 마지막 안내(`src/update_tux.rs` `notice_language`)와 참여 질문에만 있어요.

언어를 정하는 순서는 마지막 안내와 같아요: `MOAI_LANG`(값이 있으면 여기서 끝나고, 지원하지 않는 값은 영어) → 프로젝트 `language.user_chat` → HOME의 대화 언어 → 비어 있지 않은 첫 `LC_ALL`·`LC_MESSAGES`·`LANG` → 영어. 실행이 시작할 때 한 번만 정해 화면 전체가 같은 값을 써요.

## Docs

ko·ja·zh를 쓰는 사람은 `moai update`의 진행 줄, 목록, 질문, 저장 확인, 결과, 안내를 자기 언어로 봐요. 예: `MOAI_LANG=ja moai update`. 오류 메시지, `--help`, 파이프 출력, `--json`은 지금처럼 영어예요. `moai config models --ask`도 같은 질문을 쓰므로 같은 언어로 물어요.

## Non-goals

- 오류 메시지와 `--help`는 영어 그대로예요.
- `ui_lang`, JSON의 키와 값, 종료 코드, 질문 순서, 기본값, 저장되는 값은 바꾸지 않아요.
- `[y/N]`, `y`/`yes`, 번호 입력 방식, 명령·경로·모델 이름·설정 키는 원문 그대로예요.
- `moai update`와 `moai config models --ask` 밖의 화면은 다루지 않아요. `--ask` 없는 `moai config models` 출력은 그대로예요.
- 오류 보고 경로의 `participation::this_language`는 그대로예요.
- 새 크레이트를 더하거나 내려받지 않아요.

## Requirements

- REQ-1: When `moai update` draws screens on a terminal, the run shall resolve one screen language in the closing notice's order and use it for every screen of that run. · failure: none — no usable value gives English.
- REQ-2: Where the resolved language tag is none of ko, ja and zh, the run shall write every screen sentence in English.
- REQ-3: While a stream is not a terminal, or `--json` or `MOAI_OUTPUT=quiet` is in effect, the run shall write to that stream the bytes it wrote before this change.
- REQ-4: While a setting names a language other than English, the program shall keep error messages and `--help` output in English.
- REQ-5: When the permission mode question is drawn, it shall offer the same two choices, risks, default and saved values in all four languages, with the Claude Code warning verbatim and its meaning beside it. · failure: none — a wrong answer is handled as before.
- REQ-6: When a screen row carries a fixed state sentence that moai wrote for a notice, skip or held state, the screen shall show it in the screen language while the JSON keeps the English sentence.
- REQ-7 (REQ-6): IF the screen does not recognize a state sentence, THEN the screen shall show it verbatim.
- REQ-8: When `moai config models --ask` asks its questions, the command shall use the same language order for those questions and keep its stdout JSON unchanged. · failure: none — no usable value gives English.
- REQ-9: Where the screen language is ja or zh, the screen shall wrap and align text by display cells while keeping each command and path whole.
- REQ-10: Every screen phrase of the update and model question screens shall be declared with all four languages in one entry, so that a missing language fails the build.
- REQ-11: The documentation site's update page shall describe the screen language the same way in ko, en, ja and zh.

## Acceptance

AC-1~AC-8은 카드 기준 1~8과 순서대로 대응해요.

- AC-1 (REQ-1): 가상 터미널에서 ko·ja·zh마다 진행 줄, 목록, 질문, 저장 확인, 결과, 안내가 그 언어로 나오고, 번역되지 않은 영어 문장이 남지 않으며, 명령·경로·모델 이름은 원문 그대로예요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(every_screen_is_written_in_the_resolved_language)'`
- AC-2 (REQ-2): `MOAI_LANG=fr`과 `LC_ALL=fr_FR.UTF-8`에서 처음부터 끝까지 영어이고, 프로젝트가 ko여도 `MOAI_LANG=fr`이면 영어예요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(an_unsupported_language_is_english_from_start_to_end)'`
- AC-3 (REQ-3): 파이프 stdout·stderr, `--json`(터미널 포함), stdout만 파이프인 실행, `MOAI_OUTPUT=quiet`, 파이프 `moai config models`의 출력이 바꾸기 전 코드에서 기록한 바이트와 같고, `MOAI_LANG=en·ko·ja·zh·fr`에서 모두 같아요. · verify: `cargo nextest run --offline --locked --test update_piped_bytes_cli -E 'test(piped_and_json_output_is_the_recorded_bytes)'`
- AC-4 (REQ-4): `MOAI_LANG=ko`에서 update의 거절 오류와 `moai update --help`가 영어예요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(errors_and_help_stay_english_under_moai_lang_ko)'`
- AC-5 (REQ-5): 네 언어에서 선택지 값은 `auto`·`full`, 기본은 `auto`예요. 자동 모드 선택지는 `curl|bash`·프로덕션 배포·강제 푸시·비밀 값 쓰기 차단을, 우회 선택지는 아무것도 막지 않는다는 점과 경고 원문과 그 뜻을 담아요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(the_permission_question_says_the_same_risk_in_four_languages)'`
- AC-6 (REQ-10): 모든 화면 문구에 네 언어가 있고 비어 있지 않으며 `{name}` 자리 표시자가 영어와 같아요. ja·zh는 허용 목록(명령·제품 이름) 밖에서 영어와 달라요. 화면 파일에는 `Lang::Ko` 비교, `ko`·`korean` 분기, 화면 언어 match의 `_` 팔이 없어요. 문구 항목은 네 필드를 모두 요구하는 타입이라 하나를 빼면 컴파일이 실패해요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(every_screen_phrase_has_four_languages_and_no_two_way_branch)'`
- AC-7 (REQ-9): ko·ja·zh 골든 화면의 모든 줄이 폭 80·40 안에 있고(통째로 두는 명령 줄 제외) 라벨 열이 맞아요. en 골든 파일은 바뀌지 않아요. · verify: `cargo nextest run --offline --locked --test update_tux_golden -E 'test(the_screens_of_four_languages_match_their_goldens_within_width)'`
- AC-8 (REQ-11): 네 언어의 `setup/update.md`가 언어 순서, 영어 폴백, 영어로 남는 것(오류·`--help`·파이프·`--json`)을 같은 구성으로 설명해요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(the_update_page_names_the_screen_language_in_four_locales)'`
- AC-9 (REQ-8): 가상 터미널의 `moai config models --ask`가 질문, 키 입력 안내, 저장 확인을 해석한 언어로 보여 주고 stdout JSON은 영어예요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(config_models_ask_speaks_the_resolved_language)'`
- AC-10 (REQ-6, REQ-7): 생산 코드가 만든 notice·skip·held 문장은 ko·ja·zh 화면에서 번역되고, 모르는 문장과 실패 문장은 원문 그대로이며, 결과 JSON은 바뀌지 않아요. · verify: `cargo nextest run --offline --locked --test update_screen_language -E 'test(state_sentences_are_translated_and_failures_stay_verbatim)'`

## Scope

- write: `src/screen_text.rs` (새 파일: 화면 언어 타입, 실행에 한 번 정하는 값, 네 언어 문구 표)
- write: `src/lib.rs` (공유 파일, `pub mod screen_text;` 한 줄만 `card line-lease`로)
- write: `src/update.rs`
- write: `src/update_tux.rs`
- write: `src/update_tux/tidy.rs`
- write: `src/update_models.rs`
- write: `src/model_effort_questions.rs`
- write: `src/agent_install.rs` (평면 에이전트 충돌 질문)
- write: `src/progress.rs` (진행 줄, `[y/N]` 질문, 힌트 문장)
- write: `src/key_prompt.rs` (숨김 키 입력 안내)
- write: `tests/update_piped_bytes_cli.rs` (새 파일)
- write: `tests/fixtures/update_piped/**` (새 파일, 기준 커밋에서만)
- write: `tests/update_screen_language.rs` (새 파일)
- write: `tests/update_tux_golden.rs`
- write: `tests/fixtures/ui/ja/**`, `tests/fixtures/ui/zh/**`, `tests/fixtures/ui/ko/**`
- write: `tests/agents_flat_ownership.rs` (함수 인자 타입 변경)
- write: `docs-site/src/content/docs/setup/update.md`
- write: `docs-site/src/content/docs/ko/setup/update.md`
- write: `docs-site/src/content/docs/ja/setup/update.md`
- write: `docs-site/src/content/docs/zh/setup/update.md`
- write: `.moai/specs/SPEC-20261225-update-screen-language/**`
- write: `tools/repo_scans.json` (공유 파일, 새 읽기 검사 항목만 `card line-lease`로)
- write: `tests/repo_scans_table.rs` (`update_piped_bytes_cli`의 읽기 면제 행 하나만)
- read-only: `tests/fixtures/ui/en/**`
- read-only: `src/ui.rs`, `src/ui_text.rs`, `src/home_style.rs`, `src/participation.rs`
- write: `tests/update_command_cli.rs` (`a_korean_setting_keeps_the_english_screens` 하나만. #2825 R1의 영어 고정을 update 화면에서 REQ-1이 대신해요)
- read-only: `tests/update_screen_words_cli.rs` (고치지 않고 통과해야 해요)
- write: `tests/update_tux_tidy.rs` (한국어 tidy 행에서 영어 동작·상태 낱말을 고정한 8개 테스트와 그 도우미만. REQ-1)
- write: `tests/update_conflict_baseline_cli.rs` (`ac5_a_linked_routing_file_reads_linked_and_the_flow_detail_is_shown` 하나만. REQ-6)
- forbidden: `src/main.rs`
- forbidden: `src/session.rs`, `src/model_effort_settings.rs`
- forbidden: `tests/model_effort_questions.rs`, `tests/update_model_pick.rs`, `tests/role_models_config.rs`
- forbidden: `docs-site/src/content/docs/**/setup/sessions.md`, `docs-site/src/content/docs/**/start/quickstart.md`, `docs-site/src/content/docs/**/workflow/team.md`
- forbidden: `CLAUDE.md`
- forbidden: `.moai/project.yaml`

## Plan

0. 착수할 때의 `NeXT` 팁에서 시작해요.
1. **기준 기록(별도 커밋, `src/` 변경 없음).** `update_piped_bytes_cli`와 픽스처를 쓰고 `MOAI_PIPED_BASELINE_WRITE=1`로 기록해요.
   - 합성 패키지를 임시 HOME에 설치하고 cwd는 그 안이며, 참여 질문은 꺼 두고, 모델 선택을 저장해 둬요(제품 기본값이 바이트에 섞이지 않게).
   - 케이스: 미설치 미리 보기, `--confirm` 적용, 재실행(최신), 충돌 파일, `config models`, 터미널 없는 `config models --ask`, `CLAUDECODE=1` 힌트.
   - 정규화는 다음 값만 바꿔요: 임시 루트(원본·canonical) `<ROOT>`, 64자리 16진수 `<H1>`·`<H2>`(처음 나온 순서), 빌드 버전 `<VERSION>`, UTC 스탬프 `<STAMP>`, `<unix_ms>-<pid>` 영수증 접미사 `<ID>`. 서로 다른 임시 HOME 두 번의 결과가 같은지 테스트 안에서 확인해요.
   - 이후 커밋에서 `git diff <기준 커밋>..HEAD -- tests/fixtures/update_piped`는 비어 있어야 해요.
2. **RED.** AC-1·2·4~10 테스트를 먼저 쓰고 실패를 기록해 커밋해요.
3. **언어 결정.** `screen_text`를 만들고 `update_command_full`·`update_command_go_aside`(`--revert-switch` 이른 반환보다 앞)와 `config_models --ask`에서 한 번 정해요. 마지막 안내와 참여 질문도 같은 값을 써요. `--ask`는 끝나면 값을 지워요. 값이 없을 때 화면은 지금처럼 `painter.lang`을 따라서 기존 `View` 테스트는 그대로예요.
4. **update 화면.** `w()`, `lang == Lang::Ko` 분기, `tidy.rs` 분기를 문구 표로 옮기고, ja·zh에만 CJK 줄바꿈을 더해요(en·ko 출력은 바뀌지 않게).
5. **질문과 진행 줄.** 질문 함수의 공개 서명은 유지해요. 진행 줄 sink는 언어를 정하기 전에 설치되고(`src/main.rs:1950`) 질문은 진행 모듈의 painter를 화면에 덮어써요(`src/main.rs:2665`). 그래서 `progress.rs`가 호출 시점에 화면 언어를 읽어 update용 `Msg`(`Update*`, `UpdatePreview`, `ApplyUpdate`)를 문구 표로 바꿔요. `main.rs`는 고치지 않아요.
6. **상태 문장.** 화면 쪽에서 알려진 문장 틀을 알아보고 옮겨요. `claude_folders` notice는 JSON의 `folders`·`warning` 필드로 다시 조립해요.
7. **문서.** 네 언어 update 페이지를 함께 고쳐요.
8. **READY.** `cargo fmt --all`, clippy, `moai check affected --card`를 돌리고 새 가드 테스트의 뮤턴트를 기록해요. `src/update.rs`는 허브라 넓은 테스트 묶음이 될 수 있어요.

## Risks

- 기준 기록 뒤 다른 작업(Claude 5.6 모델 기본값 등)이 파이프 출력을 바꾸면 AC-3이 랜딩 조인에서 깨질 수 있어요. 그때는 늦게 랜딩하는 쪽이 기록을 다시 받아요.
- 저장소 안을 cwd로 가상 터미널에서 도는 테스트는 프로젝트의 `user_chat: ko`를 읽어요. 새 테스트는 임시 폴더를 cwd로 써요.
- 일본어·중국어는 공백이 없어 지금 `wrap()`으로는 줄이 안 나뉘어요.
- 문장 틀 인식은 생산 문장이 바뀌면 조용히 영어로 돌아가요. AC-10이 실제 생산 문장으로 고정해요.
- ja·zh 번역은 원어민 검수가 없어요. 리뷰에서 권한 모드 질문을 먼저 봐요.
- 지금까지 화면에 나온 적 없는 ko 문구가 처음 보여서 표현을 다시 다듬어야 해요.
- 가상 터미널 테스트는 Unix 전용이라 Windows 화면은 `not_run`이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 화면 언어는 새 타입(`screen_text`의 4개 값)으로 두고 `ui_text::Lang`(En·Ko)은 늘리지 않아요. 다른 안: `Lang`을 4개로 확장. | 확장하면 `help.rs`(공유 파일)·`home_write.rs`·모든 `Msg`에 팔이 늘어요. 추천안. | 개정 |
| D-2 | moai가 쓴 고정 상태 문장(notice·skip·held)은 화면에서 번역하고 JSON은 영어로 둬요. 실패 사유, `error`, `message`, 거절 사유, `Err` 문자열은 원문 그대로 두고 앞의 라벨만 번역해요. 다른 안: (b) 상태 문장도 모두 영어, (c) 실패 문장까지 번역. | 화면 전체 통일과 "오류 메시지는 영어" 결정의 경계예요. 추천안. 승인 때 사용자가 확정해요. | 개정 |
| D-3 | `moai config models --ask`도 같은 언어로 물어요. `--ask` 없는 출력은 그대로예요. 다른 안: `config models`는 영어 유지. | 같은 질문 함수를 쓰고 터미널에서 사람이 답해요. 추천안. 승인 때 사용자가 확정해요. | 개정 |
| D-4 | 랜딩 전인 다른 작업(Claude 5.6 모델 기본값 등)을 기다리지 않고, 승인되면 그때의 팁에서 시작해요. 다른 안: 그 랜딩 뒤 시작. | write 파일이 겹치지 않아요(`src/lib.rs` 한 줄은 line-lease). 모델 기본값 작업의 랜딩 조건은 npm stable의 Claude Code 2.1.354 이상이라 시점을 알 수 없어요(장부 결정 노트, 12-23). 다음 패치에 넣으라는 결정에 맞춰요. 추천안. | 개정 |

## Interview

- Q1: `moai update` 화면에서 무엇을 번역할까요? → A: 화면 전체를 ko·en·ja·zh로, 그 밖의 언어는 영어로. 사용자 선택, 2026-12-25 14:20 KST 리더 채팅.
- Q2: 오류 메시지와 `--help`도 번역할까요? → A: 영어 그대로. 같은 선택.
- Q3: 언제 배포할까요? → A: 4.2652.1 바로 다음 패치에. 같은 선택.

## Result

`ab12b30bce` 내용에서 대상 테스트 `update_screen_language`, `update_tux_golden`, `update_piped_bytes_cli`, `update_command_cli`, `update_screen_words_cli`, `agents_flat_ownership`, `model_effort_questions`, `ui_korean_terminal_cli`, `cli_usage_terminal`, `cli_success_terminal`, `help_english_terminal_cli`, `install_inspect_terminal_cli`를 돌려 168/168 통과했어요. `cargo fmt --check`와 `cargo clippy --all-targets -D warnings`도 깨끗해요.

`bd2cc82c9f`에서 돌린 `moai check affected --card`는 FAIL이었어요(macOS). fmt·clippy·windows_clippy·site는 0이고, fast 11394개 중 11385개 통과, 9개 실패, slow는 not_run이에요. 실패한 9개는 한국어 화면에서 영어 낱말을 찾던 테스트였고 `780d62d76e`에서 고쳤어요.

`780d62d76e`에서 `update_tux_tidy`, `update_conflict_baseline_cli`, `update_hooks_cli`, `update_keys_cli`, `update_model_step_reachable_tty`, `update_user_layer_cli`, `update_cleanup_cli`, `home_write_cli`, `help_english_terminal_cli`, `update_screen_language`, `update_screen_words_cli`, `update_tux_golden`을 돌렸어요(macOS). 첫 실행은 세션 재시작으로 끊겨 199개 중 175개 통과, 5개 중단(SIGTERM), 19개 미실행이었어요. 같은 head에서 다시 돌려 199/199 통과했어요. 이 head에서 `cargo fmt --all --check`도 깨끗해요.

`96312ea4d4`의 GitHub 카드 검사(Linux)는 PASS였어요. test·clippy·fmt·site는 0이고 Windows clippy는 not_run이에요. 그 뒤 리뷰 전 지적(건너뜀·알림 라벨, tidy 사유, 한국어 문구)을 반영하고 `update_screen_language`, `update_tux_golden`, `update_tux_tidy`, `update_screen_words_cli`, `update_tux_git_hooks`, `update_piped_bytes_cli`, `update_command_cli`, `ui_korean_terminal_cli`, `update_conflict_baseline_cli`, `update_cli`를 돌려 160/160 통과했어요(macOS).

- AC-1: met — `update_screen_language`의 `every_screen_is_written_in_the_resolved_language` 통과
- AC-2: met — `update_screen_language`의 `an_unsupported_language_is_english_from_start_to_end` 통과
- AC-3: met — `update_piped_bytes_cli`의 `piped_and_json_output_is_the_recorded_bytes` 통과(macOS)
- AC-4: met — `update_screen_language`의 `errors_and_help_stay_english_under_moai_lang_ko` 통과
- AC-5: met — `update_screen_language`의 `the_permission_question_says_the_same_risk_in_four_languages` 통과
- AC-6: met — `update_screen_language`의 `every_screen_phrase_has_four_languages_and_no_two_way_branch` 통과
- AC-7: met — `update_tux_golden`의 `the_screens_of_four_languages_match_their_goldens_within_width` 통과
- AC-8: met — `update_screen_language`의 `the_update_page_names_the_screen_language_in_four_locales` 통과
- AC-9: met — `update_screen_language`의 `config_models_ask_speaks_the_resolved_language` 통과
- AC-10: met — `update_screen_language`의 `state_sentences_are_translated_and_failures_stay_verbatim` 통과

### 커밋

- `b3bae3c1f9`: 기준 바이트 테스트와 픽스처. 픽스처는 바꾸지 않은 소스에서 기록했어요.
- `6f292c8a28`: 화면 문구 표와 실패하는 테스트. 이때 8개는 동작 때문에 실패했고 33개는 통과했어요.
- `5c639d1a3a`: 문서.
- `ab12b30bce`: 구현.
- `bd2cc82c9f`: 새 테스트가 읽는 레포 파일 등록.
- `780d62d76e`: 남은 tidy 상태 낱말 번역, 한국어 낱말 3개 수정, 고정 테스트 9개 갱신.

### 계획과 달라진 점

- `tests/update_command_cli.rs`의 `a_korean_setting_keeps_the_english_screens`는 설정과 상관없이 영어로 보여 준다는 #2825 R1을 고정하던 테스트예요. update 화면에서만 REQ-1이 이 규칙을 대신해요. 그래서 이름을 `a_korean_setting_gives_korean_screens`로 바꾸고, 같은 항목을 확인하면서 HOME이 바뀌지 않는지도 확인해요. Scope의 해당 줄을 옮겼고 `approval_digest`는 그대로예요.
- 검토 중에 파이프 stderr에 나가는 '건너뛴 질문' 힌트가 번역되는 것을 발견했어요(REQ-3). `src/progress.rs`에서 고치고 `a_piped_stderr_stays_english_beside_a_korean_screen` 테스트를 더했어요. 이 테스트는 고치기 전에 실패했어요.
- `tests/update_tux_tidy.rs`의 8개 테스트와 `tests/update_conflict_baseline_cli.rs`의 `ac5_a_linked_routing_file_reads_linked_and_the_flow_detail_is_shown`은 한국어 화면에서 영어 낱말을 찾고 있었어요. REQ-1·REQ-6에 맞춰 한국어 기대값을 한국어 낱말로 바꾸고 영어 낱말이 남지 않는지도 확인해요. 영어 기대값은 그대로예요.
- tidy의 `partly_removed` 상태에 번역이 없어 한국어 화면에 영어로 나오던 것을 더했어요. 보관·삭제·바쁨을 뜻하는 한국어 낱말 3개도 다듬었어요.
- 건너뜀·알림 행의 라벨이 ko·ja·zh 화면에서도 영어 part id였어요(`style claude`). 화면 언어의 낱말로 바꾸고 영어 화면은 그대로 둬요. AC-1 테스트가 이 라벨을 잡도록 고쳤고, 고치기 전 코드에서 실패하는 것을 확인했어요.
- 건너뛰거나 남겨 둔 tidy 항목의 고정 사유(`in_use`, `secret_name: …` 등)도 화면 언어로 보여요(REQ-6). 실패 사유와 모르는 값은 원문이고 JSON은 그대로예요.
- 한국어의 `hooks`·`hook` 표기를 "훅"으로 통일하고 어색한 낱말 2개를 고쳤어요.

### 알려진 한계

- 폭 40에서는 일본어 화면이 단어 중간에서 줄이 나뉠 수 있어요(`パッ/ケージ`). 줄은 폭 안에 있어요.

### not_run

- 마지막 head의 GitHub 카드 검사(Linux). `96312ea4d4`의 결과는 위에 있고, 마지막 head의 결과는 카드 READY 노트에 적어요.
- Windows의 테스트 실행과 clippy. 기준 픽스처는 macOS에서 기록했어요.
- ja·zh 원어민 검수
- docs-site 링크 확인

가드 뮤턴트 12개는 모두 exit 100(테스트 실패)이었어요.
