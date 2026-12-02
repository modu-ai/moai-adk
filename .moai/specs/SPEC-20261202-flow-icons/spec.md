---
id: SPEC-20261202-flow-icons
title: "흐름 아이콘을 사용자가 고른 것으로 바꿔요: 작업 🚀, 랜딩 대기 ⏳, 일부 완료 ☑️"
status: approved
revision: 1
created: 2026-12-02
parent: SPEC-20261124-card-flow-icons
approval:
  by: user
  at: 2026-12-02
  basis: "원장 노트 12262(리더 기록): 사용자가 리더 세션의 질문 도구에서 답했어요. 부분 완료 표기 질문(질문 1)에 '☑️ 36(64)'(기본안), 승인 질문(질문 2)에 '승인 (추천)'. 묶는 값은 개정 1, head 9deb651bb7d80ad2c094ced8a460a93889d76fb2, 아래 digest예요. 레인은 그 선택을 직접 보지 않고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:5212d59fce9fe2c21dce2cbfe494ee8f3688d296d95d564a6c9136c175200f92"
---

# 흐름 아이콘을 사용자가 고른 것으로 바꿔요: 작업 🚀, 랜딩 대기 ⏳, 일부 완료 ☑️

## Intent

사용자가 카드 흐름 아이콘에서 🔨이 직관적이지 않다고 했고, 상태 줄의 `✅ ~36(64)` 표기가 무슨 뜻인지 알 수 없다고 했어요. 리더 세션의 질문에 사용자가 직접 골랐어요(카드 결정 노트, 2026-12-02): 작업 중 🚀, 감사 통과·랜딩 대기 ⏳, 랜딩됐지만 기준이 남은 카드 ☑️. 뒤이어 사용자는 상태 줄의 자기 카드 칸(`🎯 C-<n> 🚀` 모양)을 "제거하자 사용하지 않는다"고 지시했어요(카드 결정 노트, 2026-12-02) — 앞선 답의 "카드(미션/goal) 🎯"은 그 칸을 가리켰고, 이제 그 칸은 쓰지 않아요. 또 업데이트 표시를 `🗿 4.2649.72-dev (🙏 update)` 모양으로 바꾸라고 지시했어요(카드 결정 노트, 2026-12-02) — 지금의 `🔄 need update!`를 없애요.

아이콘 집합은 `src/statusline/icons.rs`에 한 번 적혀요(SPEC-20261124-card-flow-icons REQ-1). 상태 줄, 출력 스타일의 진행 보드, 레인 보고가 같은 표를 읽어요. 이 SPEC은 그 표의 두 아이콘을 바꾸고, 부분 완료 조각에 ☑️를 더하며, 집합을 떠나는 🔨을 은퇴 목록에 더하고, 상태 줄의 자기 카드 칸과 그것만 먹이는 코드를 없애요.

