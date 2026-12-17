---
id: SPEC-20261216-landing-ledger-rules
title: "랜딩·장부 규칙 정리: 닫힌 카드는 계획에서 빼고, 같은 실패 묶음은 환경 실패로 멈추고, 수신증 없는 낮은 티어에 리뷰어를 자동 배정해요"
status: approved
revision: 1
approval: {by: user, at: 2026-12-16, basis: "모두 승인 — 리더 채팅에서 2026-12-17 00:03~00:05 KST 사이에 접수한 세 SPEC(C-1060·C-1083·C-1061) 묶음 답변. C-1061은 초안의 Decisions 세 항목 그대로 승인으로 읽음", digest: "sha256:776a14a1c2d52092629208cb3f5657053e4bb303d6d8ea231fc496db7daabbe1"}
created: 2026-12-16
branch: spec/landing-ledger-rules-20261216
---

# 랜딩·장부 규칙 정리

## Intent

later.md 정리(결정 298·301, 백업 줄 42·102·222·261·262·284)가 같은 클래스의 반복 비용 여섯을 남겼어요.

1. (222) 2026-12-09부터 `card orchestrate plan`이 hold·folded 카드를 작업으로 보여줘요 — hold 상태 카드의 옛 READY 노트가 `audit` 액션이 되고, PASS 판정이 있으면 `land_queue`에 `moai card land …` 명령줄까지 출력돼요(mo.ai.kr의 folded 카드도 같았어요).
2. (261) 2026-12-12 배치 115가 환경 실패(임시 폴더 워크트리 때문에 일부러 실패한 130개 테스트)를 head 실패로 보고 네 head를 모두 떨어뜨리느라 3시간을 썼어요. triage의 `check_environment`는 기계 문구(디스크)만 알아보고 "모든 head가 같은 실패"는 다른 코드로만 멈춰요.
3. (262) land-queue가 수신증이 없거나 테스트를 약화한 tier 0·1 head를 보류하지만, `card review`의 자동 단계는 그런 head를 `below_tier_2`로 조용히 넘어가 리뷰어를 배정하지 않아요 — 리더가 매번 `card assign`을 손으로 해요.
4. (284) `base_failures`의 `failing_tests`가 `TRY n FAIL` 줄을 읽지 않아 재시만 있는 로그에서 실패 테스트 이름을 못 읽고 "no failing test is named"으로 오진해요. `ci_check_os`도 TRY 줄이 없어 요약과 실패 목록이 어긋나 UNKNOWN으로 떨어져요.
5. (102) `card finish`가 열린 HOLD이 있어도 카드를 닫아요(HOLD 검사는 take에만 있어요). `card land`의 사전 검사도 같아요.
6. (42) `result_missing` 규칙은 `moai bundle check`에만 있고 `card submit`·`card land`는 승인 SPEC의 Result AC 줄을 읽지 않아 줄이 빠진 SPEC이 그대로 랜딩돼요.

## Docs

계획을 읽는 리더와 lane에게: hold·folded 카드가 계획의 작업 목록에서 사라지고(구조화 HOLD의 `blocked` 표시는 유지), 모든 head가 혼자서 같은 실패를 내면 배치가 head를 떨어뜨리지 않고 환경 실패로 멈춰요, 수신증 없는 낮은 티어 head에 리뷰어가 자동 붙어요, 재시도 로그에서 실패 테스트 이름이 읽혀요, HOLD이 걸린 카드는 finish·land가 거절해요, Result 줄이 빠진 승인 SPEC은 submit·land가 거절해요.

## Interview

- none: 초안을 쓸 때까지 사용자에게 물은 것은 없어요. 근거는 결정 298·301과 later-triage part1~3의 해당 행이에요. 설계 선택 두 개는 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- `src/ledger/workflow.rs`(finish_plan)과 `src/ledger/close.rs`의 쓰기: 둘 다 tier 2 바닥 경로라 이 카드가 예약할 수 없어요(card scope 확장 규정). REQ-5는 명령 계층으로 같은 효과를 냐요. `card done`의 HOLD 검사는 이 카드 밖이에요.
- 파서 5종의 테스트 이름 슬라이싱 통일과 nextest가 공백 포함 이름을 따옴표로 감싸는지의 확인(미검증) — 현 행동을 유지해요.
- REQ-11·REQ-12(SPEC-20261214-land-gate-precompile)의 코드·테스트 변경: 승인된 계약을 그대로 유지해요.
- health의 `landed_open`, `orchestrate` 표시 형식 변경, `.github/` 워크플로.

## Risks

