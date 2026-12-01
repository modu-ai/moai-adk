---
id: SPEC-20261201-statusline-update-mark
title: "상태줄은 프로젝트의 적용 기록이 오래되면 MoAI 버전 뒤에 (🔄 need update!) 를 붙여요"
status: draft
revision: 1
created: 2026-12-01
---

# 상태줄은 프로젝트의 적용 기록이 오래되면 MoAI 버전 뒤에 (🔄 need update!) 를 붙여요

## Intent

상태줄의 `🗿` 항목에는 이미 `🗿 <적용 버전> -> <설치 버전>` 화살표가 있지만, 그 값은 Go 세대 파일(`.moai/config/sections/system.yaml`)에서만 읽어요(`src/statusline/state.rs` 의 `collect_version`). Rust 프로젝트에는 그 파일이 없어서 설치한 빌드만 보이고, 프로젝트에 적용한 파일이 오래돼도 알 수 없어요. 선행 작업(SPEC-20261201-harness-behind-notice)은 생성 manifest 에 적용한 빌드를 기록하고 `moai_cli::agents::project_apply_is_older(state_dir)` 로 뒤처졌는지 알려 줘요. 상태줄이 그 판단을 읽어 사용자가 고른 모양 `🗿 <설치 빌드> (🔄 need update!)` 를 보여 줘요.

## Docs

프로젝트에 적용한 기록이 설치한 moai 보다 오래된 빌드이면 상태줄 둘째 줄의 MoAI 항목이 `🗿 4.2649.70 (🔄 need update!)` 로 보여요. 숫자는 지금 설치한 빌드예요. `/moai update` 로 다시 적용하면 `🗿 4.2649.70` 만 남아요. 폭이 좁으면 표시는 MoAI 버전과 함께 빠지고, `statusline.yaml` 의 `moai_version` 을 끄면 둘 다 안 보여요. 적용한 적이 없는 프로젝트와 Go 세대 프로젝트의 표시는 지금과 같아요.

## Non-goals

- 뒤처졌는지 판단하는 규칙을 새로 만들거나 `src/agents.rs` 를 고치지 않아요.
- Go 세대의 `system.yaml` 화살표를 없애지 않아요.
- 상태줄은 `/moai update` 를 대신 실행하지 않고 아무것도 적용하지 않아요.
- HOME 의 사용자 계층이 뒤처졌는지는 보지 않아요.
- 상태줄의 다른 항목, 줄 순서, 폭 규칙의 단계는 바꾸지 않아요.

## Requirements

- REQ-1: When the status line renders in a project whose generation manifest records a build older than the running build, the MoAI version item shall read the icon `🗿`, the running build and the text `(🔄 need update!)`, one space apart.
- REQ-2 (REQ-1): IF the generation manifest is missing, unreadable, or records a value that is not older than the running build, THEN the status line shall add no update mark.
- REQ-3: While the state folder of the project holds a generation manifest, the status line shall build the MoAI version item without the template version of `system.yaml`.
- REQ-4: While the project holds no generation manifest, the status line shall show the MoAI version item as it does before this change, the template arrow included.
- REQ-5: The status line shall take as that project the nearest folder at or above the working folder that holds `.moai` or `.moai-cli`, searched below HOME and no further than the first folder that holds `.git`.
- REQ-6: The status line shall show and drop the update mark together with the MoAI version item, under the width budget and under the `moai_version` option.
- REQ-7: The status line shall decide the update mark without starting a process, without the network and without writing a file.
- REQ-8: The work of that decision shall take a median of at most 5 milliseconds over 101 calls on a temporary project, measured once before the ready note.

## Acceptance

