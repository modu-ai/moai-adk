---
id: SPEC-20261213-land-single-gate
title: "a single card land runs the landing gate before it moves the tip, also when the head stands on the tip"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 결정(이 SPEC의 승인, 2026-12-13 05:55 KST; 리더 USER-DECISION 노트 14872, 결정 로그 284행)", digest: "sha256:60a90c8c6cf6267159f08ad76e56fbf5641616f3488e2f7c6a1d88f02fc5118e"}
---

# a single card land runs the landing gate before it moves the tip, also when the head stands on the tip

## Intent

`moai card land`로 카드 하나를 랜딩할 때 head가 통합 팁 바로 위(첫 부모가 팁)면, 호출은 조인 없이 fast-forward로 팁을 옮기고 넓은 검사를 한 번도 돌리지 않아요. 2026-12-13 04:46에 리더가 한 카드(head 9f1bf06d26)를 이렇게 랜딩했고, 결과에 `gate`·`runs` 항목이 없었어요(`target/leader/c1042-land.log`). 카드 체크(card 세트)에 없던 `card_land_boundary_cli::card_land_boundary_git_calls_of_land_batch`가 그 뒤 팁에서 빨갛게 됐어요. 낡은 head가 조인되는 경우(SPEC-20261209-land-join-shared-files)와 배치(`land-batch`, `land-queue`)는 이미 같은 넓은 검사(랜딩 게이트, SPEC-20261212-land-gate-ci)를 거쳐요. 이 SPEC은 팁 바로 위 head의 단일 `card land`도 그 검사를 거친 뒤에만 팁을 옮기게 하고, 검사가 실패하면 팁도 장부도 움직이지 않는다는 것을 테스트로 고정해요.

## Docs

사용자(리더)에게 보이는 변화: 팁 바로 위 head의 `card land`가 길어져요(랜딩 게이트가 GitHub에서 도는 시간만큼, 또는 로컬 넓은 검사만큼). 답에 `runs`(범위·종료 코드·로그·`gate`)가 더해지고, 검사가 붉으면 `check_failed: …` 거절이 나와요(낡은 head 조인의 거절과 같은 모양). 설정은 그대로예요: `work_flow.land_gate: local`이면 로컬 검사만 해요. 이미 팁이 가진 head를 다시 부르는 호출(닫기만 하는 재실행)은 팁을 옮기지 않으니 검사도 없어요.

## Non-goals