- REQ-1이 legacy hold(C-752) 카드도 계획에서 빼므로, 그 카드의 옛 READY 노트가 남은 head는 리더가 `card list`나 `card show`로 직접 봐야 해요 — 계획이 조용해지는 것이 버그로 읽힐 위험이에요.
- REQ-3의 자동 배정은 READY 노트를 읽는 두 경로(receipt route와 자동 배정의 ready_range)가 같은 head를 가리킬 때만 돌아요. 두 경로가 어긋나면 배정이 없고 오늘과 같아서, 이 카드는 아무것도 나빠지지 않지만 문제도 완전히 사라지진 않아요.
- REQ-6이 submit의 빠른 게이트 앞에 SPEC 파일 읽기(HEAD의 git show)를 더해 tier 2가 아닌 카드의 submit도 SPEC을 열어요. 링크된 SPEC이 있는 카드만이라 비용은 한 번의 파일 읽기예요.

## Requirements

- REQ-1: When `card orchestrate plan` builds `actions`, `attention` and `land_queue`, it shall exclude a card whose state is `hold`, or whose structured HOLD is in force, from every `audit` action, every `land_queue` and `superseded` entry, and the attention items derived from them (`audit_unassigned` and the health signals reading `land_queue`) · failure: none — the plan reads; the `blocked` action with reason `hold` keeps a structured HOLD visible, and a state-`hold` card's stale inbox note leaves `attention` too.
- REQ-2: When the batch triage finds that every head whose solo probe failed holds the same non-empty failure set, and the join's failing tests hold more than that set, the batch shall stop with the code `check_environment`, naming the shared tests, and drop no head · failure: none — nothing runs past the stop, so nothing can fail; the case where the shared set exhausts the join's failures keeps REQ-12 of SPEC-20261214-land-gate-precompile (`check_failed_everywhere`).
- REQ-3: When the review path judges a card whose newest READY head states tier 0 or 1 with a floor below 2, it shall treat the head as landing on its check result only when the head's newest card-set receipt routes it to land (receipt present and the weakened-test scan clean); a held route (receipt missing, scan unreadable, or a weakened test) makes the path auto-assign a reviewer through the existing automatic assignment · failure: none — when the READY-note readers disagree on the head, the path assigns nothing and names the disagreement in its answer, as today.
- REQ-4: A nextest failure reader shall count a `TRY <n> FAIL` line as the failure of the test it names, unless the same test later reports `TRY <n> PASS` or `FLAKY` in the same log — in `src/card/base_failures.rs::failing_tests` and in `src/card/ci_check_os.rs::parse_block` alike — keeping the recap dedup and the existing status words · failure: none — a reader of logs; a wrong name breaks a diagnosis, never a passing gate.
- REQ-5: When `card finish` or `card land` (direct, batch preflight, or `--preflight`) runs on a card whose structured HOLD is in force, it shall refuse before any write, naming the HOLD's category and reason and the `card unhold` lift · failure: none — nothing is written; the check lives in one command-layer helper (src/card/finish.rs) that src/card/land.rs calls on its preflight path, and `src/ledger/` is not written.
- REQ-6: When `card submit` or `card land` runs for a card linked to a SPEC (any tier), it shall refuse when that SPEC's `## Result` lacks an `AC-<n>` line for some acceptance criterion (the `result_missing` rule of `moai bundle check`), naming the SPEC id and the missing AC ids · failure: none — submit refuses before its fast gates and land refuses at its preflight, so no check starts and no branch moves; a card with no SPEC link is not touched.

## Acceptance

