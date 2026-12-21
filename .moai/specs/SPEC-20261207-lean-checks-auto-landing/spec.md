---
id: SPEC-20261207-lean-checks-auto-landing
title: "카드 체크는 고친 범위만, 랜딩 큐는 명령이 스스로, 리뷰는 위험한 경로에만"
status: approved
revision: 1
created: 2026-12-07
branch: spec/lean-checks-auto-landing-20261207
approval: {by: user, at: 2026-12-07, basis: "카드 노트 13483(USER-DECISION, 리더 채팅의 선택 질문)과 결정 로그 63의 2026-12-07 23:13 KST 줄: 사용자가 승인을 골랐고 D-2, D-4, D-6도 SPEC 그대로예요. 승인 대상 digest는 리더가 head 5fa39b0686의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 읽어 확인하고 옮겨 적었어요.", digest: "sha256:871ea65900ecb24ea241795fbba222ebe001d92c6f37d5f791758e86ceb39774"}
---

# 카드 체크는 고친 범위만, 랜딩 큐는 명령이 스스로, 리뷰는 위험한 경로에만

## Intent

최근 3일의 흐름을 리더가 장부와 체크 기록으로 쟀어요(2026-12-07 21:49 KST, 결정 로그 60에 적힌 근거).

- 랜딩된 카드 96장의 take부터 랜딩까지 중앙값이 938분이고, 리뷰 PASS가 기록된 뒤 랜딩까지가 135분이에요.
- 리뷰 판정은 PASS 113, FAIL 2예요. 거의 모든 리뷰가 통과로 끝나는데 모든 카드가 리뷰와 랜딩을 기다려요.
- 도움말 문구를 고친 카드의 체크가 테스트 5,090개, 22분이 들었어요. 랜딩 체크의 테스트 단계는 14~26분이에요.
- 카드 하나가 READY를 평균 1.49번 올려요. 체크가 길수록 고친 뒤 다시 돌리는 값이 커져요.

사용자가 2026-12-07 21:58 KST에 "제안대로 모두 진행"을 골랐어요(결정 로그 60). 이 SPEC이 그 세 가지를 한 장에 담아요.

1. 카드 체크는 `git diff --check`, fmt, clippy, 고친 모듈의 테스트만 돌려요. 넓은 세트는 묶음 랜딩에서만 돌아요.
2. 랜딩 큐를 명령이 만들어요. PASS(또는 tier 0~1의 READY)가 기록된 카드를 명령이 2~4장씩 묶어 랜딩하고, 리더는 예외만 봐요.
3. tier 0~1은 리뷰 없이 묶음 체크만으로 랜딩하고, tier 2 바닥은 삭제·권한·HOME 쓰기·릴리스의 경로로 좁혀요.

NeXT에 들어가기 전의 넓은 체크는 그대로예요. 이 SPEC은 그 체크를 더 이른 단계에서 되풀이하지 않게 할 뿐이에요.

## Docs

