---
id: SPEC-20261130-board-open-lines
title: "출력 스타일의 진행 보드는 남은 일만 보여 줘요"
status: approved
revision: 1
created: 2026-11-30
parent: SPEC-20261124-card-flow-icons
approval:
  by: user
  at: 2026-11-30
  basis: "레저 노트 11784(리더 기록: 사용자가 리더 세션의 질문 도구에서 head 975cf7c8f3 와 digest sha256:1adb0ec5…2c10 을 적은 질문에 '승인 (추천)'을 골랐어요)을 근거로 이 레인이 옮겨 적었어요. 이 레인은 그 선택을 직접 보지 않았고, 사용자는 이 SPEC 의 글을 직접 보지 않았어요. 질문에 적힌 것은 끝난 일에 보드 줄이 없고 글에서 한 번 말하며 막대에는 세는 것, 대기 중인 일이 셋을 넘으면 한 줄로 묶는 것, 상태줄과 아이콘은 그대로인 것, 설치본이 직전 배포본과 같으면 갱신하고 직접 고친 파일은 충돌로 남기는 것이에요. 보드 줄의 순서(REQ-1), AC 의 명령, Decisions 의 대안은 질문에 따로 적히지 않았고, 승인한 digest 에 들어 있어요"
  digest: "sha256:1adb0ec5680ebeb401551a46a8fe145340d11a65fa6a392bbe7cc3b8b9fe2c10"
---

# 출력 스타일의 진행 보드는 남은 일만 보여 줘요

## Intent

출력 스타일의 진행 보드가 끝난 일의 줄까지 보여 줘서, 일이 많은 프로젝트에서는 보드가 길어지고 토큰을 써요. 사용자는 2026-11-30 에 "남은 작업 리스트 중에 완료된 것들이 이렇게 길게 나오지 않도록 하자. 너무 길고 불필요한 토큰 소모가 많다. 꼭 필요한 만큼 보여주자"라고 요청했어요. 2026-11-25 의 같은 요청은 한 프로젝트의 메모에만 남아 다른 프로젝트에는 닿지 않았어요. 그래서 배포하는 출력 스타일(`skills/moai/references/home/output-style.md`)을 고쳐요.

## Docs

`moai update` 를 한 뒤의 세션에서 진행 보드는 남은 일만 보여 줘요. 끝난 일은 보드 줄 없이 그 턴의 글에 한 번 적고, 대기 중인 일이 셋을 넘으면 `[📋] <개수> to do · <다음 일>` 한 줄로 묶어요. 막대는 계속 "끝난 수/전체 수"를 보여 줘요. 예: 10개 가운데 6개가 끝나고 1개를 하는 중이고 3개가 대기면 막대는 6/10, 줄은 진행 중 하나와 대기 셋이에요. 직접 고친 출력 스타일 파일은 덮어쓰지 않아요.

## Non-goals

- 상태줄, 흐름 문장, 아이콘 묶음은 바꾸지 않아요.
- 예전 템플릿(`templates/`)의 진행 보드 설명은 바꾸지 않아요.
- 설치기의 소유 판정 규칙은 바꾸지 않아요. 지금까지 배포한 글의 목록에 직전 글 하나만 더해요.

## Requirements

- REQ-1: The progress board section of the shipped output style shall hold sample lines for open work only, in the order `🙋 🔴 🚀 👀 🔨 ⛔ ⏸ 📋 ❌`.
- REQ-2: The progress board section of the shipped output style shall say that a finished step gets no line.
- REQ-3: The progress board section of the shipped output style shall say that what finished in a turn is named once in the text around the board.
- REQ-4: The progress board section of the shipped output style shall say that more than three waiting steps are shown as one line that gives their number.
- REQ-5: The progress board section of the shipped output style shall say that the bar counts done over total from real counts, the steps without a line included.
- REQ-6: The earlier renders list shall hold the render that this change replaces, so that a HOME style file equal to it is planned as an update.
- REQ-7: The style plan shall report a HOME style file that equals no shipped render and no recorded text as a conflict.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5): 보드 절에 끝난 일의 표본 줄이 없고, 열린 아이콘 아홉 개가 순서대로 있고, 네 문장이 있어요. 고치기 전 글에서는 이 테스트가 실패해요. · verify: `cargo nextest run --offline --locked --test style_banner_scan -E 'test(the_progress_board_lists_open_work_only)'`
- AC-2 (REQ-1): 아이콘 표의 보드 순서가 열린 아이콘 아홉 개이고 끝난 일의 아이콘은 없어요. · verify: `cargo nextest run --offline --locked --lib -E 'test(the_board_order_names_every_open_icon_once)'`
- AC-3 (REQ-6): 직전 글을 포함해 이전에 배포한 글과 같은 HOME 스타일 파일은 새 글로 갱신돼요(임시 HOME). · verify: `cargo nextest run --offline --locked --test home_style_ownership_cli -E 'test(a_style_file_equal_to_an_earlier_shipped_text_is_updated)'`
- AC-4 (REQ-7): 사용자가 고친 파일은 충돌로 남고 바이트가 그대로예요(임시 HOME). · verify: `cargo nextest run --offline --locked --test home_style_ownership_cli -E 'test(a_real_user_edit_stays_a_conflict_on_every_known_text)'`
- AC-5 (REQ-6): 이전 렌더 목록이 픽스처 아홉 개와 같고 지금 렌더는 목록에 없어요. · verify: `cargo nextest run --offline --locked --test home_style_ownership_cli -E 'test(the_earlier_renders_are_pinned_and_never_hold_the_current_one)'`

