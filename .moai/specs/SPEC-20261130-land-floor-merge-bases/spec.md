---
id: SPEC-20261130-land-floor-merge-bases
title: "랜딩 floor가 랜딩이 실제로 쓰는 변경도 재요"
status: approved
revision: 1
created: 2026-11-30
approval:
  by: user
  at: 2026-11-30
  basis: "C-633 카드 결정 노트 11666(리더 기록, 2026-11-30T08:57:09Z): 사용자가 리더 세션의 질문 도구에서 두 질문에 한 번에 답했어요. 방식 질문에 '(가) 랜딩이 쓰는 변경도 재기 (추천)', 'SPEC-20261130-land-floor-merge-bases(head 6df47486f3)를 위에서 고른 안의 글로 승인할까요?' 질문(digest (가) sha256:289d7012864b1b16214b24a62078e1ce597eb58aa4ee85c87e585ec1b8a6892e 와 기본값 다섯 가지를 함께 물음)에 '승인'. 물은 ③ 은 레인 노트 11664 의 글보다 짧았고(파일 이름 변경으로 게이트 파일을 쓰는 SPEC 없는 head 문장이 빠짐), 그 문장은 D-3 에 있고 승인 digest 가 담아요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:289d7012864b1b16214b24a62078e1ce597eb58aa4ee85c87e585ec1b8a6892e"
---

# 랜딩 floor가 랜딩이 실제로 쓰는 변경도 재요

## Intent

랜딩 floor 는 verdict 가 말한 tier 를 head 가 바꾼 경로로 올려요. 게이트 파일을 바꾸는 head 는 tier 2 가 되고, 랜딩하지 않는 세션의 PASS 와 receipt 가 있어야 랜딩돼요. 지금 floor 는 merge base 하나와 head 를 비교해요(`src/card/land/check.rs` 의 `floor_tier`, `git merge-base`). 랜딩이 통합 브랜치에 쓰는 것과 이 비교는 같지 않아서, tier 0 PASS 로 게이트 파일이 바뀌는 길이 있어요.

지금 동작(통합 tip `3e3877ee29` 를 머지한 브랜치에서 실행, 테스트 커밋 `d390cf9d88`·`0c31e72804`):

| 사례 | `card land` 의 지금 답(`land-batch` 는 같은 판정, 배치로 확인한 것은 1·2) |
| --- | --- |
| 1. 교차 머지 이력(merge base 둘), git 이 floor 변경이 안 보이는 base 를 고름 | tier 0 으로 랜딩. 게이트 파일이 "o" 에서 "e" 로 바뀜 |
| 2. 같은 이력, git 이 floor 변경이 보이는 base 를 고름 | `receipt_missing` (tier 2) 로 거절 |
| 3. 이어 작업 head(앞 head 가 랜딩된 뒤 같은 브랜치에서 한 커밋 더, merge base 둘), git 이 tip 쪽 base 를 고름 | tier 0 으로 랜딩. 게이트 파일은 그대로 |
| 4. 같은 head, git 이 레인 쪽 base 를 고름 | `receipt_missing` (tier 2) 로 거절. 게이트 변경을 더하지 않는데도 거절 |
| 5. tip 이 노트 파일을 게이트 경로로 이름을 바꿨고, head 는 옛 이름의 파일을 고침(merge base 하나) | tier 0 으로 랜딩. 머지가 head 의 수정을 게이트 파일에 씀 |

## Docs

사용자에게 달라지는 것: `moai card land` 와 `moai card land-batch` 가 위 사례 1 과 5 의 head 를 거절해요. 답은 평소의 tier 2 거절과 같아요(`receipt_missing: the head is tier 2: …`, 랜딩하는 세션이 리뷰어면 `lander_review`). 고치는 방법도 같아요: 랜딩하지 않는 리뷰어가 그 head 의 receipt 를 인용해 `moai card verdict` 로 PASS 를 기록해요. 예: 통합 브랜치에서 이름이 바뀐 파일을 옛 이름으로 고친 레인이 tier 0 PASS 만 가지고 있으면, 새 이름이 게이트 경로일 때 거절돼요. 개념: floor 는 "리뷰어가 낮게 말해도 바꾼 파일이 정하는 최소 tier" 예요.

