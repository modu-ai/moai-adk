---
id: SPEC-20261129-landing-check-times
title: "land-batch records the slot wait and the test step time of each wide check"
status: draft
revision: 2
created: 2026-11-29
---

# land-batch records the slot wait and the test step time of each wide check

## Intent

랜딩 엔진을 바꾸기 전에 지금 시간이 어디에서 드는지 재요(Agentic Git Flow 0단계, 사용자 선택 2026-11-29). 묶음 랜딩의 로그에는 "슬롯 대기 + 빌드 + 테스트"를 합친 값만 남아요. 이 SPEC 은 슬롯 대기와 테스트 시간을 따로 남기고, `moai flow-measure` 가 그 기록을 읽게 해요. 체크가 무엇을 돌리고 어떻게 판정하는지는 바꾸지 않아요.

## Requirements

- REQ-1: When the in-process wide check of `moai card land-batch` returns an answer, the command shall write `target/land-batch/<12hex>-<n>.times.json` in the primary checkout, with the same stem as the `.log` of that run, holding exactly the keys `slot_wait_sec` and `test_step_sec`, each an integer number of seconds or null.
- REQ-2: `slot_wait_sec` shall be the whole seconds, rounded down, from asking for the heavy slot until holding it, and null when the slot is inherited or never held.
- REQ-3: `test_step_sec` shall be the whole seconds, rounded down, of the wall time of the `test` step, the build of the test binaries included, and null when that step did not run.
- REQ-4 (REQ-1): If the record cannot be written, then the `land-batch` command shall give the same check result and land the same heads as it does without the record.
- REQ-5: The `land-batch` command shall leave the bytes of the `.log`, the answer of `moai check affected`, its summary line, `summary.txt` and its step logs as they are.
- REQ-6: The `flow-measure` command shall report `slot_wait` and `test` of a landing, outside the sum of the four parts, from `slot_wait_sec` and `test_step_sec` of the time record that shares the stem of the batch log it takes as the end of that landing's check.
- REQ-7 (REQ-6): If the record is missing, cannot be read, holds null for a part or is older than its log, then the `flow-measure` command shall answer that part as not read with the reason and never as zero.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-5): a wide run writes both values beside a `.log` that is still exactly the one summary line · verify: `cargo test --locked --offline --test card card_land_batch_cli::scans_the_wide_run_of_this_program_covers_the_scans_and_lands_every_head`
- AC-2 (REQ-2): a run that waits in the queue records the wait · verify: `cargo test --locked --offline --test card card_land_batch_cli::times_a_queued_run_records_the_wait_for_the_slot`
- AC-3 (REQ-2): an inherited slot records a null wait · verify: `cargo test --locked --offline --test card card_land_batch_cli::times_an_inherited_slot_records_no_slot_wait`
- AC-4 (REQ-1, REQ-2, REQ-3): a part the run did not reach is null and every run has its own record · verify: `cargo test --locked --offline --test card card_land_batch_cli::times_a_run_that_stops_early_records_null_for_what_it_did_not_reach`
- AC-5 (REQ-4): a record that cannot be written changes nothing · verify: `cargo test --locked --offline --test card card_land_batch_cli::times_a_record_that_cannot_be_written_changes_nothing`
- AC-6 (REQ-5): the answer and the step entries of `check affected` hold no timing key · verify: `cargo test --locked --offline --test check_affected_one_slot the_answer_and_step_keys_of_a_run_hold_no_timing`
- AC-7 (REQ-6): a landing with a record reports both parts and a window summarises them, and the four parts still add up · verify: `cargo test --locked --offline --test flow_measure_cli landing_parts_time_record_is_read_beside_the_log`
- AC-8 (REQ-7): a missing, unreadable, null or older record gives not read with the reason · verify: `cargo test --locked --offline --test flow_measure_cli landing_parts_time_record_that_cannot_be_used_is_not_read`

## Scope

- write: `.moai/specs/SPEC-20261129-landing-check-times/`, `src/check_affected.rs`, `src/card/land/batch.rs`, `tests/card/card_land_batch_cli.rs`, `tests/check_affected_one_slot.rs`, `src/flow_measure.rs`, `src/ops/flow_measure.rs`, `tests/flow_measure_cli.rs`, `docs/design-review/appendix/operations/flow_measure.md`
- read-only: `src/heavy_slot.rs`, `src/card/land/sync.rs`, `src/ops/check.rs`
- forbidden: 체크가 돌리는 것이나 판정의 변경, 랜딩 동작 변경, `.log` 형식 변경, 새 명령이나 옵션, 파일 삭제, `flow-measure` 의 쓰기

## Plan