- `moai check affected --card`: 카드 세트(범위가 바꾸거나 이름 붙인 테스트와 고친 모듈의 테스트)만 돌려요. 의존성, 빌드 설정, 공통 설정, 레저 저장소, 권한 코드, 바닥 경로처럼 테스트를 좁힐 수 없는 경로가 있어도 전체 세트로 바꾸지 않고, 요약 줄에 "랜딩에서 넓은 체크로 미룸"과 이유를 적어요.
- `moai card land-batch`: 마지막 합친 커밋에 넓은 체크를 한 번 돌리는 동작은 그대로예요.
- `moai card land-queue`(새 명령): 리더 세션이 한 번 돌리면 `review` 상태 카드 중 랜딩 조건을 갖춘 head를 2~4장씩 묶어 배치 랜딩으로 보내고, 조건을 못 갖춘 카드는 이유와 함께 예외로 보여 줘요. `--preflight`는 아무것도 쓰지 않고 무엇이 랜딩될지만 보여 줘요.
- tier: 변경 경로로 코드가 계산하고 레인의 말로 낮출 수 없어요. tier 0~1은 레인의 카드 체크가 통과한 head면 다른 세션의 verdict 없이 랜딩해요. tier 2는 지금처럼 독립 PASS가 있어야 해요.
- tier 2 바닥 목록(`gate::TIER2_PREFIXES`, `skills/moai/references/audit.md`의 같은 글)은 삭제·이동, 권한과 비밀, HOME과 상태 쓰기, 릴리스와 설치, 그리고 다른 tier를 가르는 게이트와 리뷰 규칙의 경로만 담아요. 문구·화면처럼 쓰지 않는 파일은 정확한 경로로 바깥에 둬요.
- 읽은 자료(2026-12-07): `src/check_affected.rs`(`wide_class`, `select_card`, `NARROWED_FLOOR`), `src/gate.rs`(`TIER2_PREFIXES`, `tier_of`, `registry_only_grew`), `src/card/land.rs`, `src/card/land/batch.rs`, `src/flow_measure.rs`, `skills/moai/references/audit.md`, `skills/moai/references/flows/next-flow.md`, `SPEC-20261124-card-select-batch-land`, `SPEC-20261125-check-affected-card-areas`, `SPEC-20261129-batch-lands-specless-heads`.

## Non-goals

- 작은 수정 묶기, 테스트 값 낮추기, 리드타임을 한 번에 재는 명령. 이어지는 별도 카드예요.
- NeXT에 들어가기 전의 넓은 체크를 없애거나 줄이는 것, 다섯 랜딩마다의 전체 `cargo test`, 릴리스 절차.
- `CLAUDE.md`의 Flow와 Verify 문장. 그 파일을 쓰기 범위에 이름 붙인 따로의 카드가 이 SPEC 뒤에 맞춰요.
- CI의 `audit-gate`와 `check-guard`가 판정하는 보호 목록(`tools/protected_checks.json`)의 항목. 둘은 같은 목록을 읽으므로 이 항목들은 tier 2로 남아요(`tests/protected_paths_one_list.rs`가 고정해요).
- 사용자 HOME과 실제 NeXT에 대한 실행. 테스트는 임시 저장소와 임시 HOME에서만 돌려요.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `moai check affected --card <base>..<head>` selects what to run, it shall run only `git diff --check`, `cargo fmt --check`, the ledger step, clippy on both targets and the tests of the card set · failure: none — it only narrows a list that is printed before it runs.
- REQ-2: When the range holds a path that the selection cannot narrow (dependencies, build settings, common settings, ledger storage, permission code or a floor path), the card check shall keep the card set and name the deferral and its reason in its summary line instead of choosing the full set · failure: none — the landing check below covers the full set.
- REQ-3: While a batch lands, `moai card land-batch` shall run the wide check once on the last join before any head lands · failure: none — the behaviour is kept as it is and a test pins it.
- REQ-4: When the leader session runs `moai card land-queue`, the command shall pick from the cards in `review` the heads that qualify, group them 2 to 4 at a time and land each group through the batch landing path · failure: none — a run with nothing that qualifies lands nothing and says so.
- REQ-5 (REQ-4): IF a head does not qualify (a tier 2 head without an independent PASS of that exact head, a missing or failed check receipt of that head, a hold on the card, or a head that cannot be joined onto the tip), THEN the queue shall leave it out and print its card, its head and the reason as an exception.
- REQ-6: The queue shall refuse every session that is not the session of a live leader entry, as `moai card land-batch` does.
- REQ-7: The queue shall move the integration branch only through the existing `moai card land` compare-and-swap.
- REQ-8: When `--preflight` is given, the queue shall print what would land and the exceptions and write nothing: no ledger write, no worktree and no process that stays · failure: none — it only reads the ledger and git.
- REQ-9: The tier of a head shall be the higher of the tier its ready note states and the floor of its changed paths, computed by code from the diff against the integration tip.
- REQ-10: The tier 2 floor shall list only the paths of these classes: deletion and move of user files, permissions and secrets, HOME and state writes, release and install, and the gates and review rules that decide the other tiers.
- REQ-11: When a head is tier 0 or 1 and its card-set check receipt passes on that exact head, `moai card land` shall land it without a verdict from a second session · failure: none — a head without a passing receipt is refused by the existing `receipt_missing`.
- REQ-12 (REQ-11): IF a tier 0 or 1 head changes a test that the weakened-test scan reports, or the scan cannot be read, THEN the queue shall hold the head for a review and not land it.

