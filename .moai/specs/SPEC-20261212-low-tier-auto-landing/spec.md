---
id: SPEC-20261212-low-tier-auto-landing
title: "tier 0·1 heads land on the check result and review assigns a reviewer only at tier 2"
status: approved
revision: 1
created: 2026-12-12
approval: {by: user, at: 2026-12-12, basis: "사용자 결정(C-1010 SPEC 승인, 2026-12-12 10:28 KST; 리더 USER-DECISION 노트, 결정 로그 248행)", digest: "sha256:bb6cd3ca8dadfe678d7c08e0b5475fa5e9f7c9a96640a3e833264ed98dbc0e3e"}
---

# tier 0·1 heads land on the check result and review assigns a reviewer only at tier 2

## Intent

SPEC-20261207-lean-checks-auto-landing 가 정한 "tier 0·1 head는 체크 결과와 테스트 약화 검사만으로 랜딩하고, tier 2만 다른 세션이 리뷰해요"(사용자 결정 244, 2026-12-12)를 흐름 전체에 맞춰요. 지금은 `card submit`이 쓰는 READY 노트의 `tier:` 줄을 체크 결과 경로가 읽지 못해 이 경로가 손으로 쓴 노트에서만 열리고, `card review`는 tier와 상관없이 리뷰어를 배정하며, CLAUDE.md 흐름 6·7과 리더 지침에는 land-queue와 이 경로가 한 줄도 없어요. 이 SPEC은 그 세 곳을 한 번에 맞춰요.

## Docs

CLAUDE.md 흐름 6·7과 리더 규칙, `skills/moai/workflows/leader.md`, `skills/moai/references/flows/landing-release.md`가 같은 문장을 말해요: 리더는 매 라운드 `moai card land-queue`로 랜딩하고, tier 0·1 head는 체크 결과와 테스트 약화 검사로 리뷰 없이, tier 2 head는 다른 세션의 독립 리뷰로 랜딩해요. 그 밖의 게이트 문장은 그대로예요.

## Non-goals

