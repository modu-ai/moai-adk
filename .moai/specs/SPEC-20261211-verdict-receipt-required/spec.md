---
id: SPEC-20261211-verdict-receipt-required
title: "card verdict refuses a tier 1 or 2 PASS that cites no passing receipt"
status: approved
revision: 1
created: 2026-12-11
branch: spec/verdict-receipt-required-20261211
approval: {by: user, at: 2026-12-11, basis: "사용자 결정(C-1000 SPEC 승인, 2026-12-11 21:57 KST; 리더 USER-DECISION 노트 14630, 결정 로그 239행)", digest: "sha256:b1442521c3deadd1d5b0dc300941a66c431371e875d2d8de95bb6a651cdfcd91"}
---

# card verdict refuses a tier 1 or 2 PASS that cites no passing receipt

## Intent

`card verdict`는 tier 1 이상 PASS를 체크 결과(receipt) 없이도 그대로 기록하고, 랜딩의 `receipt_missing`이 몇십 분 뒤에야 그것을 거절해 묶음 하나를 버려요(2026-12-11에 두 번). 랜딩이 쓰는 규칙(체크 결과가 같은 head를 이름 짓고, 단계가 1개 이상이며, 모두 exit 0)을 판정을 기록하는 순간에 같이 걸어요. 게이트는 강화만 하고 약화하지 않아요.

## Docs

판정을 기록하는 리뷰어에게: tier 1 또는 2의 PASS는 `--receipt-head <판정과 같은 head>`와 `--receipt-step NAME=EXIT`를 단계마다 붙여야 기록돼요. 빠뜨리면 명령이 아무것도 쓰지 않고 거절하며, 오류가 형식을 보여 줘요. 예: `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass --tier 1 --evidence "..." --receipt-head <40hex> --receipt-step fmt=0 --receipt-step test=0`. tier 0 판정과 FAIL 판정은 지금처럼 체크 결과 없이 기록돼요.

## Non-goals

- 랜딩 쪽 검사(`receipt_missing`, `lander_review`, 하한 tier 계산)는 바뀌지 않아요.
- 이미 기록된 판정 이벤트는 읽고 해석하는 방식이 그대로예요.
- 체크 결과의 단계 이름이나 단계 목록을 정해진 집합으로 강제하지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a reviewer records a PASS at tier 1 or 2, the verdict command shall require a receipt that names the verdict's own head, holds at least one step and has every step exit 0.
- REQ-2 (REQ-1): IF the receipt is missing, names another head, holds no step or holds a step with a non-zero exit, THEN the verdict command shall refuse, write nothing and show the `--receipt-head` and `--receipt-step NAME=EXIT` form in its error.
- REQ-3: When a reviewer records a tier 0 PASS or any FAIL, the verdict command shall record it with or without a receipt as before · failure: none — nothing new is asked of these verdicts.

## Acceptance

- AC-1 (REQ-1, REQ-2): a tier 1 and a tier 2 PASS with no receipt, a receipt of another head, no step, or a step with a non-zero exit is refused with nothing written and an error that shows the receipt form, and a PASS with a passing receipt of its head is recorded · verify: `cargo test --locked --offline --test card card_verdict_cli`
- AC-2 (REQ-3): a tier 0 PASS and a FAIL at any tier are recorded without a receipt · verify: `cargo test --locked --offline --test card card_verdict_cli`
- AC-3 (REQ-1): the landing check keeps its own rule and the existing landing tests stay green · verify: `cargo test --locked --offline --test card card_land`

## Scope

- write: `.moai/specs/SPEC-20261211-verdict-receipt-required/spec.md`, `src/card/verdict.rs`, `tests/card/card_verdict_cli.rs`, and the test fixtures of `tests/card/` that record a tier 1 or 2 PASS without a receipt
- read-only: `src/card/land/check.rs`, `src/ops/card.rs`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, any weakening of `src/card/land/`

## Plan