## Non-goals

- `card submit` (`src/card/submit.rs:169`), `moai bundle check` (`src/bundle.rs:333`), CI 의 audit-gate (`src/gate_collect.rs:1025`) 가 merge base 하나로 재는 것. 그대로 둬요.
- SPEC 없는 head 의 배치 통과 판정(`SPEC-20261129-batch-lands-specless-heads`, `src/card/land/batch.rs`). 이 SPEC 은 그 판정을 바꾸지 않아요. 남는 것은 Risks 에 적어요.
- 사례 4 처럼 지금 필요보다 높게 재는 것을 낮추기.
- floor 경로 목록, tier 규칙, 리뷰어와 lander 규칙, receipt 규칙의 변경.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
-->
- REQ-1: When a landing moves the integration branch to a candidate that is not the audited head itself, the landing check shall judge the head's tier as the higher of the tier it gives today and the floor of the paths between the candidate's first parent and the candidate. · failure: none — a git read this needs that fails goes the way every unreadable read of the check goes (enforce refuses; observe reports `check_unreadable`).
- REQ-2: The landing check shall judge no head at a lower tier than it does today.
- REQ-3: Where the candidate is the audited head itself, the landing check shall judge it as it does today, with the same git calls.

정의: 후보(candidate)는 랜딩이 통합 브랜치에 쓰는 커밋이에요. audited head 자체이거나, 그 head 를 두 번째 부모로 한 clean join 이에요(`land-batch` 가 만드는 커밋 포함). `land-batch` 의 사전 점검에서 후보의 첫 부모는 앞 head 의 후보라서, 앞 head 의 변경은 뒤 head 에 더해지지 않아요.

## Acceptance

- AC-1 (REQ-1): 사례 1 과 2 를 `card land` 가 tier 2 로 거절하고 브랜치와 카드가 그대로예요 · verify: `cargo test --locked --offline --test card card_land_refuses_a_floor_change_one_merge_base_hides`
- AC-2 (REQ-1): 사례 1 과 2 의 head 를 `land-batch` 가 떨어뜨리고 다른 head 는 랜딩해요 · verify: `cargo test --locked --offline --test card land_batch_drops_a_floor_change_one_merge_base_hides`
- AC-3 (REQ-1): 사례 5 를 tier 2 로 거절해요 · verify: `cargo test --locked --offline --test card card_land_refuses_a_floor_change_a_tip_rename_carries`
- AC-4 (REQ-2): 사례 3 과 4 의 답이 지금과 같아요 · verify: `cargo test --locked --offline --test card a_continuation_head_is_judged_by_the_merge_base_git_names`
- AC-5 (REQ-1): 첫 head 가 게이트 파일을 바꾸고 둘째 head 가 노트만 더하는 배치에서 둘째 head 는 tier 0 PASS 로 랜딩돼요 · verify: `cargo test --locked --offline --test card land_batch_does_not_judge_a_head_by_the_head_before_it`
- AC-6 (REQ-3): 랜딩 git 호출 골든 파일은 id 번호를 빼고 비교하면 join 후보의 측정에 해당하는 줄이 늘기만 해요 · verify: `cargo test --locked --offline --test card card_land_boundary`
- AC-7 (REQ-2): 기존 floor 테스트가 고침 없이 통과해요 · verify: `cargo test --locked --offline --test gate_registry_tier`

## Scope