- 배치(`land-batch`, `land-queue`)의 검사 규칙(전체 세트 주기, 델타, 게이트 대체)은 바꾸지 않아요.
- `--preflight`는 쓰기와 검사 없이 지금처럼 거절만 미리 알려요.
- 낡은 head의 조인 경로와 `--resolve-tree` 경로는 바꾸지 않아요(조인은 이미 검사하고 그 재진입은 두 번 검사하지 않아요).
- `card finish`와 거절 문구(검사와 무관한 것)는 바꾸지 않아요.
- 어떤 테스트도 빼거나 느슨하게 하지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card land` is about to move the integration branch to a head that stands on its tip, it shall run the wide check of the range from the tip to that head before any ledger row or ref is written · failure: none — a check that cannot start is REQ-3
- REQ-2: When the wide check of REQ-1 passes, `card land` shall move the branch and close the card as it does today · failure: none — the unchanged path
- REQ-3: IF the wide check of REQ-1 ends red or cannot start (When REQ-1), THEN `card land` shall refuse with `check_failed` or `check_not_started`, name the run's log, and write no ledger row and move no ref.
- REQ-4: When `work_flow.land_gate` is not `local`, the wide check of REQ-1 shall run through the landing gate on GitHub and fall back to the local wide check when GitHub gives no answer, exactly as the batch's check does · failure: none — the fallback is the existing one
- REQ-5: The answer of a landing that moved the branch after REQ-1 shall name the run under `runs` with its range, exit code and log, and the gate's record when the gate was asked.
- REQ-6: The wide check of REQ-1 shall not run for a head the branch already holds, for `--preflight`, for a call of the batch, or for the landing of a join the same call already checked.
- REQ-7: The debug build's test switch `MOAI_TEST_LAND_GATE=skip` shall skip REQ-1 only when no check program is named.
- REQ-8: The release build shall not read the test switch of REQ-7.

## Acceptance

- AC-1 (REQ-1, REQ-3): a head on the tip with a check program that exits 1 is refused as `check_failed`, the branch still points at the tip, the card is still in review and the ledger holds no landing row · verify: `cargo test --locked --offline --test card card_land_single_gate_cli::`
- AC-2 (REQ-1, REQ-2, REQ-5): the same head with a check program that exits 0 lands, and the answer names `runs` with the range tip..head · verify: `cargo test --locked --offline --test card card_land_single_gate_cli::`
- AC-3 (REQ-3): a check program that cannot start refuses as `check_not_started` and moves nothing · verify: `cargo test --locked --offline --test card card_land_single_gate_cli::`
- AC-4 (REQ-6): `--preflight` of a head on the tip, a rerun of a head the branch holds, and a batch head run the check program zero extra times · verify: `cargo test --locked --offline --test card card_land_single_gate_cli::`
- AC-5 (REQ-7, REQ-8): with no check program and the skip switch set, a head on the tip lands with no run; every earlier landing test keeps its assertions · verify: `cargo test --locked --offline --test card card_land_`

## Scope

- write: `src/card/land.rs`, `src/card/land/batch.rs`, `tests/common/mod.rs`, `tests/cargo_env_developer_dir.rs`, `tests/home_isolation_scan.rs`, `tests/base_agents_discovery_record.rs`, `tests/card/main.rs`, `tests/card/card_land_join_cli.rs` (visibility of its fixture only), `tests/card/card_land_single_gate_cli.rs`, `.moai/specs/SPEC-20261213-land-single-gate/`
- read-only: `src/card/land/ci_gate.rs`, `src/card/landed.rs`, `src/ops/card.rs`
- forbidden: changing a refusal text unrelated to the check, the batch's check rules, and removing or loosening any assertion

## Plan

1. Write `tests/card/card_land_single_gate_cli.rs` first and see it fail (RED): a head on the tip with red, green and not-startable check programs, plus the three no-check cases of REQ-6.
2. `land.rs`: replace the `scans_by_run: bool` argument of `land_inner` with a two-valued state that says whether the caller already ran the wide check (the single call has not; the batch and the join's re-entry have); after the read-only refusals and the preflight return, run `batch::run_check(project, req.check_cmd, &tip, req.head, 1)` when the head stands on the tip and the caller has not; refuse on a non-zero exit with the join path's wording; put the record under `runs`.
3. `batch.rs`: the debug-only skip switch of REQ-7 next to the install seam.
4. `tests/common/mod.rs`: `clean_env` carries `MOAI_TEST_LAND_GATE=skip`, so the earlier landing tests, which have no check program, keep running the code they test.
5. Run the AC targets and every `card_land_*` test file, `cargo fmt --all`, then `check affected --card`.

## Risks

- A landing now takes as long as the gate: the leader's single landings that were instant take minutes. That is the point of the change; `work_flow.land_gate: local` shortens it.
- A resolution join (`--resolve-tree`) is checked once when it is built and once more when `card land --head <join>` lands it; the second check is the one this SPEC adds and is not skipped.
- The installed `moai` is compiled: a running leader keeps the old landing until the binary is rebuilt from a green tip (decision 245).

## Interview

- Q1: 단일 `card land`의 검사를 끄는 설정(`--no-check`)을 둘까요? → A: 아니요. 게이트를 약하게 하는 길이라 두지 않아요(D-1). 로컬 검사만 원하면 기존 `work_flow.land_gate: local`을 써요.
- Q2: 이미 카드 체크가 통과한 tier 0·1 head도 넓은 검사를 거쳐야 하나요? → A: 네. 이 호출은 팁을 옮기는 쓰기이고, 카드 체크는 카드 세트만 보기 때문이에요(2026-12-13 단일 랜딩 사례, D-2).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | No flag turns the check off | a landing without the wide check is the failure this SPEC fixes; the only existing choice, `work_flow.land_gate`, picks where the check runs, not whether | add a flag by a new SPEC |
| D-2 | The check range is tip..head, run by the same `batch::run_check` as the join's | the join path already uses it for the same step, with the same gate, fallback, private worktree and log; one function keeps the single call and the batch on one rule | call a second implementation |
| D-3 | The caller tells `land_inner` whether the wide check already ran, in a two-valued state, not a new bool | `land_inner` already has seven arguments; a new bool makes eight (clippy `too_many_arguments`), and the existing bool `scans_by_run` is the same fact for the batch and the join | one more argument |
| D-4 | The skip switch is debug-only and skips only when no check program is named | the existing seams (`MOAI_TEST_LAND_CHECK`, `MOAI_TEST_LAND_INSTALL`) are debug-only; a test that names a check program always runs it, so the new tests never see the skip | give every earlier landing test a check program |

## Result

- 고침: `src/card/land.rs`의 `land_inner`가 `scans_by_run: bool` 대신 두 값 상태 `Wide`(`Own`: 호출자가 아직 검사하지 않음, `Ran`: 배치나 조인 재진입이 이미 검사함)를 받아요(D-3). 팁 바로 위 head(`Standing::OnTip`)이고 `Wide::Own`이면, 모든 읽기 전용 거절과 `--preflight` 반환 뒤, 첫 쓰기 앞에서 `batch::run_single_check`가 `tip..head` 넓은 검사를 한 번 돌려요(조인·배치와 같은 `run_check`, 곧 GitHub 랜딩 게이트와 로컬 대체, D-2). 붉거나 못 시작하면 `check_failed`/`check_not_started`로 거절하고 장부 행도 ref 이동도 없어요. 통과하면 `land_inner`에 `Wide::Ran`으로 다시 들어가 보류·판정·팁을 처음부터 다시 읽은 뒤에야 옮기고 닫으며, 답에 `runs`(범위·종료 코드·로그·게이트 기록)를 넣어요(리뷰 FAIL 수정: 검사 중 기록된 FAIL을 놓치지 않으려는 재읽기, 승인된 랜딩 판정 읽기 SPEC의 규칙).
- 고침: `src/card/land/batch.rs`에 디버그 빌드 전용 스위치 `MOAI_TEST_LAND_GATE=skip`(`own_check_skipped`)이 있어요. `#[cfg(debug_assertions)]` 안에서만 읽고 검사 프로그램이 이름 붙으면 무시해요. 릴리스 빌드는 변수를 읽지 않아요(REQ-8): 기존 스캔 `test_switch_release_scan`이 모든 `MOAI_TEST*` 철자가 debug 전용 `cfg` 아래에 있는지 읽고, 이 스위치가 들어간 상태로 통과했어요. `tests/common/mod.rs`의 `clean_env`가 스위치를 실어서 이전 랜딩 테스트가 검사 프로그램 없이 지금처럼 돌아요; 자식 환경 변수를 이름으로 세는 테스트 셋(`cargo_env_developer_dir`는 3에서 4개로, `home_isolation_scan`과 `base_agents_discovery_record`는 허용 목록에 `common::LAND_GATE_SWITCH` 추가)을 고쳤어요; 마지막 둘은 전체 카드 체크가 처음 붉게 잡았어요.
- 테스트(RED 확인 뒤 GREEN): `card_land_single_gate_cli` 7개. 붉은 검사 거절·초록 검사 랜딩과 `runs`·시작 못 하는 검사 거절(AC-1~3), 미리보기와 이미 든 head 재호출이 검사하지 않음·낡은 head의 조인이 한 번만 검사됨(AC-4), 스위치가 이름 붙은 프로그램을 건너뛰지 않음(AC-5), 검사 중 다른 리뷰어가 FAIL을 기록하면 `verdict_fail`로 거절하고 팁·시작 행·랜딩이 그대로임. 어떤 단언도 빼거나 느슨하게 하지 않았어요. `card_land_join_cli.rs`는 픽스처 가시성만 공개했어요.
- 가드 뮤턴트(실행함, 모두 exit 101, 해당 테스트 실패): 단일 검사를 아예 끔, 붉은 종료 코드를 무시, 스위치가 이름 붙은 프로그램도 건너뜀, 초록 검사 뒤 재진입을 지움(재읽기 없음). 뮤턴트 네 개를 모두 이 head에서 다시 돌렸어요.
- 확인한 것: 새 테스트 7개 통과; `card` 테스트 중 `card_land`·`card_overlap`·`card_queue`·`card_stats` 362개 모두 통과(앞서 붉던 land-batch 골든도 기반이 고쳐져 통과); `test_switch_release_scan`, `cargo_env_developer_dir`, `branch_gc_cli`, `card_cleanup_outbox_cli`, `e2e_temp_home_cli`, `integration_guard_install`, `flow_measure_cli`, `leader_route`, `worktree_cleanup_triggers` 통과.
- 확인 못 한 것: Windows와 Linux, GitHub 랜딩 게이트를 실제로 거치는 단일 랜딩(테스트는 검사 프로그램 seam만 써요; 게이트 경로는 `run_check`를 조인·배치와 공유하지만 이 카드의 테스트가 직접 덮지는 않아요; 낡은 head의 조인 경우는 카운팅 테스트가 덮고 배치 head 경우는 별도 테스트가 없어요). 설치된 moai는 초록 팁에서 다시 빌드하기 전까지 옛 랜딩이에요(결정 245).
