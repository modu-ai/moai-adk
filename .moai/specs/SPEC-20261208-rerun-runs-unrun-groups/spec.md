---
id: SPEC-20261208-rerun-runs-unrun-groups
title: "rerun_of가 안 돌린 테스트 그룹을 돌리거나 not_run으로 적어요"
status: approved
revision: 1
created: 2026-12-08
branch: spec/rerun-unrun-groups-20261208
approval: {by: user, at: 2026-12-09, basis: "리더의 USER-DECISION 노트 13695와 결정 로그 121행(2026-12-09): 사용자가 승인했어요(D-3은 관찰부터). 작성 레인이 head 10f9a711ae에서 `moai spec show`가 같은 digest를 내는 것을 읽고 옮겨 적었어요.", digest: "sha256:238f9ca722880adcdfd53073d74215622546f26c5c088f8da503830b9cb2bce4"}
---

# rerun_of가 안 돌린 테스트 그룹을 돌리거나 not_run으로 적어요

## Intent

`moai check affected`가 앞선 실패한 실행을 이어받을 때(`rerun_of=`), 앞 실행이 한 번도 돌리지 않은 테스트 그룹이 이어받은 실행에서도 돌지 않은 채 `result=PASS`가 나와요. 같은 결함이 하루 안에 두 번 드러났어요.

- 2026-12-07 19:34 KST 한 카드의 재실행 요약이 `slow_s=0s result=PASS`로 나왔어요(리뷰어가 발견).
- 2026-12-08 00:0x KST 다른 카드의 첫 체크 `7c8d1143ad78`이 fast 그룹에서 멈춰 `stopped_at=test_fast test_not_run=slow`로 끝났어요. 그 뒤 `rerun_of=` 체크 `eb15b8df1936`이 대상을 71개로 좁혀 PASS를 냈고, slow 그룹의 `home_write_scan`은 어느 실행에서도 돌지 않았어요. 그 head가 묶음 랜딩의 넓은 세트에서 `home_write_scan` 실패로 빠졌어요.

원인은 `src/check_flaky.rs`의 좁히기 규칙이에요(`Mode::Same`은 앞선 실패만, `Mode::Moved`는 두 head 사이 diff의 대상과 앞선 실패만 돌려요). 앞 실행이 안 돌린 그룹의 대상은 diff에도 앞선 실패에도 들어 있지 않아서 어떤 head에서도 돌지 않아요. 그 결과 READY의 PASS 체크 결과가 실제로 확인하지 않은 테스트를 덮어요. 읽은 자료(2026-12-08): `src/check_flaky.rs`(`plan`, `tune`, `Mode`), `src/check_affected.rs`(`test_groups`, `GroupReport::words`), `src/card/ready_receipt.rs`(`judge`, `check_note`).

이 SPEC은 어떤 head에서도 안 돈 그룹이 PASS에 숨지 못하게 해요: 이어받은 실행이 그 그룹을 좁히지 않고 돌리고, 요약이 그 사실을 적고, READY 노트 검사가 그 단어가 없는 체크 결과를 알려요.

## Docs

`moai check affected`를 쓰는 사람과 레인이 읽는 것은 요약 줄이에요. 앞선 실행이 `stopped_at=test_fast test_not_run=slow`로 끝났다면, 이어받은 실행의 요약 줄은 `... rerun_of=<폴더> rerun_unrun=slow ... result=PASS`처럼 slow 그룹을 좁히지 않고 돌렸다고 적어요. fast 그룹은 지금처럼 고친 대상과 앞선 실패만 돌아서, 이어받기가 주는 시간 절약은 안 돈 그룹이 없을 때 그대로예요. `moai card note`는 `rerun_of=`가 든 체크 결과의 앞선 요약을 읽어 `test_not_run` 그룹이 `rerun_unrun`에 있는지 보고, 없으면 경고 `rerun_unrun_missing`을 알려요.

## Non-goals