## Acceptance

- AC-1 (REQ-1, REQ-2): `Cargo.toml`이나 바닥 경로가 든 범위에서 `check affected --card --list`가 전체 세트가 아니라 카드 세트를 고르고, 요약 줄에 미룬 이유가 있어요 · verify: `cargo nextest run --locked --offline --lib check_affected::tests::a_wide_path_defers_to_the_landing_and_keeps_the_card_set`
- AC-2 (REQ-3): 배치 랜딩이 마지막 합친 커밋에 넓은 체크를 한 번만 돌리고, 넓은 경로를 가진 head가 든 묶음에서도 그래요 · verify: `cargo nextest run --locked --offline --test card card_land_batch_cli::the_wide_check_runs_once_on_the_last_join_for_a_wide_head`
- AC-3 (REQ-4, REQ-7): 랜딩 조건을 갖춘 head 3장이 한 묶음으로 랜딩되고 카드가 닫히며, 통합 브랜치는 `card land`로만 움직여요 · verify: `cargo nextest run --locked --offline --test card card_land_queue_cli::qualifying_heads_land_as_one_batch_through_card_land`
- AC-4 (REQ-5, REQ-8): PASS가 없는 tier 2 head, 체크 receipt가 없는 head, 보류된 카드는 예외로 이유와 함께 나오고, `--preflight`는 장부와 워크트리에 아무것도 쓰지 않아요 · verify: `cargo nextest run --locked --offline --test card card_land_queue_cli::a_head_that_does_not_qualify_is_an_exception_and_preflight_writes_nothing`
- AC-5 (REQ-6): 리더가 아닌 세션은 거절돼요 · verify: `cargo nextest run --locked --offline --test card card_land_queue_cli::only_the_leader_runs_it`
- AC-6 (REQ-9): 레인이 tier 0이라고 적어도 바닥 경로를 바꾼 head는 tier 2로 판정돼요 · verify: `cargo nextest run --locked --offline --lib gate::tests::a_lane_cannot_state_a_tier_below_the_floor_of_its_paths`
- AC-7 (REQ-10): 바닥 목록이 정한 종류의 경로만 담고(문구·화면 파일은 바깥), 보호 목록의 항목은 모두 tier 2로 남아요 · verify: `cargo nextest run --locked --offline --lib gate::tests::the_floor_holds_only_the_named_classes` 그리고 `cargo nextest run --locked --offline --test protected_paths_one_list`
- AC-8 (REQ-11): tier 0~1 head는 receipt가 통과하면 verdict 없이 랜딩되고, tier 2 head는 PASS가 없으면 `no_pass`로 거절돼요 · verify: `cargo nextest run --locked --offline --test card card_land_cli::a_tier_below_two_lands_on_its_receipt_and_tier_two_needs_a_pass`
- AC-9 (REQ-12): 테스트를 약하게 만든 tier 0~1 head와 스캔을 읽을 수 없는 head는 큐가 랜딩하지 않고 리뷰 대기로 둬요 · verify: `cargo nextest run --locked --offline --test card card_land_queue_cli::a_weakened_test_or_an_unreadable_scan_holds_a_low_tier_head`
- AC-10 (REQ-10): 리뷰 참조와 흐름 참조의 글이 새 동작과 같고 바닥 목록의 글이 코드와 같아요 · verify: `cargo nextest run --locked --offline --test next_flow_skill_scan`
- AC-11 (REQ-1, REQ-4): 적용 뒤 72시간의 측정이 전보다 좋아요: 리뷰 PASS 이후 랜딩까지의 중앙값이 135분보다 짧고, 도움말 문구를 고친 카드의 체크가 22분보다 짧아요. 아니면 되돌리거나 다시 고쳐요 · manual: `moai flow-measure --hours 72`의 `stages.pass_to_landed` 중앙값과 `receipts`, 그리고 카드 하나의 `check affected --card` 요약 줄의 시간을 SPEC Result에 적어요