재 본 것(2026-12-02, 이 워크트리, 코드와 텍스트 읽기): 🔨은 `src/statusline/` 3개 파일, 출력 스타일 템플릿 3개, 스킬 홈 참조, 상태 줄 테스트 3개, 골든 5개, home-style 골든 2개에 있어요. ⏳는 제품 코드에서 세션 시간 세그먼트(`src/statusline/segments.rs`)가 쓰지만 그 세그먼트는 렌더에서 늘 감춰져요(#2756, `the_session_time_is_never_shown` 테스트가 고정) — 상태 줄에서 ⏳는 이 변경 뒤 랜딩 대기 하나뿐이에요. ☑️와 ⏳는 은퇴 목록과 겹치지 않아요.

## Docs

카드 흐름이 바뀌어요: 📋 해야 할 일 → 🚀 작업 중 → 👀 감사 중 → ⏳ 감사 통과, 랜딩 대기 → ✅ 완료. 옆에 ⛔ ⏸️ 🙋이 서고(보드에는 🔴 ❌도), 랜딩됐는데 기준이 남은 카드는 `☑️ <카드 수>(<열린 기준 수>)`로 상태 줄에 나타나요 — 예: `☑️ 36(64)`. 상태 줄의 자기 카드 칸(`🎯 C-<n> <단계>`)은 사라져요; 진행 보드의 제목 줄(`🎯 <제목>`)은 출력 스타일의 것이라 그대로예요. 버전 칸은 프로젝트 적용 기록이 빌드보다 낡으면 `🗿 <버전> (🙏 update)`로, 낡지 않으면 `🗿 <버전>`으로 읽혀요.

출력 스타일 안내 문장도 같은 순서를 말해요. 스타일 본문에서 ⏳는 랜딩 대기 하나만을 뜻해요 — 지금 스타일 템플릿 앞머리의 `⏳ Action in progress` 행은 작업 중 아이콘으로 바뀌어요. 레인 보고와 진행 보드가 같은 표를 읽으므로 함께 바뀌어요.

속하는 개념: 카드 흐름 아이콘 집합(SPEC-20261124-card-flow-icons), 상태 줄, 출력 스타일.

## Non-goals

- 호스트 채팅(리더 창의 대기 줄 등)에서 쓰는 ⏳는 이 저장소의 글이 아니라서 바꾸지 않아요.
- 옆 아이콘(⛔ ⏸️ 🙋)과 보드 전용(🔴 ❌), 보드의 줄 순서와 형태는 그대로예요.
- `src/statusline/segments.rs`의 세션 시간 코드(렌더에서 늘 감춰진 날짜 없는 코드)는 만지지 않아요. 감춰짐은 #2756 사용자 지시로 이미 고정돼 있어요.
- 아이콘의 key 이름(`work`, `ready`)은 그대로예요. 표의 아이콘 값만 바뀌어요.
- 상태 줄 폭 계산 방식과 여백 규칙은 그대로예요(새 아이콘을 폭 목록에 더하는 것만 해요).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: The card-flow table of `src/statusline/icons.rs` shall give the working stage 🚀 and the waiting-to-land stage ⏳.
- REQ-2: The status line shall render a landed card that keeps open criteria as `☑️ <cards>(<open criteria>)` with no earlier `~`, beside the road as before.
- REQ-3 (REQ-2): IF the piece has no landed card that keeps criteria open, THEN the status line shall print nothing for it, as it does today. · failure: none — the piece is skipped, no empty item
- REQ-4: The retired icon lists of `src/statusline/icons.rs` shall hold 🔨.
- REQ-5: The width icon list of `src/statusline/width.rs` shall hold ⏳, ☑️ and 🙏 in place of 🔨, 🎯 and 🔄.
- REQ-6: The three output style templates of `templates/claude/output-styles/` and the home output-style reference of `skills/moai/references/home` (its `output-style.md`) shall carry the flow in the order 📋 🚀 👀 ⏳ ✅ with ☑️ for a landed card that keeps open criteria, and hold 🔨 nowhere.
- REQ-7 (REQ-6): IF a shipped style text names ⏳ in any other role, THEN that text shall rename the other role so ⏳ names only the waiting-to-land stage.
- REQ-8: The recorded statusline goldens and the home-style render fixtures shall equal the render and the applied text this head produces.
- REQ-9: The status line shall draw no own-card piece (`🎯 C-<n> <stage>`).
- REQ-10 (REQ-9): IF code existed only to feed the own-card piece, THEN the change shall remove that code with the piece, its tests and its golden rows included.
- REQ-11: When the project's apply record is older than the build, the version item of the status line shall read `🗿 <version> (🙏 update)`.
- REQ-12 (REQ-11): IF the apply record is current, THEN the version item shall read `🗿 <version>` with no update mark, as it does today.

## Acceptance

- AC-1 (REQ-1, REQ-4): the icons table in-file tests pass with 🚀 on the working stage and ⏳ on the waiting-to-land stage, and the flow sentence and sample board read the new order · verify: `cargo nextest run --offline --locked --lib -E 'test(the_table_holds_eight_different_icons_none_retired_all_on_the_width_list) | test(the_sentences_follow_the_table) | test(the_board_order_names_every_open_icon_once)'`
- AC-2 (REQ-2, REQ-3): the partial piece renders `☑️ <cards>(<open criteria>)` with no `~` and disappears when there is none · verify: `cargo nextest run --offline --locked --lib -E 'test(statusline::render::tests::the_partial_piece_renders_a_count_with_the_partial_icon)'`
- AC-3 (REQ-4, REQ-5): 🔨 sits on the retired lists, ⏳ and ☑️ sit on the width icon list, 🔨 and 🎯 left it, and the one-space rule holds for every printed icon · verify: `cargo nextest run --offline --locked --lib -E 'test(statusline::width::tests::the_icon_list_holds_the_new_flow_icons) | test(one_space_follows_every_icon)'`
- AC-4 (REQ-6, REQ-7): the three output style templates and the home reference carry the new order, name ⏳ only as the waiting-to-land stage, and hold no 🔨 · verify: `cargo nextest run --offline --locked --test home_style_cli --test style_banner_scan --test skill_generalization_scan`
- AC-5 (REQ-8): the statusline goldens and the home-style render fixtures match this head · verify: `cargo nextest run --offline --locked --test statusline_golden --test statusline_flow --test statusline_counts_truth --test statusline_cards`
- AC-6 (REQ-9, REQ-10): the status line draws no `🎯` own-card piece and the state and render code that only fed it is gone · verify: `cargo nextest run --offline --locked --test statusline_flow --test statusline_cards`
- AC-7 (REQ-11, REQ-12): the version piece reads `🗿 <version> (🙏 update)` when the apply record is older and carries no mark when it is current, and `🔄` and `need update!` appear in no status line output · verify: `cargo nextest run --offline --locked --test statusline_flow --test statusline_golden`
- AC-8 (REQ-1..REQ-12): the card set check passes on the head · verify: `moai check affected --card`

## Scope

- write: `.moai/specs/SPEC-20261202-flow-icons/**`
- write: `src/statusline/icons.rs`
- write: `src/statusline/render.rs`
- write: `src/statusline/state.rs`(자기 카드 칸의 MyCard와 그것만 먹이는 코드 정리)
- write: `src/statusline/width.rs`
- write: `templates/claude/output-styles/moai.md`
- write: `templates/claude/output-styles/moai-easy.md`
- write: `templates/claude/output-styles/moai-learn.md`
- write: `skills/moai/references/home` (its `output-style.md`)
- write: `tests/statusline_flow.rs`
- write: `tests/statusline_counts_truth.rs`
- write: `tests/statusline_cards.rs`
- write: `tests/statusline_golden.rs`
- write: `tests/fixtures/statusline-claude/golden/**`
- write: `tests/fixtures/home-style/**`
- write (한 줄, line-lease): `skills/moai/references/source-manifest.json`(스킬 참조 파일의 sha256 재계산)
- read-only: `src/statusline/segments.rs`(감춰진 세션 시간 — 만지지 않아요)
- read-only: `tests/statusline_limits.rs`, `tests/statusline_session.rs`(다른 상태 줄 영역)
- forbidden: 실제 사용자 HOME과 설치된 상태 줄 설정, `skills/moai/workflows/`

## Plan

1. (했어요) 재기: 🔨과 ⏳·☑️의 현재 사용처, 은퇴 목록, 폭 목록, 골든 재생성 방법(`cargo nextest run --test statusline_golden --run-ignored only`, 무시된 테스트 `record_statusline_goldens`)을 읽었어요.
2. RED: `tests/statusline_flow.rs`와 `icons.rs`·`width.rs`·`render.rs`의 안내 테스트가 새 아이콘을 단언하게 바뀌어 지금 코드에서 실패하는 것을 `moai tdd red`로 기록해요.
3. GREEN: `icons.rs`의 WORK·READY 값을 바꾸고 부분 완료 아이콘 ☑️를 더하며, RETIRED에 🔨을 더하고, `width.rs`의 목록을 맞춰요(⏳·☑️·🙏 더하기, 🔨·🎯·🔄 빼기). `render.rs`의 부분 조각이 ☑️와 두 수를 쓰게 하고, 버전 칸의 표시를 `🙏 update` 괄호 형식으로 바꿔요. 자기 카드 칸(mine 조각, `state.rs`의 `Option<MyCard>`와 그것만 먹이는 계산)을 없애요.
4. 출력 스타일 3개와 스킬 홈 참조의 아이콘 문장을 바꿔요(앞머리의 `⏳ Action in progress` 행은 🚀로). 골든과 home-style 골든을 무시된 기록 테스트로 다시 적고 모든 바뀐 골든의 diff를 읽어요.
5. `skills/moai/references/source-manifest.json`을 line-lease 안에서 재계산하고, `cargo fmt --all`, AC verify 명령, `moai check affected --card`를 돌려 READY를 올려요.

## Risks

- 골든 재생성은 여러 줄을 바꿔요: 모든 바뀐 골든의 diff를 읽고 아이콘 자리만 바뀌었는지 확인해요(계획 4단계).
- ☑️는 변이 선택자 U+FE0F를 동반해요(`⏸️`와 같은 모양). 폭 계산과 한 칸 규칙은 기존 검사가 잠가요(AC-3).
- 상태 줄 세션 시간의 ⏳는 렌더에서 늘 감춰져 있어서(#2756) 같은 화면에 두 뜻이 보이는 일은 없어요. 그 고정 테스트(`the_session_time_is_never_shown`)는 이 변경으로 fixture의 랜딩 대기 수가 0이 아니면 실패하니, 그 검사의 뜻(세션 시간 미표시)은 유지한 채 고쳐요.
- 출력 스타일 템플릿은 사용자에게 `moai update`·`home-style-apply`로 퍼져요. 이 저장소의 템플릿과 스킬 참조만 바꾸고, 설치본은 랜딩 뒤 제품 설치 경로로 갱신해요(리더 몫).
- 표기 형식(Q1)을 사용자가 기본안이 아닌 것으로 고르면 REQ-2 문장과 테스트·골든이 그 형태로 바뀌어요.
- 자기 카드 칸의 제거는 렌더·state·테스트·골든 여러 곳을 바꿔요(render.rs의 mine 조각과 `Option<MyCard>`의 계산, narrowing 폭 목록, statusline_flow·statusline_cards의 고정 줄). 골든 diff를 읽을 때 칸이 빠진 것 말고 다른 변화가 없는지 확인해요.
- 🎯는 폭 목록에서는 빠지지만 은퇴 목록에는 넣지 않아요: 진행 보드 제목 줄(`🎯 <제목>`)과 호스트 채팅에서 계속 쓰는 아이콘이라 카드 흐름의 은퇴 규칙(SPEC-20261124-card-flow-icons REQ-10)과 어그러지 않게 그대로 둬요(D-5).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 부분 완료 표기는 `☑️ <카드 수>(<열린 기준 수>)`예요(물결표 없음). 두 수는 카드 본문이 keeping한 값이에요 (대안: `☑️ <카드 수>·<기준 수>`, `☑️ <카드 수>/<기준 수>`) | 카드 본문의 기본안이고, 사용자가 물었던 `~`를 없애요. 질문 Q1에서 다시 고를 수 있어요 | REQ-2 문장과 렌더·골든을 고쳐요 |
| D-2 | 집합을 떠나는 🔨은 은퇴 목록에 더해요 | 파일의 규칙: 은퇴 아이콘은 shipped text에 없어요(SPEC-20261124-card-flow-icons REQ-10). 새 🚀와 ⏳·☑️는 은퇴 목록과 겹치지 않아요(재기) | 목록에서 빼요 |
| D-3 | 출력 스타일 앞머리의 `⏳ Action in progress` 행은 🚀로 바뀌어요 | 카드 본문: 이 변경 뒤 출력 스타일은 ⏳를 랜딩 대기 하나로만 이름해요. 그 행의 뜻(작업 중)은 새 작업 중 아이콘과 같아요 | 행을 되돌려요 |
| D-4 | 세션 시간 세그먼트는 만지지 않아요 | #2756 사용자 지시(2026-11-13)로 렌더에서 늘 감춰져요; 이 카드가 고치는 곳이 아니에요 | 없음 — 이미 감춰져 있어요 |
| D-5 | 상태 줄의 자기 카드 칸(mine, `🎯 C-<n> <단계>`)은 없애고, 🎯는 폭 목록에서만 빼요(은퇴 목록에는 안 넣어요) | 사용자 지시(카드 결정 노트 12258, 2026-12-02): "제거하자 사용하지 않는다". 🎯는 보드 제목과 채팅에서 계속 쓰여요 | 칸과 코드를 되살려요 |
| D-6 | 세로 단계 이름(key `work`·`ready`)은 그대로 두고 아이콘 값만 바꿔요 | 읽는 곳이 key로 상태를 이름해요(테스트·문서), 값만 사용자가 골른 것으로 바뀌어요 | 값을 되돌려요 |
| D-7 | 업데이트 표시는 `🙏 update`이고 버전 칸 안 괄호로 붙어요: `🗿 <버전> (🙏 update)` | 사용자 지시(카드 결정 노트 12259, 2026-12-02): 예시 형식 그대로예요. 🔄와 `need update!`는 없어지고 🔄는 폭 목록에서도 빠져요 | 표시를 되돌려요 |

## Interview

- Q1: 부분 완료 카드의 수 표기는 어떻게 할까요? (가, 기본안) `☑️ 36(64)` — 카드 수와 열린 기준 수를 괄호로 / (나) `☑️ 36·64` / (다) `☑️ 36/64`. 세 가지 모두 물결표는 없애요. → A: (가) 기본안이에요(사용자 답 "☑️ 36(64)", 리더 결정 노트 12262, 2026-12-02). REQ-2가 이미 이 모양이라 개정을 올리지 않아요.
- Q2: 이 설계(첫 번째 개정)를 승인할까요? → A: 승인이에요(사용자 답 "승인 (추천)", 같은 노트; 승인 digest는 frontmatter `approval`에 있어요).

## Result

구현은 RED 커밋 `3a291013f8`과 GREEN 커밋 `e0f710b949`이에요. 2026-12-02, macOS, base `e9f3b42301bda4533790440113f7693807505fe1`(NeXT), 워크트리 `.claude/worktrees/c678-flow-icons`. TDD: `moai tdd red`(레인더 필터 exit 100, test-failure)로 기록하고 GREEN에서 같은 필터가 통과해요(슬롯 리플레이 exit 0).

- AC-1: met — AC-1 verify를 적힌 그대로 heavy-slot에서 돌려 3 passed.
- AC-2: met — `the_partial_piece_renders_a_count_with_the_partial_icon`을 포함한 렌더 필터가 76 passed로 통과(RED 체크와 같은 필터예요).
- AC-3: met — AC-3 verify의 두 번째 셀렉터가 존재하지 않는 이름이었어서 실제 이름(`one_space_follows_every_icon`)으로 바로잡아 2 passed. verify 명령은 승인 digest 표면 밖이라 digest는 그대로예요(`moai spec show`로 확인).
- AC-4: met — `home_style_cli` + `style_banner_scan` + `skill_generalization_scan` 58 passed.
- AC-5: met — 무시된 `record_statusline_goldens`(exit 0)로 골든을 다시 적고 모든 바뀐 골든의 diff를 읽었어요(버전 갱신과 아이콘 자리만; b13·b14의 🔨→🚀 포함, 🎯 행을 가진 골든은 없었어요). 이후 `statusline_golden` 17 passed, `statusline_flow` 8 passed, `statusline_counts_truth`+`statusline_cards` 37 passed 1 skipped(골든 장부 기록자 `#[ignore]`).
- AC-6: met — `statusline_flow` + `statusline_cards` 통과(위 실행), `🎯` 조각은 렌더와 state에서 사라졌어요(grep 0건, `MyCard`·`my_card`·`Whose` 포함).
- AC-7: met — `statusline_flow`의 업데이트 표시 테스트 3개와 `statusline_golden` 통과(표시는 `(🙏 update)`, 🔄와 `need update!`는 제품에 없어요).
- AC-8: met — `moai check affected --card`를 마지막 head에서 READY 영수증으로 돌려요. 요약 줄은 READY 노트와 보충이 실어요.

계획에서 달라진 점이에요.

- 승인된 Scope에 없던 잔여물 두 건을 리더 결정(카드 노트 12287)으로 범위를 넓혀 고쳤어요: ① 스타일 이력 핀 — 이전 렌더(sha 4956255b…, 프로브로 재계산해 이전 핀과 일치 확인)를 `EARLIER_RENDERS`와 `render-10.md`로 남기고 새 렌더(4dca32a4…)를 핀했어요 ② mine 조각을 고정하던 `statusline_worktree_label`(flow_held)과 `statusline_numbers_only`(렌더 테스트 이름 핀 — 개명된 테스트 이름으로)를 새 세계에 맞췄어요.
- `docs/rust-product-path.md`는 범위에 넣지 않았어요(리더 결정: C-676이 docs/를 추적에서 빼는 중이라 modify/delete 충돌; 기준 2는 추적되는 제품 파일로 읽어요). 그래서 그 문서의 `🎯 C-<n>` 문장은 남아 있고, 그 문장을 요구하는 `statusline_numbers_only`의 문서 검사도 그대로 통과해요.
- 새 상태 폴더 이름을 쓰지 않았고(스캔 기준선 유지), 스킬 참조 파일이 바뀌어 `source-manifest.json`을 line-lease 안에서 재계산했어요.
- 돌리지 않은 것: Windows·Linux, 전체 cargo test, 뮤턴트(tier 1 범위라 요청되지 않아요 — 본 카드의 최종 tier는 READY가 경로의 floor로 정해요).