- write: `.moai/specs/SPEC-20261130-land-floor-merge-bases/`, `src/card/land/check.rs`, `tests/card/card_land_batch_cli.rs`, `tests/card/card_land_floor_bases_cli.rs`, `tests/fixtures/land_boundary/land_git_calls.txt`, `tests/fixtures/land_boundary/land_batch_git_calls.txt`
- read-only: `src/card/land.rs`, `src/card/land/batch.rs`, `src/landcore/mod.rs`, `src/card/submit.rs`, `src/release_audit_summary.rs`, `src/gate.rs`
- forbidden: 지금 거절되는 head 가 랜딩되게 되는 변경, floor 경로 목록의 변경, 기존 테스트의 기대 약화, Python, push·태그·릴리스

## Plan

1. 실패하는 테스트와 이 초안을 커밋해요. 승인 전에는 제품 코드를 쓰지 않아요.
2. 승인 뒤 최신 `NeXT` 를 머지하고, `judge_pass` 와 `batch.rs` 의 호출을 다시 읽어요.
3. `judge_pass` 에서 `head != verdict_head` 이고 브랜치를 옮기는 랜딩이면, 후보의 첫 부모에서 후보까지를 `floor_tier` 로 한 번 더 재고 높은 값을 써요.
4. AC-5 테스트를 더해요.
5. 골든 파일을 갱신하고, diff 에 지워지거나 순서가 바뀐 줄이 없는지 확인해요.
6. 가드 뮤턴트: 더한 측정을 빼면 AC-1 ~ AC-3 이 실패해야 해요. 측정 기준을 tip 으로 바꾸면 AC-5 가 실패해야 해요.
7. 확인: `moai check affected --card`.

## Interview

- Q1: 랜딩 floor 를 어느 방식으로 고치나요? (가) 랜딩이 쓰는 변경도 재기, (나) 모든 merge base 읽기, (다) merge base 가 둘 이상이면 거절 → A: (가) 랜딩이 쓰는 변경도 재기, 그리고 SPEC 승인(2026-11-30, 카드 노트 11666).

## Risks

- merge base 가 둘 이상인 head 의 실제 빈도: unverified(워크트리 가드 거절, 카드 노트 11642).
- `release-audit-summary`(`src/release_audit_summary.rs:815`)는 같은 `check::judge` 를 지난 랜딩에 다시 돌리고, 릴리스 PR 의 audit-gate 가 그 요약을 읽어요(`src/audit_gate.rs:24`). 새로 거절되는 지난 랜딩이 몇 개인지는 미측정이에요.
- `tests/card/card_land_boundary_cli.rs:38` 의 `@cc:careful` 은 코드를 옮길 때 골든 파일을 다시 쓰지 말라는 주의예요. 이번 변경은 git 호출을 더하는 동작 변경이라 줄이 늘어요. 그 밖의 차이가 나오면 멈추고 알려요.
- specless 배치 작업은 `3e3877ee29` 로 랜딩됐고 이 브랜치에 머지했어요(`c313774`). 그 뒤 테스트가 receipt 없는 PASS 를 직접 기록하게 고쳤어요(`0c31e72804`).
- Non-goals 에 적은 곳은 같은 이력에서 여전히 낮게 잴 수 있어요. 교차 이력의 SPEC 없는 head 는 커밋 단위 판정이 잡아 `no_spec` 으로 빠져요. tip 의 파일 이름 변경으로 게이트 파일을 쓰는 SPEC 없는 head 는 그 판정을 지나 배치로 랜딩돼요(둘 다 `3e3877ee29` 를 머지한 트리에서 임시 테스트로 확인, 커밋 안 함). 이 SPEC 뒤에는 랜딩 판정이 그 head 를 tier 2 로 재서 receipt 와 다른 리뷰어를 요구할 것으로 봐요(구현 전). SPEC 이 없다는 이유로 빼지는 않아요. `card land` 는 지금도 SPEC 이 없다는 이유로는 tier 2 head 도 거절하지 않아요(`src/card/spec_link.rs:114`, receipt·리뷰어 규칙은 그대로).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | floor 는 지금 값에 랜딩이 쓰는 변경(후보의 첫 부모에서 후보까지)을 더해 높은 tier 를 써요. merge base 를 늘려 읽거나 개수로 거절하지 않아요 | 사용자 선택(Interview Q1). 사례 1 과 5 를 막고, 사례 3 을 새로 거절하지 않아요 | `judge_pass` 의 더한 측정을 지워요 |
| D-2 | `floor_tier` 함수의 뜻은 바꾸지 않고 `judge_pass` 에서 더해요 | 레인 결정. `card submit`, specless 배치 판정, `tests/gate_registry_tier.rs` 가 같은 함수를 써요 | 해당 없음 |
| D-3 | `card submit`, `bundle check`, CI audit-gate, SPEC 없는 head 의 배치 통과 판정은 이 SPEC 에서 바꾸지 않아요. tip 의 파일 이름 변경으로 게이트 파일을 쓰는 SPEC 없는 head 도 `no_spec` 으로 빼지 않아요 | 승인 질문에 함께 밝힌 기본값. `card land` 는 지금도 SPEC 이 없다는 이유로는 tier 2 head 도 거절하지 않아요(`src/card/spec_link.rs:114`, receipt·리뷰어 규칙은 그대로) | 후속 카드로 넓혀요 |
| D-4 | `release-audit-summary` 는 랜딩과 같은 판정을 계속 써요. 지난 랜딩 가운데 랜딩이 쓴 변경 때문에 새로 거절되는 것은 요약에 `NONE` 으로 나오고, 그 릴리스의 audit-gate 가 멈춰요 | 승인 질문에 함께 밝힌 기본값. 요약은 `card land` 의 규칙으로 판정해요(`src/release_audit_summary.rs:799`) | 요약이 옛 규칙을 쓰게 갈라요 |

