---
id: SPEC-20261217-prop-reservation-cases
title: "prop_reservation 인터리브 케이스 수 350으로 조정: Windows 랜드 게이트 480초 상한 안으로(결정 340)"
status: draft
revision: 2
created: 2026-12-17
approval: {by: user, at: 2026-12-16, basis: "승인 (Recommended) — 리더 채팅의 질문(2026-12-17, C-1125 SPEC 2판 승인 질문)에서 사용자가 고른 답. property 테스트 케이스 1000에서 350으로, 불변식 검사·시드 재현·시간 상한은 그대로(사용자 결정 340).", digest: "sha256:194b8f3a8e23313ce5d7f01007e73bc5fe69fc472398878d1a426888cf669d9e"}
---

# prop_reservation 인터리브 케이스 수 350으로 조정: Windows 랜드 게이트 480초 상한 안으로(결정 340)

## Intent

배치 랜딩의 GitHub 랜드 게이트(2026-12-17 04:47 KST)에서 Windows 검사 다리가 `moai::prop_reservation random_interleavings_keep_the_two_invariants` 하나로 빨강이었어요: 1000케이스가 507.5초로 벽시계 상한 480초를 5.7% 넘었어요(run 49880533670). 같은 1000케이스의 앞선 Windows 실측은 425.4초여서 두 관측이 19% 떨어져 있고, 이 간극이 케이스 수 산정의 근거예요. 사용자 결정 340(2026-12-14 03:18 KST, later.md의 해당 줄)이 방향을 정했어요: 지키는 성질(불변식 검사)은 그대로 두고 반복 횟수만 조절하고, 상한은 올리지 않는다. 이 종류의 변경은 테스트를 약하게 하는 변경이라 티어 2로, 이 SPEC의 승인이 랜딩의 조건이에요(리더 정정 2026-12-17 05:19 KST, 노트 15567).

## Docs

이 변경 뒤 흐름 사용자가 알아둘 것은 두 가지예요. 첫째, 예약 상태 기계의 property 테스트는 유닉스에서 케이스당 몇 밀리초 수준으로 더 빨리 끝나요(이 Mac 실측 5.29초 → 2.01초). 둘째, 시드 재현 인덱스가 350 미만이어야 해요: 실패 메시지가 알려 주는 `PROP_SEED=<seed> PROP_ONLY=<i>` 재현은 그대로이고, 350 이상 인덱스는 "runs 350 cases"를 밝히며 거절돼요. 불변식 검사와 거절 문구의 형식은 바뀌지 않았어요.

## Non-goals

- 시간 상한과 예산 사다리를 고치지 않아요: `WINDOWS_HANG_FACTOR` 16.0(상한 480초), `WINDOWS_BUDGET_FACTOR` 16.0, 유닉스 사다리(상한 240초)는 그대로예요. 상한을 올리는 방법은 결정 340이 막았어요.
- 다른 property 테스트(`prop_scope_paths`·`prop_headver`)의 케이스 수와 공용 상수 `MIN_CASES`를 바꾸지 않아요. `tests/common/prop.rs`는 이번 변경에서 0 변경이에요.
- 불변식 검사(`assert_invariants`)와 시드 재현 경로(`PROP_SEED`·`PROP_ONLY`)를 바꾸지 않아요.
- 이 Mac에서 Windows 실측 환경을 만들지 않아요. Windows 시간은 랜딩 게이트의 GitHub 로그에서 읽어요.

## Requirements

- REQ-1: The `random_interleavings_keep_the_two_invariants` property of `tests/prop_reservation.rs` shall run 350 generated cases (`INTERLEAVE_CASES`).
- REQ-2: The property shall keep its per-case invariant checks and its `PROP_SEED`·`PROP_ONLY` replay path unchanged.
- REQ-3: The property's post-run coverage floors shall hold the same fractions of the case count that the first 1000-case run calibrated (reserve 1/2, renew·release·review·review_checks 1/20, handoff 1/50, live_pairs 1/10, overlap_pairs 1/50, reopen·reclaim 1/200, aged 1/2).
- REQ-4: The wall-time ladders of `tests/common/prop.rs` shall stay unchanged: the 480 s Windows hang ceiling and budget factor, the 240 s unix hang ceiling, and the shared `MIN_CASES` of the other suites.
- REQ-5 (REQ-1, REQ-2): IF a replay asks for a case index at or beyond 350 (`PROP_ONLY` ≥ 350), THEN the run shall refuse before running a case, naming the property, the index, the case count and the seed.
- REQ-6 (REQ-4): IF the land gate's Windows log shows this property at or above half its ceiling (240 s), THEN the landing shall be held.
- REQ-7 (REQ-6): IF the landing of this property is held at the half-ceiling bound, THEN a follow-up card shall lower the case count again from the measured rate — never by raising the ceiling.

## Acceptance