- AC-1 (REQ-1): hold·folded·구조화 HOLD 카드가 계획의 audit 액션과 land_queue·superseded에서 사라지고, 구조화 HOLD의 blocked(reason hold)와 전체 액션의 나머지는 그대로예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(plan_hold_) or test(plan_folded_)'`
- AC-2 (REQ-2): 모든 head가 혼자서 같은 실패 집합을 내고 join에 잔여 실패가 남으면 배치가 아무도 떨어뜨리지 않고 `check_environment`로 멈춰요. 잔여 실패 없이 전부 채우면 `check_failed_everywhere`로 멈춰요(기존 테스트 유지) · verify: `cargo nextest run --locked --offline --test card -E 'test(land_same_solo_) or test(land_shared_failure_)'`
- AC-3 (REQ-3): 수신증이 없거나 약화된 tier 0·1 head에 `card review`가 리뷰어를 자동 배정하고(by auto, 이벤트 한 줄), 수신증이 있고 검사가 깨끗한 head는 오늘처럼 리뷰어 없이 랜딩돼요 · verify: `cargo nextest run --locked --offline --test card -E 'test(review_receipt_held_) or test(review_receipt_clean_)'`
- AC-4 (REQ-4): TRY만 있는 로그에서 실패 테스트 이름이 읽히고(재시도에서 PASS한 이름은 빠지고), 요약과 목록이 맞아 `ci_check_os`가 UNKNOWN으로 떨어지지 않아요 · verify: `cargo nextest run -E 'test(try_line_) or test(try_fail_)'`
- AC-5 (REQ-5): HOLD이 걸린 카드의 finish와 land(직접·사전 검사)가 쓰기 전에 거절하고 문구에 category·reason·unhold 명령이 나와요 · verify: `cargo nextest run --locked --offline --test card -E 'test(hold_finish_) or test(hold_land_)'`
- AC-6 (REQ-6): Result AC 줄이 빠진 승인 SPEC의 카드는 submit과 land가 거절하고 SPEC id와 빠진 AC id를 이름 대고, 줄이 채워지면 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(result_line_)'`
- AC-7: 위 여섯의 테스트와 기존 인접 테스트(orchestrate, 배치 triage, auditor candidates, finish, submit·land SPEC)가 카드 체크에서 함께 통과해요 · verify: `moai card ci-check C-1061 --generation <g>`

## Scope

- write: `.moai/specs/SPEC-20261216-landing-ledger-rules/spec.md`
- write: `src/card/orchestrate.rs`, `src/card/land/batch/triage.rs`, `src/card/work.rs`, `src/card/base_failures.rs`, `src/card/ci_check_os.rs`, `src/card/finish.rs`, `src/card/land.rs`, `src/card/submit.rs`
- write: `tests/card/orchestrate_cli.rs`, `tests/card/orchestrate_health.rs`, `tests/card/card_land_batch_cli.rs`, `tests/card/card_auditor_candidates_cli.rs`, `tests/card/card_hold_gate_cli.rs`, `tests/card/card_submit_cli.rs`, `tests/card/card_land_cli.rs` (새 모듈 파일 없음 — 필요하면 위 파일 안에서)
- read-only: `src/card/auditor_candidates.rs`, `src/card/land/batch.rs`, `src/card/land/check.rs`, `src/card/land/queue.rs`, `src/card/land/receipt.rs`, `src/card/roles.rs`, `src/ledger/workflow.rs`, `src/ledger/close.rs`, `src/bundle.rs`, `src/spec_doc.rs`, `src/ops/card.rs`
- forbidden: 게이트·검사 단계의 축소, `src/ledger/`와 `src/ops/card.rs`의 쓰기, `CLAUDE.md`, `.moai/project.yaml`, `.github/`, Docker

## Plan

1. RED: 여섯 항목의 테스트를 먼저 쓰고 실패를 기록해요 — `plan_hold_`·`plan_folded_`(orchestrate_cli), `land_same_solo_`(card_land_batch_cli), `review_receipt_held_`·`review_receipt_clean_`(card_auditor_candidates_cli), `try_line_`·`try_fail_`(base_failures·ci_check_os 단위 테스트), `hold_finish_`·`hold_land_`(card_hold_gate_cli), `result_line_`(card_submit_cli·card_land_cli).
2. REQ-1: orchestrate.rs의 ready_heads 질의와 land_queue·attention 조립에 상태 hold·구조화 HOLD 제외를 더해요.
3. REQ-2: triage.rs의 solo 수집 뒤 같은 실패 집합·잔여 실패 판별로 `check_environment` 멈춤을 더해요.
4. REQ-3: work.rs의 review 경로가 수신증 route를 읽게 하고, Held면 기존 자동 배정을 부르게 해요.
5. REQ-4: base_failures.rs와 ci_check_os.rs에 `TRY <n> ` 접두사 제거와 PASS·FLAKY 제외를 더해요.
6. REQ-5: finish.rs에 HOLD 검사 헬퍼를 만들고 land.rs 사전 검사 경로가 부르게 해요.
7. REQ-6: submit.rs와 land.rs에 Result AC 줄 검사를 더해요.
8. 각 항목 끝에 WIP 커밋, 전체 GREEN 뒤 카드 체크(`card ci-check`)와 READY.

## Decisions