- 앞선 실행의 좁히기 규칙 자체(고친 대상과 앞선 실패만 다시 돌리는 것)를 바꾸는 것. 안 돈 그룹만 예외예요.
- 카드 체크 세트를 고르는 규칙(`select_card`, `card_deferred`)과 묶음 랜딩의 넓은 체크.
- 재실행 한 번에 FLAKY를 세는 장부(`moai check flaky`)와 재시도 횟수.
- 이 SPEC이 만들기 전에 쓰인 요약 줄과 이미 랜딩된 head를 다시 판정하는 것.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a run continues an earlier failed run whose summary names `test_not_run=<groups>`, the run shall run each of those groups on the selection a plain run of its range would use.
- REQ-2 (REQ-1): IF the `test_not_run` word of the earlier summary cannot be read as names of the test groups this tree defines, THEN the run shall choose the full set and say `rerun=full reason=unrun_groups_unreadable`.
- REQ-3: When a run continues an earlier failed run, the run shall keep narrowing each group that the earlier run did run to the diff targets and the earlier failures · failure: none — it is today's behaviour and a test pins it.
- REQ-4: When a run runs a group of the earlier run's `test_not_run` list in full, its summary line shall carry `rerun_unrun=<groups joined by +>` before the `result=` word · failure: none — it only adds a word.
- REQ-5: When `moai card note` reads a receipt line with a `rerun_of=` word, it shall read the summary that word names and report the warning `rerun_unrun_missing` for each group of that summary's `test_not_run` that the line's `rerun_unrun` does not name · failure: none — it starts in observe and only adds a warning.
- REQ-6 (REQ-5): IF the file that `rerun_of=` names cannot be read as a small regular text file, THEN the note check shall report the warning `rerun_earlier_unreadable` with the path.

## Acceptance

- AC-1 (REQ-1): 앞선 요약이 `stopped_at=test_fast test_not_run=slow`인 같은 head 재실행과 head가 옮겨진 재실행에서, 계획이 slow 그룹을 좁히지 않은 선택으로 돌려요 · verify: `cargo nextest run --locked --offline --test check_affected_rerun rerun_runs_the_groups_the_earlier_run_never_ran`
- AC-2 (REQ-2): `test_not_run`이 읽히지 않거나 모르는 그룹 이름이면 `rerun=full reason=unrun_groups_unreadable`로 전체 세트를 골라요 · verify: `cargo nextest run --locked --offline --test check_affected_rerun an_unreadable_unrun_word_gives_the_full_set`
- AC-3 (REQ-3): 앞선 실행이 돈 그룹은 지금처럼 diff 대상과 앞선 실패로 좁혀져요(기존 재실행 테스트가 그대로 통과하고 좁힌 대상 수를 고정해요) · verify: `cargo nextest run --locked --offline --test check_affected_rerun`
- AC-4 (REQ-4): 안 돈 그룹을 돌린 실행의 요약 줄이 `rerun_unrun=slow`를 `result=` 앞에 적고, 안 돈 그룹이 없던 재실행에는 그 단어가 없어요 · verify: `cargo nextest run --locked --offline --test check_affected_test_phases the_summary_names_the_unrun_groups_a_rerun_ran`
- AC-5 (REQ-5, REQ-6): `rerun_of=`가 앞선 `test_not_run=slow` 요약을 가리키는데 `rerun_unrun`이 없는 체크 결과는 `rerun_unrun_missing` 경고를 내고, 앞선 요약을 못 읽으면 `rerun_earlier_unreadable`을 내요. 둘 다 노트를 막지 않아요 · verify: `cargo nextest run --locked --offline --lib card::ready_receipt::tests::a_rerun_receipt_that_skipped_a_group_is_warned`
- AC-6 (REQ-1): 과거 두 사례의 모양(첫 체크가 fast에서 멈추고 slow가 안 돎, 재실행은 71개 대상)을 임시 폴더 고정물로 되살려, 이어받은 실행의 계획이 slow 그룹에서 `home_write_scan` 같은 slow 대상을 포함해요 · verify: `cargo nextest run --locked --offline --test check_affected_rerun a_slow_target_is_planned_after_a_run_that_stopped_in_fast`

## Scope

- write: `.moai/specs/SPEC-20261208-rerun-runs-unrun-groups/spec.md`
- write: `src/check_flaky.rs`, `src/card/ready_receipt.rs`, `src/ops/check.rs`(도움말에 새 단어만), `tests/check_affected_rerun.rs`, `tests/check_affected_test_phases.rs`
- write(Plan 1을 읽고 정함, 2026-12-09): `src/check_affected.rs`의 그룹 인자를 만드는 부분(`test_groups` 호출 자리, 안 돈 그룹의 계획 인자와 `rerun_unrun=` 단어)
- write(구현 중 발견, 2026-12-09): `src/card/work.rs`의 `card note` 답에 `check_note_warned`의 경고를 잇는 두 줄(REQ-5, REQ-6의 경고가 답의 `warnings`에 실리는 자리)
- read-only: `.config/nextest.toml`, `tools/repo_scans.json`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, 카드 체크 세트를 고르는 규칙, 묶음 랜딩의 넓은 체크, 게이트를 약하게 하는 변경