- AC-1 (REQ-1, REQ-5): 임시 프로젝트의 manifest 가 더 오래된 빌드를 기록하면 둘째 줄에 `🗿 <빌드> (🔄 need update!)` 가 정확히 한 번 있어요. 하위 폴더에서 돌려도, `.moai-cli` 만 있는 프로젝트에서도 같아요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test statusline_flow -E 'test(an_older_apply_record_shows_the_update_mark)'`
- AC-2 (REQ-2, REQ-3, REQ-4, REQ-5): 기록이 지금 빌드이면 옛 `system.yaml` 이 남아 있어도 `🗿 <빌드>` 만 보여요. JSON 이 아닌 manifest, manifest 가 없는 프로젝트, HOME 에만 있는 오래된 manifest, `.git` 위 폴더의 오래된 manifest 에서는 표시가 없고, manifest 가 없고 옛 `system.yaml` 만 있으면 화살표가 지금처럼 나와요. 고치기 전에는 실패해요(첫 경우). · verify: `cargo nextest run --offline --locked --test statusline_flow -E 'test(a_current_or_missing_record_shows_no_mark)'`
- AC-3 (REQ-6): 폭 규칙의 새 케이스예요. 전체 줄이 딱 맞는 `COLUMNS` 에서는 두 버전과 표시가 다 있고, 한 칸 좁으면 Claude Code 버전만 빠지고 표시는 남아요. `🗿` 부터의 줄보다 한 칸 좁으면 `🗿` 와 `🔄` 가 함께 빠지고 카드 흐름만 남아요. 흐름이 없으면 가장 좁은 폭에서도 `🗿 <빌드> (🔄 need update!)` 예요. `moai_version: false` 면 둘 다 없어요. 고치기 전에는 실패해요. · verify: `cargo nextest run --offline --locked --test statusline_flow -E 'test(the_update_mark_drops_with_the_moai_version)'`
- AC-4 (REQ-4, REQ-6): 기존 폭 규칙과 화살표 테스트가 기댓값을 바꾸지 않고 통과해요. · verify: `cargo nextest run --offline --locked --lib -E 'test(the_versions_open_the_flow_line_and_my_card_closes_it) | test(an_older_template_shows_the_update_arrow) | test(every_icon_of_the_table_counts_two_columns)'`
- AC-5 (REQ-7): 표시가 나오는 렌더에서 임시 HOME 과 임시 프로젝트의 파일 목록·내용·수정 시각이 그대로예요. 프로세스와 네트워크는 추가한 코드가 폴더를 올라가며 확인하고 파일을 읽는 것뿐이라는 리뷰로 확인해요. · verify: `cargo nextest run --offline --locked --test statusline_flow -E 'test(an_older_apply_record_shows_the_update_mark)'`
- AC-6 (REQ-8): 프로젝트를 찾고 상태 폴더를 정하고 판단하는 함수를 101번 불러 잰 중앙값이 5 ms 이하이고, 그 값을 ready 노트에 적어요. · verify: `cargo nextest run --offline --locked --lib --run-ignored only -E 'test(the_update_mark_cost_is_measured)' --success-output immediate`

## Scope

- write: `src/statusline/state.rs`
- write: `src/statusline/render.rs`
- write: `src/statusline/width.rs`
- write: `tests/statusline_flow.rs`
- write: `docs/rust-product-path.md`
- write: `.moai/specs/SPEC-20261201-statusline-update-mark/spec.md`
- read-only: `src/agents.rs`
- read-only: `src/state_root.rs`
- forbidden: `src/hook_engine.rs`

## Plan

1. 선행 작업이 랜딩된 통합 tip 에서 시작해요.
2. `tests/statusline_flow.rs` 에 AC-1 ~ AC-3, AC-5 의 테스트를 더해 실패를 확인하고 커밋해요. 기존 `Fixture` 에 manifest 를 쓰는 함수와 `COLUMNS`·stdin 버전을 받는 렌더 함수를 더해요.
3. `Version` 에 뒤처짐 표시 필드를 더하고, `collect_version` 이 프로젝트를 찾아 manifest 가 있으면 `project_apply_is_older(state_root::path(<루트>, ""))` 로 정하게 해요.
4. `flow_forms` 의 MoAI 항목 글에 ` (🔄 need update!)` 를 붙이고, 아이콘 표(`width::ICONS`)에 `🔄` 를 더해요.
5. 시간 측정 테스트(`#[ignore]`)를 더해 값을 적고, 상태줄 문서에 표시를 설명하는 문장을 더해요.

### 폭 규칙 테스트 설계 (AC-3)

임시 HOME 에 장부와 카드 하나를 만들어 둘째 줄에 흐름이 있게 하고, stdin 에 Claude Code 버전 `2.1.330` 을 넣어요. 먼저 `COLUMNS` 없이 렌더해 전체 둘째 줄을 얻고, 그 글에서 앞 항목을 하나씩 뺀 글의 표시 폭(`width::display_width`)으로 경계를 계산해요. 예산은 `COLUMNS - 2`(padding 0)예요.

| 예산 | 둘째 줄 |
| --- | --- |
| 전체 폭 | `🤖 2.1.330 \| 🗿 <빌드> (🔄 need update!) \| <흐름>` |
| 전체 폭 - 1 | `🗿 <빌드> (🔄 need update!) \| <흐름>` |
| 위 줄 폭 - 1 | `<흐름>` (`🗿`, `🔄`, 빌드 번호가 모두 없음) |

각 경계에서 줄 전체를 문자열로 비교해서, 표시만 남거나 버전만 남는 모양이 있으면 실패해요. 흐름이 없는 프로젝트는 `COLUMNS=3` 에서도 `🗿 <빌드> (🔄 need update!)` 한 항목이에요(둘째 줄의 가장 좁은 모양은 빈 줄이 되지 않아요).

## Risks