- REQ-1의 제외 술어는 `state = 'hold'` 전부( folded·withdrawn·legacy hold 포함)에 구조화 HOLD을 더한 값이에요. legacy hold(C-752)도 계획에서 사라지는 대가로, `card list`의 open 정의(OPEN_CARD_WHERE)는 그대로라 통계·목록에선 보여요. 대안(OPEN_CARD_WHERE로 legacy hold를 계획에 남김)은 계획이 작업을 제안하는 자리에서 held 카드를 다시 보여주는 문제를 남겨 기각했어요.
- REQ-2는 잔여 실패가 있을 때만 `check_environment`로 멈춰요. 공유 실패가 join 실패를 전부 채우는 경우는 REQ-12의 `check_failed_everywhere`가 이미 아무도 떨어뜨리지 않고 멈추므로, 승인된 SPEC-20261214-land-gate-precompile의 코드와 테스트 계약을 바꾸지 않으려는 선택이에요.
- REQ-5의 검사 자리는 명령 계층(finish.rs 헬퍼 + land.rs 호출)이에요. 자연 자리인 `finish_plan`(src/ledger/workflow.rs)은 tier 2 바닥 경로라 이 카드가 예약·확장할 수 없고(card scope 규정), 두 검사가 드리프트하는 위험은 한 헬퍼를 두 경로가 부르는 것으로 막아요.

## Result

- AC-1 (REQ-1): met · tests plan_hold_a_held_state_card_leaves_audits_and_land_queue, plan_hold_structured_keeps_its_blocked_action_and_leaves_the_queue, plan_folded_a_folded_card_leaves_the_queue_and_its_stale_note_leaves_attention RED(274a8e23c2)→GREEN(010fc6d7b9); orchestrate.rs held_cards bulk load excludes state hold + structured HOLD from audits, land_queue/superseded and attention inbox notes, blocked(reason hold) kept; full card suite 2396 passed with only sibling-REQ reds failing
- AC-2 (REQ-2): met · test land_same_solo_residue_stops_as_check_environment RED(274a8e23c2)→GREEN(adb364fc21); triage.rs early return fires on identical non-empty solo sets with join residue, names the shared tests, drops nobody; land_shared_failure_every_head_failing_the_same_test_drops_nobody and land_shared_failure_only_the_test_of_one_head_drops_that_head stay green (check_failed_everywhere contract unchanged); guard proof: removing the block turns the test red (exit 100); SPEC AC-2 verify command exit 0 (3/3)
- AC-3 (REQ-3): met · tests review_receipt_held_a_tier_0_head_without_a_receipt_gets_a_reviewer RED(274a8e23c2)→GREEN(1372c3a255), review_receipt_clean_… stays green; work.rs review path consults land::receipt::route — Held routes auto-assign, clean receipts keep below_tier_2, head disagreement assigns nothing and names both heads; pre-existing a_head_that_lands_on_its_check_result… updated to the receipt-bearing fixture the REQ-3 contract implies (assertions unchanged); auditor area 137/137 green
- AC-4 (REQ-4): met · tests try_fail_line_names_the_test_that_failed_every_attempt and try_line_only_log_reads_the_test_that_failed_every_attempt RED(274a8e23c2)→GREEN(4bd5ec20ac), try_fail_line_after_a_flaky_or_pass_is_no_failure green; base_failures::failing_tests and ci_check_os::parse_block strip `TRY <n> `, exclude `TRY <n> PASS`/`FLAKY`, keep recap dedup; card_ci_check NEXTEST_LOG fixture aligned to the measured nextest 0.9.152 shape (assertions untouched); parser neighbors 31/31 green; SPEC AC-4 verify command exit 0 (3/3)
- AC-5 (REQ-5): met · tests hold_finish_refuses_a_held_card_and_writes_nothing and hold_land_refuses_a_held_card_and_nothing_moves RED(274a8e23c2)→GREEN(9eeff60b79); command-layer helper in finish.rs called from land_inner covers plain land, batch preflight and --preflight; refusal names category, reason and the `card unhold` lift; nothing written or moved
- AC-6 (REQ-6): met · tests result_line_missing_refuses_submit, result_line_missing_refuses_land RED(274a8e23c2)→GREEN(9eeff60b79), result_line_present_passes_submit stays green; submit reads the linked SPEC before its fast gates, land beside done_refusal_at_tip; refusals name the SPEC id and missing AC ids (result_missing); landing suite 225/225 green; clippy finding (question_mark) and two state-folder literal findings fixed at verify (fae7efd3ee, 4326f078ad)
- AC-7: met · card check via moai card ci-check generation 1: Actions run 49884779951, runner=actions-linux result=PASS, targets=321 selection=card card_deferred=audit-floor, receipt target/check-affected-4326f078ad78/summary.txt at head 4326f078ad78 (first attempt run 49883434806 FAIL on test_tables state-folder literals, fixed at 4326f078ad)