## Scope

- write: `.moai/specs/SPEC-20261207-lean-checks-auto-landing/spec.md`
- write: `src/check_affected.rs`, `src/gate.rs`, `src/card/land.rs`, `src/card/land/**`, `src/card/mod.rs`, `src/ops/**`(새 `card land-queue` 연결)
- write: `skills/moai/references/audit.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/workflows/**`(이 SPEC의 동작을 말하는 문장만)
- write: `tests/card/**`, `tests/protected_paths_one_list.rs`와 이 SPEC의 AC가 이름 붙인 테스트
- shared: `src/main.rs`, `src/lib.rs`, `tools/repo_scans.json`은 `card line-lease`로 짧게만 써요
- read-only: `src/flow_measure.rs`, `tools/protected_checks.json`, `.github/workflows/**`
- forbidden: `CLAUDE.md`(따로의 카드), `.moai/project.yaml`, 보호 목록 항목의 tier를 낮추는 변경, NeXT에 들어가기 전의 넓은 체크를 줄이는 변경

## Plan

1. 측정 먼저: 지금 값을 `moai flow-measure --hours 72`와 카드 체크 요약 줄로 읽어 SPEC Result에 적어요(AC-11의 "전").
2. 테스트 먼저(기준 위에서 빨강): AC-1~AC-9의 테스트를 모두 써서 빨강을 봐요.
3. `src/check_affected.rs`: 넓은 경로가 있어도 카드 세트를 지키고 미룬 이유를 요약 줄에 적어요(REQ-1, REQ-2). 요약 줄의 키를 읽는 도구(`card ready_receipt`, `flow_measure`)가 새 키를 받는지 읽어서 맞춰요.
4. `src/gate.rs`: 바닥 목록의 인벤토리를 코드에서 만들어요(삭제·이동을 하는 모듈은 `remove_dir_all`·`remove_file`·`rename`을 쓰는 비테스트 코드를 찾아 목록으로, 화면·문구 파일은 `NARROWED_FLOOR`처럼 정확한 경로로). 목록은 READY에 적고 전체 리뷰를 받아요(REQ-9, REQ-10).
5. `src/card/land.rs`: tier 0~1은 체크 receipt가 통과하면 verdict 없이 랜딩하고 tier 2는 `no_pass`를 지켜요(REQ-11). 테스트를 약하게 만든 변경은 큐가 보류해요(REQ-12).
6. `src/card/land/**`와 `src/ops/**`: `card land-queue`를 `confirm_leader`, 기존 배치 슬롯, `--preflight`와 함께 만들어요(REQ-4~REQ-8). 두 큐가 동시에 돌면 기존 heavy 슬롯이 차례를 세워요.
7. 문서: 리뷰 참조와 흐름 참조가 새 동작과 같게 하고 AC-10이 고정해요. `CLAUDE.md`는 이 카드 밖이에요.
8. 체크: `check affected --card`(이 SPEC이 바꾸는 규칙으로 돌아요). READY에 새 거절 테스트마다 `guard-mutant:` 줄을 적어요. 랜딩 뒤 72시간에 AC-11을 재요.

## Risks