## Result

구현 커밋 `e349483ecf`(2026-11-30 UTC). `judge_pass` 가 브랜치를 옮기고 후보가 audited head 가 아닐 때, 후보의 첫 부모에서 후보까지를 `floor_tier` 로 한 번 더 재요.

- AC-1: met — `card_land_refuses_a_floor_change_one_merge_base_hides` 통과(1 passed). 수리 전에는 실패했어요.
- AC-2: met — `land_batch_drops_a_floor_change_one_merge_base_hides` 통과(1 passed). 수리 전에는 실패했어요.
- AC-3: met — `card_land_refuses_a_floor_change_a_tip_rename_carries` 통과(1 passed). 수리 전에는 실패했어요.
- AC-4: met — `a_continuation_head_is_judged_by_the_merge_base_git_names` 통과(1 passed). 사례 3 과 4 의 답이 수리 전과 같아요.
- AC-5: met — `land_batch_does_not_judge_a_head_by_the_head_before_it` 통과(1 passed). 측정 기준을 tip 으로 바꾼 뮤턴트에서 실패해요.
- AC-6: met — `card_land_boundary` 14 passed. 골든 파일 두 개는 id 번호를 빼면 줄이 늘기만 했어요(`land_git_calls.txt` 2줄, `land_batch_git_calls.txt` 8줄).
- AC-7: met — `gate_registry_tier` 31 passed, 고친 줄 없음.

남은 빈틈:

- `card submit`, `bundle check`, CI audit-gate, SPEC 없는 head 의 배치 통과 판정은 merge base 하나로 재는 그대로예요(D-3).
- tip 의 파일 이름 변경으로 게이트 파일을 쓰는 SPEC 없는 head 는 랜딩 판정에서 tier 2 로 재져 receipt 와 다른 리뷰어가 필요해요(코드 읽기, 이 모양의 SPEC 없는 head 테스트는 없어요).
- `release-audit-summary` 에서 새로 거절될 지난 랜딩의 수는 재지 않았어요.
- merge base 가 둘 이상인 head 의 실제 빈도는 확인하지 못했어요(워크트리 가드 거절, 카드 노트 11642).
- Windows 와 Linux 는 안 돌렸어요(not_run).
