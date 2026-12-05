---
id: SPEC-20261204-stale-base-join-guidance
title: "card land stale_base 안내를 통과하는 조인 절차로 고치고 submit 경고를 넣음"
status: approved
revision: 1
created: 2026-12-04
branch: spec/stale-base-join-guidance-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 ANSWER(2026-12-04): 사용자가 리더 창의 선택 질문에서 \"승인 (추천)\"을 골랐어요. 대상은 이 SPEC 의 개정 1이고, 리더가 같은 approval digest 를 다시 읽어 확인했어요. 승인 질문에 넣은 digest 는 이 SPEC 이 승인 전에 기록한 값이에요.", digest: "sha256:9f7d5f3d6b07897ac01d3018f16e73bc10a39996c6a16da65f690b3c03a86c85"}
---

# card land stale_base 안내를 통과하는 조인 절차로 고치고 submit 경고를 넣음

## Intent

`moai card land`가 `stale_base`로 거절하면서 "merge the tip into the head and land the merge"라고 안내하지만, 그대로 따르면 첫 부모가 head인 머지가 만들어져 같은 `stale_base`로 다시 거절된다(`standing()`은 tip이 첫 부모 선에 있어야 OnTip으로 봄). leader-mo-ai-kr이 실제로 PASS 뒤에 거절을 보고 감사 한 바퀴를 버렸다(2026-12-04, moai 4.2649.79-dev). 안내를 실제로 통과하는 절차(첫 부모가 tip인 머지)로 고치고, 제출 단계에서 같은 상태를 감사 전에 경고로 잡는다. 같은 문제의 두 번째 사례(C-707, C-714 — 다른 SHA로 랜딩된 커밋의 사본을 품은 제출)가 노트 12607로 범위를 넓혔다.

## Docs

카드를 제출하려는 레인이 `stale_base` 거절을 받으면, 안내가 가리키는 절차는 이제 실제로 통과하는 형태다. 예: tip에서 새 워크트리를 만들고 그 안에서 `git merge --no-ff <head>`를 실행하면 첫 부모가 tip인 머지가 생기고, 그 머지 head를 `card land --head`에 넣으면 통과한다. `card submit`은 tip이 head의 첫 부모 선에 없거나 제출 범위가 오래된 merge-base·이미 integration에 있는 커밋의 patch-id 사본을 품으면 감사 전에 `warnings`로 알려준다(거절은 아니다). 이 변화는 NeXT-Flow의 랜딩 절차 문서(이미 올바른 절차를 담은 docs 두 곳)와 함께 읽는다.

## Non-goals

- Stale 판정 규칙 자체(`standing()`의 첫 부모 선 판정)는 바꾸지 않는다.
- 리더 조인 랜딩 절차는 그대로 둔다.
- `card submit`에 새 거절을 넣지 않는다 — 경고만이다.
- `skills/moai/references/flows/next-flow.md`와 `docs/leader-rules.md`는 이미 올바른 절차를 담고 있어 문장을 바꾸지 않는다.

## Requirements

- REQ-1: When card land refuses a candidate as stale_base, the refusal message shall name the join that passes: a merge whose first parent is the integration tip made at the tip (`git merge --no-ff <head>` in a fresh worktree from the tip) and the merge head to land. · failure: none — the refusal message is itself the failure output
- REQ-2: The card land command help shall name the same passing join for a stale_base head.
- REQ-3: When the integration tip is not on the first-parent line of the head at card submit, the submit answer shall carry a warning naming the same join, never a refusal. · failure: none — the warning is advisory and the leader join landing stays working
- REQ-4: When the merge base of the head and the integration branch is older than the integration tip or a commit in the submitted range has a patch-id equal to a commit on the integration branch, the submit answer shall carry a warning naming the stale or copied range, never a refusal. · failure: none — the warning is advisory
- REQ-5: When a changed path outside the reservation's write scope is covered by a recorded line-lease of the card, the submit answer's outside_scope shall not list that path. · failure: none — the outside_scope list is a report, and the lease events are the record of a legal write

## Acceptance

- AC-1 (REQ-1): stale_base 경계 시험이 새 문장을 핀하고, 그 문장의 절차를 그대로 따라 만든 첫 부모가 tip인 머지가 같은 픽스처에서 card land를 통과한다 · verify: `cargo nextest run --offline --locked --test card_land_boundary_cli`
- AC-2 (REQ-2): `card land --help` 문장이 같은 절차를 이름하고 골든이 맞는다 · verify: `cargo nextest run --offline --locked --test help_layout`
- AC-3 (REQ-3): tip이 head의 첫 부모 선에 없는 픽스처에서 card submit이 경고를 실고 거절 없이 통과한다 · verify: `cargo nextest run --offline --locked --test card_submit_cli`
- AC-4 (REQ-4): merge-base가 현재 tip보다 오래된 픽스처와 patch-id 사본을 품은 픽스처에서 각각 경고가 나온다 · verify: `cargo nextest run --offline --locked --test card_submit_cli`
- AC-5 (REQ-5): reopen 때 스코프에서 빠지고 line-lease 이벤트로 기록된 경로가 outside_scope에 다시 나오지 않는다 · verify: `cargo nextest run --offline --locked --test card_submit_cli`