- tier 0~1이 다른 세션의 읽기 없이 랜딩해요. 리뷰 판정이 PASS 113, FAIL 2였으니 얻는 것이 크지만, 틀린 동작이 NeXT에 들어갈 길이 열려요. 막는 것은 (1) NeXT에 들어가기 전의 넓은 체크, (2) 레인의 말이 아니라 코드가 계산하는 tier, (3) 약해진 테스트와 읽을 수 없는 스캔의 보류(REQ-13)예요.
- 넓은 경로의 깨짐이 READY가 아니라 랜딩 체크에서 드러나요. 그 head는 묶음에서 빠지고 레인에 돌아가서, 한 번 더 돌 값을 레인이 아니라 랜딩이 치러요.
- 큐가 리더의 눈 없이 랜딩해요. 예외 목록, `--preflight`, 리더 세션만 실행하는 규칙, `card land`로만 브랜치를 움직이는 규칙이 안전장치예요. 백그라운드 프로세스는 만들지 않아요(D-2).
- 바닥 목록을 좁히면서 위험한 파일을 tier 1로 잘못 둘 수 있어요. 목록은 코드에서 만든 인벤토리이고 이 SPEC을 구현하는 카드 자체가 tier 2라 전체 리뷰를 받아요. 보호 목록 항목은 테스트가 tier 2로 고정해요.
- 약해진 테스트 스캔이 로컬 범위에서 돌아가는지는 읽지 않았어요(`not_run`). 돌지 않으면 REQ-13의 "읽을 수 없음"이 보류가 되어 큐가 그 head를 리뷰로 보내요.
- 이 SPEC의 원인 분석과 측정값은 리더의 장부 읽기(2026-12-07 21:49 KST)이고 이 레인이 다시 재지 않았어요(`not_run`). Plan 1이 구현 전에 다시 읽어요.

## Interview

- Q1: 이 방향을 진행할까요? → A: (사용자 결정, 2026-12-07 21:58 KST, 결정 로그 60, "제안대로 모두 진행") 검증은 랜딩에서 한 번, 랜딩 큐 자동화, 위험도별 게이트의 세 가지를 릴리스 직후 첫 작업으로 SPEC 한 장에 묶어 승인받기로 했어요.
- Q2: 세 가지의 구체적인 모양(명령 이름과 실행 방식, 바닥 목록, 개선의 기준 값)은? → A: (사용자 결정, 2026-12-07 23:13 KST, 카드 노트 13483, 결정 로그 63) 승인을 골랐어요. D-2(리더가 돌리는 명령), D-4(게이트·리뷰 규칙 코드는 tier 2), D-6(리뷰 PASS 이후 랜딩 중앙값 135분, 도움말 카드 체크 22분 미만)을 SPEC 그대로 받았어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The card check never widens: a wide path keeps the card set and the full set runs once at the batch landing. | User pick 60 (item 1); the help-text card check ran 5,090 tests in 22 minutes. | Restore the full-set choice for the wide classes in the `--card` consumer. |
| D-2 | `land-queue` is one command the leader runs, with no daemon or hook that starts it. "By itself" means it picks heads, groups them, joins, checks, lands and closes cards; the leader reads only the exceptions. Open for the user. | A process that starts is a dangerous path; the existing batch landing already refuses a non-leader session. | Add a trigger later (a hook or a `/loop` line) in its own SPEC. |
| D-3 | A tier 0 or 1 head lands on the lane's passing card-set receipt and the batch's wide check, with no verdict from a second session. | User pick 60 (item 3); review verdicts were PASS 113, FAIL 2 in three days. | Make `no_pass` apply to every tier again, as before. |
| D-4 | The gate and review rules stay in the floor, as the fifth class. The card names four classes; this draft reads the gates as the thing that makes tier 0 and 1 safe, because a weakened gate is a FAIL class and below tier 2 nothing reads a change. Open for the user. | CLAUDE.md Flow 6 (FAIL classes) and the standing rule that a gate is never weakened. | Drop the gate paths from the floor, if the user wants exactly four classes. |
| D-5 | The exact lists come from a code inventory in Plan step 4, are shown in the READY and get a full review, not from this text. | The classes are the decision; the paths are facts of the code. | Change the list in one place, `gate::TIER2_PREFIXES`, and its text. |
| D-6 | "Better than before" means the P50 of pass to landed under 135 minutes and a help-text card check under 22 minutes, read with `moai flow-measure --hours 72` and the check summary line. Open for the user. | The card's criterion 5; the numbers are the 2026-12-07 baseline. | The user sets other numbers. |