1. `tests/card/card_verdict_cli.rs`에 AC-1과 AC-2의 테스트를 먼저 써서 실패를 확인해요(RED).
2. `src/card/verdict.rs`의 `verdict`에, 입력 검사 뒤 쓰기 전에, 랜딩의 `receipt_ok`와 같은 규칙을 걸고 오류에 형식을 넣어요(GREEN).
3. `tests/card/`에서 영수증 없이 tier 1 이상 PASS를 기록하던 다른 테스트를 찾아 영수증을 붙여요. 이것은 테스트가 새 규칙에 맞게 바뀌는 것이고 단언이 느슨해지지 않아요.
4. `card_verdict_cli`와 `card_land` 계열을 돌리고 `check affected --card`로 마무리해요.

## Risks

- 다른 테스트 파일이 같은 CLI로 tier 1 이상 PASS를 영수증 없이 기록하고 있을 수 있어요(3단계에서 찾아요).
- `src/ops/card.rs`의 도움말 문장이 옛 규칙을 말할 수 있어요. 공유 파일이라 이 카드는 읽기만 하고 필요하면 line-lease로 한 줄만 고쳐요.
- 판정 명령은 tier 2 경로(판정 게이트)이므로 독립 풀 리뷰가 필요해요.

## Interview

- none: 규칙의 내용은 랜딩의 `receipt_ok`가 이미 정했고, 카드 본문이 기록 시점으로 옮기라고 해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 규칙은 `src/card/verdict.rs`의 `verdict`에 두고 `src/ops/card.rs`는 건드리지 않아요 | 판정 기록 논리가 이 파일에 있어요 | 검사를 지워요 |
| D-2 | 영수증 head가 판정 head와 달라도 거절해요 | 랜딩의 `receipt_ok`가 `r.head == event.head`를 요구해요 | 비교를 지워요 |

## Result

과제와 결정: 같은 원인으로 랜딩 묶음이 두 번 버려졌어요(체크 결과 없는 tier 1 PASS가 기록은 되고 랜딩에서야 `receipt_missing`으로 거절됨). 사용자가 SPEC을 승인했고(2026-12-11, 결정 로그 239행), 랜딩의 규칙을 판정 기록 시점에 걸었어요. 게이트는 강화만 했어요.

바뀐 것:
- `src/card/verdict.rs`의 `receipt_gate`: tier 1 또는 2의 PASS는 판정과 같은 head를 이름 짓고 단계가 1개 이상이며 모든 단계가 exit 0인 체크 결과가 있어야 기록돼요. 어긋나면 아무것도 쓰지 않고 `--receipt-head`와 `--receipt-step NAME=EXIT` 형식을 오류에 보여 줘요. head·base 커밋 검사 뒤에 걸려서 기존 거절 메시지는 그대로예요.
- tier 0 PASS와 모든 FAIL은 전처럼 체크 결과 없이 기록돼요. `src/card/land/`는 바뀌지 않았어요.
- 체크 결과 없이 tier 1 PASS를 기록하던 카드 테스트(`card_verdict_cli`, `card_auditor_candidates_cli`, `card_leader_release_cli`, `card_review_lease_hold_cli`, `card_wip_limit`)에 체크 결과를 붙였어요. 랜딩의 `receipt_missing`을 확인하는 `card_land_open_criteria`의 테스트는 그 판정 이벤트를 원장에 직접 넣어요(CLI로는 더 기록할 수 없어요).

커밋(`git log --oneline 719d5e38a0..HEAD`의 출력):
- a25dc36a5b docs(spec): draft
- b645cac46e docs(spec): 사용자 승인 기록
- c451db024a feat(card): 판정 기록 시점에 체크 결과를 요구해요

검증:
- AC-1: met — `cargo test --locked --offline --test card card_verdict_cli` 14 passed(새 테스트 `a_tier_one_or_two_pass_needs_a_passing_receipt_of_its_head` 포함)
- AC-2: met — 같은 실행(`a_tier_zero_pass_and_any_fail_are_recorded_without_a_receipt` 포함). 가드 뮤턴트 2개를 돌려 둘 다 죽었어요(exit 101): 게이트 호출을 `if false && …`로 끄면 첫 테스트가, 게이트를 FAIL에도 걸면(`pass &&` 제거) 둘째 테스트가 실패해요.
- AC-3: met — `cargo test --locked --offline --test card` 전체(2084개)에서 `card_land*` 포함 2080개가 통과했고 실패 4개는 모두 위 보정 전의 `card_verdict_cli` 테스트였어요. 보정 뒤 `card_verdict_cli` 14 passed.