## Plan

1. 읽기 먼저: `tune`이 만든 좁힌 인자가 `test_groups`로 어떻게 나뉘는지(두 함수가 `src/check_affected.rs` 호출 자리에서 어떤 순서로 이어지는지)를 읽고, 안 돈 그룹에만 좁히기를 끄는 가장 작은 자리를 정해요. 이 SPEC은 그 읽기를 하지 않았어요(`not_run`), 위 원인은 `Mode` 문서와 두 사례의 요약 줄을 읽은 것이에요.
2. 테스트 먼저(기준 위에서 빨강): AC-1~AC-6의 테스트를 모두 써서 빨강을 봐요. 고정물은 임시 폴더의 앞선 `check-affected-*` 폴더(요약 줄과 로그)예요.
3. `src/check_flaky.rs`: `Earlier`에 `test_not_run`을 읽는 필드를 더하고, `Mode::Same`과 `Mode::Moved`가 안 돈 그룹 이름을 지니게 해요. 못 읽으면 `Mode::Full("unrun_groups_unreadable")`이에요(REQ-1~REQ-3). `words`가 `rerun_unrun=`을 더해요(REQ-4).
4. `src/card/ready_receipt.rs`: `check_note`가 `rerun_of=` 체크 결과의 앞선 요약을 `receipt_text`와 같은 한계로 읽어 경고를 알려요(REQ-5, REQ-6). 블로킹 전환은 하지 않아요(D-3).
5. 문서: `src/ops/check.rs`의 도움말이 새 단어를 말해요.
6. 체크: `check affected --card`를 처음부터 한 번 돌려요(이 SPEC의 코드는 tier 2 경로를 지날 수 있어요: 계산은 경로가 해요). 이어받기 규칙을 바꾸는 카드라 그 체크가 이어받기 없이 돌게 앞선 `target/check-affected-*` 폴더를 치워요. 새 거절 테스트마다 `guard-mutant:` 줄을 READY에 적어요.

## Risks

- 안 돈 그룹을 좁히지 않고 돌리면 그 재실행이 길어져요. 앞선 실행이 돈 그룹은 그대로 좁혀지고, 늘어나는 값은 그 그룹 한 번 분량이에요(두 사례에서 slow 그룹은 약 200초). 짧은 재실행이 PASS에서 숨는 것보다 이 값을 택해요.
- 설치된 `moai`는 랜딩된 코드보다 늦어서(가드와 같은 지연) 설치본이 새로 빌드되기 전에는 요약에 `rerun_unrun=`이 안 붙어요. REQ-5가 observe로 시작하는 이유 하나예요.
- `rerun_of=`가 가리키는 폴더는 `.run-<n>`으로 옮겨질 수 있어요(`keep_earlier`). 체크 결과가 가리키는 경로가 쓴 시점에 맞는지는 읽지 않았어요(`not_run`), Plan 4에서 읽어요.
- 이 SPEC의 두 사례 분석은 이 레인이 요약 줄과 코드를 읽은 것이고 다시 돌려 확인하지 않았어요(`not_run`).

## Interview

- Q1: 이 방향(어떤 head에서도 안 돈 그룹이 PASS에 숨지 못하게 하는 것)을 진행할까요? → A: 열려 있어요. 승인은 배포 뒤에 사용자가 골라요(리더 메시지 2026-12-08).
- Q2: READY 노트 검사(REQ-5)를 처음부터 막을까요, 관찰로 시작해 would-block 수를 본 뒤에 막을까요? → A: 열려 있어요. 기본값은 관찰이에요(D-3).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | A group the earlier run never ran runs on the selection a plain run of this range would use, not on the earlier run's selection and not on the narrowed one. | The earlier selection may belong to another head; the plain selection of this range is the set a PASS has to cover. | Narrow it again (today's behaviour). |
| D-2 | The run runs the unrun groups instead of refusing a PASS for them. | A PASS that ran every group is the receipt the lane needs; a refusal only moves the full run to the lane by hand. | Return a not_run word and no PASS for a rerun that skipped a group. |
| D-3 | The note check starts in observe: `rerun_unrun_missing` and `rerun_earlier_unreadable` are warnings, and the switch to a refusal is a later recorded decision with the would-block count in the Result. Open for the user. | Template rule for a check that blocks; the installed `moai` lags the tip, so an immediate refusal would refuse receipts of an old build. | Switch to a refusal at once, if the user picks it. |