- AC-1 (REQ-1): 케이스 수가 350이에요 · verify: `cargo test --locked --offline --test prop_reservation`
- AC-2 (REQ-2): 불변식 검사와 `PROP_SEED`·`PROP_ONLY` 재현 경로는 그대로예요 · verify: `cargo test --locked --offline --test prop_reservation`
- AC-3 (REQ-3): 하한이 케이스 수 비례예요(350 → 175, 17, 17, 17, 1, 7, 1, 175, 17, 35, 7) · verify: `cargo test --locked --offline --test prop_reservation`
- AC-4 (REQ-4): 상한·예산 사다리와 `MIN_CASES`가 그대로예요 · verify: `cargo test --locked --offline --test prop_reservation the_windows_ladder_holds_the_measured_windows_run`
- AC-5 (REQ-5): 350 이상 재현 인덱스가 케이스 수를 밝히며 거절돼요 · verify: `cargo test --locked --offline --test prop_reservation a_replay_index_beyond_the_cases_is_refused`
- AC-6 (REQ-6, REQ-7): 랜딩 게이트의 Windows 로그에서 이 테스트가 240초 안에 끝나고, 넘으면 랜딩이 보류돼요 · verify: 랜딩 게이트 Windows 로그(리더 확인 — 로컬에서 Windows 실측은 불가)

## Scope

- write: `.moai/specs/SPEC-20261217-prop-reservation-cases/spec.md`, `tests/prop_reservation.rs`
- read-only: `tests/common/prop.rs`, `tests/prop_scope_paths.rs`, `tests/prop_headver.rs`
- forbidden: `tests/common/prop.rs`의 상수 변경(상한·예산·`MIN_CASES`), `src/**`, 다른 property 테스트의 케이스 수

## Plan

1. 이 Mac에서 현재 1000케이스의 벽시계·CPU 시간을 잰다(`/usr/bin/time -p`, heavy slot 안).
2. Windows 로그 비율(507.5초/1000 = 0.5075초/케이스, 앞선 실측 0.4254초)을 적용해 절반 상한(240초) 안에 여유를 두고 케이스 수를 정한다.
3. `INTERLEAVE_CASES` 지역 상수와 케이스 수 비례 하한으로 구현한다(공용 파일은 0 변경).
4. 같은 명령으로 재측정하고 `PROP_SEED`·`PROP_ONLY` 재현(경계 포함)을 확인한다.
5. 커밋 후 GitHub 카드 체크(`moai card ci-check`)로 수신증을 받고, READY 노트를 최종 head로 다시 쓴다.
6. 사용자 승인(digest) 대기 → 승인 뒤 SPEC을 카드에 연결하고 저자가 아닌 레인의 독립 전체 리뷰 → 랜딩, 기준 3은 랜딩 게이트의 Windows 로그로 확인.

## Risks

- Windows 게이트 러너의 변동(두 관측이 19% 차이)으로 350케이스가 240초를 넘을 수 있어요. 관측되면 기준 3(AC-6)에서 잡히고 REQ-7의 길로 케이스 수를 다시 내려요 — 상한은 움직이지 않아요.
- 케이스 수 축소로 1000케이스에서만 걸리던 희귀 인터리빙이 검사 밖으로 나갈 수 있어요. 결정 340이 감수한 절충이고, 시드 고정과 `PROP_ONLY` 재현으로 재현 가능성은 그대로 남겨요.
- SPEC이 구현 뒤에 쓰였어요(티어 2 정정의 결과). 승인 전에 구현이 랜딩되지 않도록 랜딩 게이트가 이 SPEC의 승인 digest를 조건으로 요구해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 케이스 수 350 | 결정 340의 방향 + 측정: 최악 관측 비율 0.5075초/케이스에서 177.6초 = 절반 상한의 74%(여유 26%, 두 Windows 관측의 19% 차이보다 큼). 400은 여유 15%로 기각. 이 Mac 측정(1000케이스 real 5.83초/CPU 3.96초, 350케이스 2.49초/1.74초)은 비율의 상식 점검 | 400·450으로 올리거나 300으로 더 내려요 |
| D-2 | 커버리지 하한을 케이스 수 비례로 | 첫 1000케이스 런이 정한 비율을 유지해 약화를 케이스 수 축소로만 한정(하한의 설계 의미 보존) | 고정 하한으로 되돌려요 |
| D-3 | 상한·예산 사다리와 `MIN_CASES`는 그대로 | 결정 340: "상한을 올리는 방법은 범위 밖" | — |

## Result

2026-12-17 구현·측정 완료. 커밋 `3c5ca31fbaa2c5a37f61ed32e3ea93149dcb6d5d`(base `980e9b1808ca69db7e121e24593c5a7cd662af64`): 이 Mac 1000케이스 real 5.83초/CPU 3.96초 → 350케이스 real 2.49초/CPU 1.74초, PASS. 재현 확인: `PROP_ONLY=349` 1케이스 PASS, `PROP_ONLY=350`은 "runs 350 cases (seed 12345)"로 거절. 카드 체크 run 49893127832 PASS(runner=actions-linux, 위 head). Windows 실측은 not_run — 랜딩 게이트의 Windows 로그에서 AC-6으로 확인해요. SPEC 커밋 head에서의 재검증은 승인 노트와 함께 적어요.