## Scope

- write: `src/card/land.rs`, `src/card/submit.rs`, `src/ops/card.rs`, `tests/card/card_land_boundary_cli.rs`, `tests/card/card_submit_cli.rs`, `tests/fixtures/help/**`, `.moai/specs/SPEC-20261204-stale-base-join-guidance/**`
- read-only: `src/card/landed.rs`, `src/ledger/**`, `skills/moai/references/flows/next-flow.md`, `docs/leader-rules.md`
- forbidden: `src/card/landed.rs`의 `standing()` Stale 판정 본문, `src/gate*`, `skills/moai/references/flows/next-flow.md`의 문장

## Plan

1. RED: 경계 시험에 새 stale_base 문장 핀과 첫 부모가 tip인 머지의 통과 재현을 넣고, card_submit_cli에 경고 시험 세 가지(tip 미포함·merge-base 노후·patch-id 사본)와 outside_scope lease 제외 시험을 넣는다.
2. `src/card/land.rs`의 stale_base 문장을 통과하는 절차로 바꾸고, `src/ops/card.rs`의 card land help 문장에 같은 절차를 넣은 뒤 help 골든을 재생성한다.
3. `src/card/submit.rs`에 standing 재사용 경고, merge-base 노고 판정, `git patch-id` 기반 사본 비교, outside_scope의 line-lease 제외를 넣는다.
4. `cargo fmt --all` 후 `moai check affected --card`를 bare로 돌려 READY를 쓴다.

## Risks

- patch-id 비교는 범위 커밋 수에 선형이고, 실제 사본은 참 경고지만 계산이 느껴질 수 있다 — 경고만이라 안전하고, 시험은 작은 픽스처로 비용을 묶는다.
- 문장 변경은 골든과 문장 핀 시험에 파급된다 — 변경 전 grep으로 핀을 모두 확인한다(현재 land.rs:588과 경계 시험 한 곳).
- submit 응답의 warnings 소비자는 추가만 보고 거절이 없으니 동작이 느껴지지 않는다.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 제출 단계는 경고만 하고 거절하지 않는다 | 리더 카드 본문 할일 2·노트 12607(2026-12-04) | 경고를 enforce로 올리는 별도 기록 결정 |
| D-2 | 커밋 사본 판정은 `git patch-id`로 한다 | git patch-id는 diff 내용 기반의 안정 지문이라 SHA가 달라도 같은 패치를 잡는다 | patch-id 비교 단계 제거 |
| D-3 | aaron nit(outside_scope가 reopen 뒤 빠진 경로를 계속 넣음)을 같은 카드에서 처리한다 | 리더 허용(2026-12-04, 같은 파일 src/card/submit.rs) | 별도 카드로 분리 |

## Interview

- Q1: 경고가 거절을 대신해도 감사와 랜딩이 약해지지 않나요? → A: 리더가 경고만이라 정했어요(노트 12607). 판정 규칙과 랜딩 게이트는 그대로 두고, 감사 전에 문제를 보이는 자리만 늘려요.

## Result

- AC-1: met — card_land_boundary_land_stale_base_keeps_its_kind_and_text 가 새 거절 문장을 핀했고(card_land_boundary_cli), card_land_boundary_the_stale_guidance_form_passes 가 첫 부모가 tip인 머지로 card land 통과(moved·closed true)를 관찰했어요. 안내 문장을 옛 문장으로 되돌린 가드 뮤턴트가 이 시험을 죽였어요(exit 100).
- AC-2: met — src/ops/card.rs 의 card land help 문장이 같은 절차를 이름해요(line-lease 아래 적용·커밋). help_layout 이 통과하고 골든은 불변이에요(골든은 root help 와 명령 목록만 고정).
- AC-3: met — a_stale_head_is_warned_with_the_join_procedure_and_not_refused 가 tip이 첫 부모 선에 없는 제출이 review 까지 가고 경고에 절차와 `git merge --no-ff` 를 이름하는 걸 관찰했어요. standing 비교를 Inside 로 바꾼 가드 뮤턴트가 이 시험을 죽였어요(exit 100).
- AC-4: met — a_patch_id_copy_on_the_integration_branch_is_warned 가 patch-id 사본 경고를 관찰했고(커밋 sha 비교로 되돌린 가드 뮤턴트 exit 100), merge-base 가 tip 보다 오래된 경고는 같은 stale 픽스처에서 `older than the integration tip` 로 관찰돼요.
- AC-5: met — a_line_lease_path_is_not_listed_in_outside_scope_again 가 line-lease 이벤트로 기록된 경로가 outside_scope 에 다시 나오지 않는 걸 관찰했어요. lease 필터를 제거한 가드 뮤턴트가 이 시험을 죽였어요(exit 100).