- 체크 결과 경로의 규칙(카드 세트 receipt, 테스트 약화 검사, 바닥 경로 tier)과 tier 2의 독립 리뷰·SPEC 승인 규칙은 바꾸지 않아요.
- 후보 브랜치 CI 검사와 land-queue의 묶음 크기·순서는 건드리지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card submit` writes the READY note, the note shall carry a line `audit-tier: <tier>` among its first ten lines, with the tier the `tier:` line states · failure: none — the line is text of the note the same step already writes.
- REQ-2: When `card land-queue` reads a card in `review` that has no verdict and whose newest READY note names a head of tier 0 or 1 by its stated tier and by the floor of its changed paths, the queue shall put that head into a landing group when its card-set check result passes and the weakened-test scan finds nothing.
- REQ-3 (REQ-2): IF the card-set check result of a tier 0 or 1 head is missing or failing, or the scan finds a weakened test or cannot be read, THEN the queue shall leave the head out and print it as an exception with its reason.
- REQ-4: The queue shall land a head of tier 2 only when an independent PASS of that exact head exists, as before.
- REQ-5: When `card review` records a review, the review shall assign a reviewer only when the newest READY note's head is tier 2 by its stated tier or by the floor of the paths it changes against the integration tip · failure: none — an assignment that cannot be judged stays the assignment `card review` already makes, so a head with no stated tier is assigned.
- REQ-6 (REQ-5): IF the head states tier 0 or 1 and changes no floor path, THEN the review shall answer `auditor.reason` `below_tier_2` and write no assignment.
- REQ-7: When the leader or a lane reads the flow documents, the documents shall say that the leader lands every round with `card land-queue`, that tier 0·1 heads land on the check result without a review and that tier 2 heads need an independent review · failure: none — a document read is no step that can fail.

## Acceptance

- AC-1 (REQ-1): a READY note written by `card submit` states `audit-tier: <tier>` within its first ten lines and the checks of the landing route read the same tier · verify: `cargo test --locked --offline --test card card_submit_cli`
- AC-2 (REQ-2, REQ-3, REQ-4): `card land-queue` lands a verdict-less tier 0·1 head with a passing card-set check result and a clean scan, leaves a head with a weakened test or no check result as an exception, and leaves a tier 2 head with no independent PASS as an exception · verify: `cargo test --locked --offline --test card card_land_queue_cli`
- AC-3 (REQ-5, REQ-6): `card review` assigns no reviewer to a head that states tier 0 or 1 and changes no floor path, and still assigns one to a tier 2 head and to a head with no stated tier · verify: `cargo test --locked --offline --test card card_auditor_candidates_cli`
- AC-4 (REQ-7): CLAUDE.md flow 6·7 and leader rules, the leader workflow and the landing-release flow carry the sentence of the Docs section, and every other gate sentence of those files is unchanged · verify: `git diff --check` and a read of the diff of those four files against the tip

## Scope

- write: `src/card/land/queue.rs`, `src/card/land/batch.rs`, `src/card/work.rs`, `src/card/submit.rs`, `tests/card/card_land_queue_cli.rs`, `tests/card/card_submit_cli.rs`, `tests/card/card_auditor_candidates_cli.rs`, `CLAUDE.md`, `skills/moai/workflows/leader.md`, `skills/moai/references/flows/landing-release.md`, `.moai/specs/SPEC-20261212-low-tier-auto-landing/spec.md`
- read-only: `src/card/land/receipt.rs`, `src/card/land/check.rs`, `src/card/auditor_candidates.rs`, `.moai/specs/SPEC-20261207-lean-checks-auto-landing/spec.md`
- forbidden: any weakening of a gate, of the tier 2 review or of the SPEC approval rule

## Plan

1. Write the tests of AC-1 to AC-3 first and see them fail (RED).
2. `card submit` writes the `audit-tier:` line; `card review` skips the assignment below tier 2; the queue tests pin the landing route.
3. Edit CLAUDE.md flow 6·7 and leader rules, the leader workflow and the landing-release flow.
4. `cargo fmt --all`, then `check affected --card`.

## Risks

- The queue code already admits a head that stands on a READY note and a card-set check result; the tests pin it, and the remaining gap is the note `card submit` writes.
- A head that states no tier is treated as tier 2 by the route and keeps its reviewer, so a lane that forgets the line is reviewed, never landed without one.

## Interview

- none: 결정 244와 승인된 SPEC-20261207의 요구(REQ-8 land-queue, REQ-11 체크 결과 경로)를 그대로 따르고, CLAUDE.md 문장만 이 SPEC의 범위에 새로 넣었어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `card review` skips the assignment only for a head the receipt route lands (stated tier 0·1 and no floor path), not for every head without a floor path | a head that states tier 2 or no tier has no landing route without a review, so it must keep a reviewer | assign at every tier again |
| D-2 | `card submit` writes `audit-tier:` beside `tier:` and the receipt route is not taught to read `tier:` | the route reads the one marker every audit reader already reads (`gate::parse_body_tier`); a second marker would split the readers | drop the line |

## Result

- AC-1 met · `card submit`이 쓰는 READY 노트에 `tier:` 줄 바로 뒤에 `audit-tier: <tier>` 줄이 생겨서(5번째 줄) 체크 결과 경로가 그 노트를 읽어요. `cargo test --locked --offline --test card card_submit_cli` 26개 통과, 그 줄을 지우면 2개(`a_passing_receipt_writes_the_ready_note…`, `a_tier_two_head_needs_the_guard_mutant_lines…`)가 exit 101로 실패해요.
- AC-2 met · `card land-queue`는 코드 변경 없이 이미 판정 없는 tier 0·1 head를 받고 있었고, 새 테스트 `only_a_low_tier_head_with_a_check_result_lands_without_a_verdict`가 tier 2를 밝힌 head, 바닥 경로(`src/gate.rs`)를 바꾼 head, 체크 결과가 없는 head를 예외로 남기고 나머지 둘을 랜딩하는 것을 고정해요. 체크 결과 경로의 tier 2 판정(`receipt.rs`)을 잠시 `>= 3`으로 바꾸면 그 테스트가 실패해요(exit 101).
- AC-3 met · `card review`는 `lands_on_check_result`(`src/card/work.rs`)가 참이면 리뷰어를 배정하지 않고 `auditor.reason: below_tier_2`를 답해요(노트가 tier 0·1을 밝히고 바닥 경로 판정이 2 미만일 때만). 새 테스트 둘이 tier 0·1은 배정 없음, tier 2는 배정, tier 0을 밝힌 `CLAUDE.md` 변경은 배정을 고정해요. 함수를 항상 거짓으로 바꾸면 첫 테스트가, 바닥 판정을 무시하면 둘째 테스트가 exit 101로 실패해요. `--test card -- card_land_queue_cli card_submit_cli card_auditor_candidates_cli` 58개 통과.
- AC-4 met · CLAUDE.md 흐름 6·7과 리더 규칙, `skills/moai/workflows/leader.md` 5단계, `skills/moai/references/flows/landing-release.md`에 "리더는 매 라운드 land-queue로 랜딩하고 tier 0·1은 체크 결과로 리뷰 없이, tier 2는 독립 리뷰로"를 넣었어요. 다른 게이트 문장은 그대로예요.
- 남은 일: 카드 세트 `check affected --card` 결과는 READY 노트에 있어요. Windows·Linux 실행은 not_run이에요.