1. SPEC 커밋.
2. `check affected` 응답의 키를 고정하는 characterization 테스트를 먼저 커밋해요(지금 코드에서 통과).
3. RED: AC-1 ~ AC-5 의 테스트. AC-5 는 변경 전에도 통과하는 guard 테스트예요.
4. GREEN: `check_affected::run_timed` 가 시간을 프로세스 안에서만 돌려주고, `land-batch` 의 `run_check` 가 파일을 써요. `check_affected::run` 은 그 호출 하나뿐이라 지워요.
5. 읽는 쪽(revision 2): 랜딩 구간 코드가 통합 브랜치에 들어와 그 tip 을 머지한 뒤, RED 로 AC-7·AC-8 을 쓰고 `flow-measure` 가 기록을 읽게 해요. 도움말과 문서에 `test` 가 테스트 바이너리 빌드를 포함한다고 적어요.
6. 확인: `moai check affected --card`.

## Interview

- none: 카드와 SPEC 의 범위에서 물을 것이 없었어요. 기록 형식은 읽는 쪽을 만드는 레인과 메시지로 맞췄어요.

## Non-goals

- 단일 `moai card land` 의 시간 기록(그 경로는 체크를 돌리지 않아요).
- 과거 랜딩의 값 채우기. 기록이 없는 랜딩은 지금처럼 "못 읽음"이에요.
- 대기열 대기와 CPU 여유 대기를 나눠 남기기.

## Risks

- 기록은 이 변경이 든 tip 으로 빌드한 `moai` 로 랜딩할 때부터 생겨요.
- `land-sync` 도 `run_check` 를 같이 써서 같은 파일을 남겨요.
- 요약 줄의 `slot_wait=` 는 CPU 여유 대기만이고 올림이에요. `slot_wait_sec` 는 대기열까지 포함하고 내림이라 두 값이 달라요.
- 같은 stem 을 다시 쓰는 실행에서 쓰기가 실패하면 이전 `.times.json` 이 새 `.log` 옆에 남을 수 있어요. 읽는 쪽은 둘이 늘 짝이라고 보면 안 돼요.
- `target/` 청소로 파일이 사라지면 읽는 쪽은 "못 읽음"을 답해요.
- 대체 체크 프로그램(디버그 테스트 seam)과 시작하지 못한 체크는 기록을 남기지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `.log` 를 바꾸지 않고 같은 stem 의 `.times.json` 을 따로 써요 | `.log` 전체를 읽는 테스트와 `.log` 만 읽는 측정 코드가 그대로예요 | 파일 하나를 없애요 |
| D-2 | `heavy_slot.rs` 를 바꾸지 않고 슬롯을 잡는 호출의 앞뒤로 재요 | 대기 코드를 건드리지 않아요. 한도와 리더 등록을 읽는 시간이 들어가지만 초 단위에서는 보이지 않을 것으로 봐요(재지 않음) | `hold_ordered` 안에서 재요 |
| D-3 | 초는 내림이에요 | 0 이 실제로 잰 값으로 남아요 | 반올림 |
| D-4 | 기록 쓰기 실패는 무시해요 | 측정이 게이트를 바꾸면 안 돼요 | 경고를 더해요 |
| D-5 | `flow-measure` 는 로그보다 오래된 기록을 쓰지 않아요 | 같은 stem 을 다시 쓴 실행에서 쓰기가 실패하면 옛 기록이 남아요 | 확인을 빼요 |
| D-6 | SPEC-20261129-flow-measure-landing-parts 의 REQ-4(`slot_wait`·`test` 는 못 읽음)를 기록이 있는 랜딩에 한해 바꿔요 | 이제 기록이 있어요 | 이 SPEC 을 되돌려요 |

## Result

`2cb237f10a` 에서 AC 의 verify 명령 8개를 적힌 그대로, 헤비 슬롯 하나 안에서 순서대로 돌렸어요. 각 명령은 테스트 1개를 실행했고 종료 0 이에요. macOS 에서만 돌렸어요.

- AC-1: met — 넓은 체크 실행이 요약 한 줄 그대로인 `.log` 옆에 두 값을 남겼어요(`test_step_sec` 1 이상).
- AC-2: met — 대기열에서 기다린 실행의 `slot_wait_sec` 가 1 이상이에요.
- AC-3: met — 상속한 슬롯의 `slot_wait_sec` 는 null 이에요.
- AC-4: met — `fmt` 실패는 두 값이 null, `clippy` 실패는 대기 값만 있고, 실행마다 기록이 따로 있어요.
- AC-5: met — 기록 경로에 폴더가 있어도 두 head 가 랜딩되고 `.log` 는 그대로예요. 이 테스트는 변경 전에도 통과하는 guard 예요.
- AC-6: met — `check affected` 응답과 단계 항목의 키가 변경 전과 같아요.
- AC-7: met — `flow-measure` 가 기록의 값을 `slot_wait`·`test` 로 내고 네 구간 합은 그대로예요.
- AC-8: met — 기록이 없거나, 읽을 수 없거나, null 이거나, 로그보다 오래됐거나, 다른 로그의 것이면 이유와 함께 못 읽음이에요.

남은 것: 실제 값은 이 변경이 든 tip 으로 빌드한 `moai` 로 묶음 랜딩을 하면서부터 생겨요. Windows 와 Linux 는 돌리지 않았어요.