## Result

- AC-1: met · `check_affected::tests::a_wide_path_defers_to_the_landing_and_keeps_the_card_set`(여섯 종류가 카드 세트를 유지하고 `card_deferred=<이유>`를 적어요)와 `only_a_missing_table_keeps_the_card_pick_the_full_set`가 8d513598e8의 카드 체크에서 통과했어요(요약 줄 `targets=126 selection=card … result=PASS`, 카드 노트 13499). 넓은 경로를 전체 세트로 못 박았던 테스트도 함께 고쳤어요: `check_affected_card_select`, `check_affected_card_areas`, `check_affected_registry_add`, `check_affected_selection`, `check_affected_binary_tests`, `check_fast::tests::the_plan_of_a_wide_change_holds_every_ledger_target`, 그리고 과거 실패 재생은 지연된 범위를 넓은 세트로 판정해요.
- AC-2: met · `card_land_batch_cli::the_wide_check_runs_once_on_the_last_join_for_a_wide_head`(세 head 중 하나가 `Cargo.toml`을 바꿔도 넓은 체크는 한 번, 마지막 합친 커밋의 범위에서만 돌고 브랜치는 그 합친 커밋으로만 움직여요)가 C-1160에서 통과했어요
- AC-3: met · `card_land_queue_cli::qualifying_heads_land_as_one_batch_through_card_land` 통과(C-1160, NeXT 862a5ac574 위의 작업 트리)
- AC-4: met · `card_land_queue_cli::a_head_that_does_not_qualify_is_an_exception_and_preflight_writes_nothing` 통과(C-1160)
- AC-5: met · `card_land_queue_cli::only_the_leader_runs_it` 통과(C-1160)
- AC-6: met · `gate::tests::a_lane_cannot_state_a_tier_below_the_floor_of_its_paths` 통과(C-1160)
- AC-7: met · `gate::tests::the_floor_holds_only_the_named_classes`와 `protected_paths_one_list` 통과(C-1160)
- AC-8: met · `card_land_cli::a_tier_below_two_lands_on_its_receipt_and_tier_two_needs_a_pass` 통과(C-1160)
- AC-9: met · `card_land_queue_cli::a_weakened_test_or_an_unreadable_scan_holds_a_low_tier_head` 통과(C-1160)
- AC-10: met · `next_flow_skill_scan` 88개 통과(C-1160)
- 묶음 크기 정정(SPEC-20261221-docs-only-receipt-reuse REQ-15, D-7 기본안: 본문은 그대로, Result에만 적어요): 본문의 "2~4장"은 코드와 달라요. `queue::group_sizes`는 `batch::MAX_HEADS`(8)를 넘지 않는 가장 적은 수의 묶음으로 나누고 한 장짜리 묶음은 만들지 않아서, 한 묶음은 2~8장이에요(C-1160이 `src/card/land/queue.rs`와 `src/card/land/batch.rs`를 읽고 확인했어요).
- AC-11: not_run · C-862(72시간 측정은 전체 변경이 랜딩된 뒤에 해요)
- 2026-12-08: 사용자가 개정 1을 승인했어요(노트 13483, 결정 로그 63). 랜딩 큐, tier 계산, receipt 규칙은 카드 C-862로 옮겼고 이 카드는 첫 부분인 REQ-1, REQ-2로 닫혀요.