- 선행 작업의 함수 이름이나 뜻이 랜딩 전에 바뀌면 이 SPEC 도 맞춰 고쳐요.
- 이전 방식 값(패키지 버전)을 기록한 프로젝트에서는 선행 작업의 결정대로 바로 표시가 나와요. `/moai update` 를 하면 사라져요.
- manifest 를 git 이 추적하지 않는 프로젝트의 워크트리에는 manifest 가 없어서 표시가 없어요.
- 번호 없이 같은 주에 만든 개발 빌드끼리는 버전이 같아서 표시가 없어요.
- 렌더마다 폴더 상태를 읽어서 상태줄이 느려질 수 있어요. REQ-8 의 측정으로 확인해요.
- 표시가 붙으면 `🗿` 항목이 길어져, 같은 폭에서 Claude Code 버전과 MoAI 항목이 전보다 일찍 빠져요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 뒤처짐은 `project_apply_is_older(state_root::path(<루트>, ""))` 로만 정해요 | 카드 본문과 리더의 지정. 세션 시작 알림과 상태줄이 같은 판단을 써요 | 호출을 빼면 표시가 사라져요 |
| D-2 | manifest 가 있으면 `system.yaml` 은 읽지 않아요 (대안: 뒤처졌을 때만 표시가 이기고, 아니면 화살표 유지) | 기준 1 은 기록이 지금 빌드면 버전만 보이길 요구해요. Go 에서 옮겨 온 프로젝트에 남은 옛 파일이 화살표를 만들면 안 돼요 | manifest 확인을 빼고 화살표 우선순위를 되돌림 |
| D-3 | manifest 가 없는 프로젝트의 화살표는 그대로예요 (대안: 화살표를 없애기) | 사용자 질문과 카드 본문은 Rust 프로젝트에 표시가 없는 것을 문제로 말하고 화살표 삭제는 말하지 않아요. 기존 테스트와 골든 파일이 그 동작을 고정해요 | 화살표 경로를 지움 |
| D-4 | 표시 글은 언어 설정과 관계없이 `(🔄 need update!)` 이고 색은 버전과 같아요 | 사용자가 고른 모양 | 글을 바꿈 |
| D-5 | 표시만 먼저 빼는 폭 단계는 만들지 않아요 | 기준 2: 표시는 MoAI 버전과 함께 빠져요 | 단계를 하나 더함 |
| D-6 | 판단 시간 상한은 중앙값 5 ms(101회)이고 CI 에서 단언하지 않아요 | 선행 작업의 상한과 같은 값이에요. 상태 폴더를 정하는 시간은 아직 재지 않았어요 | 상한을 바꿈 |

## Result

코드 head `217de22343`(NeXT `4ee2f6782f` 머지 뒤)에서 각 verify 명령을 적힌 그대로 heavy slot 안에서 돌렸어요. 바꾸기 전 실패는 커밋 `efcfa522d7`에서 `tests/statusline_flow.rs` 8개 중 새 테스트 3개였고(모두 기댓값 비교 실패), 그 테스트는 그 뒤로 바꾸지 않았어요.

- AC-1: met — 1 passed. 바꾸기 전에는 표시가 없어 실패했어요.
- AC-2: met — 1 passed. 바꾸기 전에는 첫 경우(현재 빌드 기록 + 옛 `system.yaml`)에서 화살표가 나와 실패했어요.
- AC-3: met — 1 passed. 바꾸기 전에는 전체 줄에 표시가 없어 실패했어요.
- AC-4: met — 3 passed. 기댓값은 바꾸지 않았고, 테스트가 만드는 `Version` 값에 새 필드 `behind: false` 만 더했어요.
- AC-5: met — AC-1 의 테스트가 통과해 렌더 전후 임시 HOME 과 그 안 프로젝트의 파일 목록·내용·수정 시각이 같아요. 추가한 코드를 읽어 확인한 것: 폴더를 올라가며 존재를 확인하고(`exists`, `canonicalize`), 상태 폴더를 정하고(`state_root::path`), manifest 의 `symlink_metadata` 를 본 뒤 `project_apply_is_older` 를 불러요. 프로세스·네트워크·쓰기가 없어요.
- AC-6: met — `update-mark cost: median 320.459µs, max 4.345ms, 101 calls`(debug 빌드, 상한 5 ms). 임시 프로젝트의 두 단계 아래 폴더에서 잰 값이에요.

수리(head `9395f5d9f3`): 랜딩 체크에서 `project_state_paths_are_resolved_per_project` 와 `the_repository_spells_the_earlier_folder_only_where_the_baseline_lists` 가 실패했어요. `applied_state` 가 이전 상태 폴더 상수를 직접 적었기 때문이에요. 지금은 `.moai` 가 없는 폴더에서 `state_root::path` 가 가리키는 폴더가 있는지 봐요. 기준선 목록은 바꾸지 않았어요. 두 테스트 2 passed, `tests/statusline_flow.rs` 8 passed(AC-1, AC-2, AC-3, AC-5), AC-4 3 passed, AC-6 `median 562.75µs, max 1.967583ms, 101 calls`. 이 방식은 프로젝트 아래 폴더에서 `.moai` 가 없는 단계마다 폴더를 한 번 더 분류해요(읽기만). 위의 AC-5 설명은 그대로 맞아요.

## Interview

- Q1: 상태줄에서 뒤처졌을 때의 안내를 어떻게 할까요? → A: 사용자 선택 '새 카드로, (선행 작업) 뒤 (추천)'(카드 본문의 인용에서 선행 작업의 번호만 바꿔 적음, 2026-12-01).
- Q2: 상태줄에서 뒤처졌을 때 어떤 모양으로 보여 줄까요? → A: 사용자가 '🗿 4.2649.69-dev (need update!)' 를 고르고 '(🔄 need update!) 으로 처리' 라고 적었어요(카드 본문의 인용). 레인은 그 선택을 직접 보지 않았어요.