## Scope

- write: `skills/moai/references/home` (its `output-style.md`)
- write: `src/statusline/icons.rs`
- write: `src/home_style.rs`
- write: `tests/style_banner_scan.rs`
- write: `tests/home_style_ownership_cli.rs`
- write: `tests/fixtures/home-style/render-9.md`
- write: `.moai/specs/SPEC-20261130-board-open-lines/spec.md`
- write: `.moai/specs/SPEC-20261124-card-flow-icons/spec.md` 의 Result 한 줄
- write: `skills/moai/references/source-manifest.json` 의 해시 한 줄(공유 파일이라 `card line-lease` 로 써요)
- write: `docs/later.md` 의 한 줄(범위 경로 오탐 기록)
- forbidden: `templates/`

## Plan

1. 실패하는 테스트를 먼저 커밋해요.
2. 보드 글, 아이콘 표의 보드 순서, 이전 렌더 목록과 픽스처, 두 테스트를 고쳐요.
3. 랜딩 뒤 `moai update` 로 설치하고 원본과 설치본이 같은지 `diff` 로 확인해요.

1과 2는 이 SPEC 을 쓰기 전에 브랜치에 커밋됐어요. 이 변경이 tier 2(`src/home_style.rs`)인 것을 구현 뒤에 `moai bundle check` 로 알았어요. 승인받지 못하면 되돌려요.

## Risks

- 이전 렌더 목록에 값을 더하면 그 글과 같은 HOME 파일을 MoAI 의 것으로 보고 덮어써요. AC-3 과 AC-4 가 임시 HOME 에서 두 쪽을 확인해요.
- 보드 규칙은 글이라서 세션이 따르는지는 테스트가 못 봐요. 테스트는 배포하는 글만 확인해요.
- 대기 줄을 묶으면 두 번째 이후의 대기 일 이름이 보드에 보이지 않아요.

## Supersedes

| 이전 SPEC | 대상 | 새 내용 |
| --- | --- | --- |
| `SPEC-20261124-card-flow-icons` | REQ-9, D-3, AC-3 의 보드 순서 `🙋 🔴 ✅ 🚀 👀 🔨 ⛔ ⏸ 📋 ❌` | `✅` 줄이 빠진 `🙋 🔴 🚀 👀 🔨 ⛔ ⏸ 📋 ❌` (REQ-1) |

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 대기 줄은 셋을 넘으면 개수와 다음 일을 적은 한 줄로 묶어요 (대안: 하나를 넘으면 묶기, 다섯을 넘으면 묶기) | 초안 기본값, 사용자 승인 때 확인 | 글의 숫자를 바꿈 |
| D-2 | 끝난 일은 보드 줄 없이 글에 한 번 적고 막대의 끝난 수에는 계속 들어가요 (대안: 끝난 일 개수를 보드 한 줄로 보이기) | 사용자 요청, 사용자 승인 때 확인 | 보드 줄을 더함 |
| D-3 | 아이콘 묶음과 흐름 문장의 `✅` 는 그대로예요. 상태줄과 레인 보고가 같이 써요 | 초안 기본값, 사용자 승인 때 확인 | 해당 없음 |
| D-4 | 직전 렌더를 이전 렌더 목록과 픽스처에 더해 설치된 파일이 충돌 없이 갱신돼요 | 설치기의 소유 판정 규칙 | 목록에서 뺌 |

## Interview

- Q1: 진행 보드에 무엇을 원하나요? → A: "남은 작업 리스트 중에 완료된 것들이 이렇게 길게 나오지 않도록 하자. 너무 길고 불필요한 토큰 소모가 많다. 꼭 필요한 만큼 보여주자" (2026-11-30 사용자 요청)
- Q2: D-1~D-4 의 기본값으로 이 SPEC 을 승인하나요? → A: "승인 (추천)" (2026-11-30, 레저 노트 11784)

## Result

2026-11-30, head `5129f39e6a` 에서 각 AC 의 verify 명령을 적힌 그대로 슬롯 안에서 돌렸어요. 코드와 배포하는 글은 `8742458901` 이후 바뀌지 않았어요.

- AC-1: met — `the_progress_board_lists_open_work_only` 1 passed. 고치기 전 글(`bfb7d7e8b3`)에서는 같은 테스트가 exit 100 으로 실패했어요.
- AC-2: met — `the_board_order_names_every_open_icon_once` 1 passed.
- AC-3: met — `a_style_file_equal_to_an_earlier_shipped_text_is_updated` 1 passed(임시 HOME).
- AC-4: met — `a_real_user_edit_stays_a_conflict_on_every_known_text` 1 passed(임시 HOME).
- AC-5: met — `the_earlier_renders_are_pinned_and_never_hold_the_current_one` 1 passed.

아직 확인하지 않은 것: 랜딩 뒤 `moai update` 로 설치한 `~/.claude/output-styles/MoAI-Style.md` 와 원본의 `diff`. 세션이 새 보드 규칙을 따르는지는 테스트로 보지 않아요.
