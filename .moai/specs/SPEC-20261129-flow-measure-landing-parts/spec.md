---
id: SPEC-20261129-flow-measure-landing-parts
title: "flow-measure splits the span from PASS to landing into parts and says which part cannot be read"
status: draft
revision: 1
created: 2026-11-29
---

# flow-measure splits the span from PASS to landing into parts and says which part cannot be read

## Intent

랜딩 엔진을 바꾸기 전에 지금 시간이 어디에서 드는지 재요(Agentic Git Flow 0단계, 사용자 선택 2026-11-29). `moai flow-measure` 는 PASS→랜딩 시간을 이미 한 값으로 내요. 이 SPEC 은 랜딩 하나하나를 구간으로 나눠요.

2026-11-29 에 이 저장소에서 읽어 확인한 원천:

- 레저: `card.verdict`, `card.land_started`(옮기기 전, `tip` 과 `head`), `card.landed`.
- git: 조인 커밋의 커미터 시각, 원격 추적 ref 의 reflog `update by push`.
- `moai card land-batch` 가 남기는 파일: 기본 워크트리의 `target/land-batch/<12hex>-<n>.log`. 넓은 체크가 끝난 뒤 쓰는 요약 한 줄(`check-affected base=… head=… … result=PASS`)이에요.
- 남지 않는 것: 헤비 슬롯의 대기열 대기 시간(stderr 에만 찍혀요. 요약의 `slot_wait=` 는 CPU 여유 대기만이고, 확인한 로그 18개에는 하나도 없어요)과 체크 안의 테스트 시간(비공개 워크트리와 함께 지워져요).

## Non-goals

- 랜딩, 체크, 헤비 슬롯이 무엇을 기록하는지는 바꾸지 않아요.
- 상주 프로세스, 새 파일, 레저 쓰기, fetch, 푸시를 하지 않아요.
- 새 명령이나 옵션을 만들지 않아요: 기존 `--hours` 와 카드 이름 모드의 답에 더해요.

## Requirements

- REQ-1: The `flow-measure` command shall report, for every landing it measures, the parts `join`, `slot_wait`, `check`, `test`, `preflight`, `ledger_write` and `push`, each as whole seconds or as not read with a reason.
- REQ-2: The `join` part shall be the span from the pass verdict to the moment the set was joined, the `check` part from there to the end of the batch check, the `preflight` part from there to `card.land_started`, and the `ledger_write` part from `card.land_started` to `card.landed`, so that the four add up to the span from PASS to landing when all are read.
- REQ-3: The `push` part shall be the span from `card.landed` to the first reflog entry since then of a remote-tracking ref of the integration branch whose commit holds the landed head, read only when that entry is an `update by push` and the entry before it does not hold the head.
- REQ-4: The `slot_wait` and `test` parts shall be answered as not read, naming that the queue wait and the test time are not recorded and are inside `check`.
- REQ-5: If a part has no source or its two ends are out of order, then the `flow-measure` command shall answer that part as not read with the reason and never as zero.
- REQ-6: The `flow-measure` command shall give for each part of a window the sample count, and P50 and P90 only for five samples or more.
- REQ-7 (REQ-6): If a part has fewer than five samples, then the `flow-measure` command shall say that the sample is too small instead of a percentile.
- REQ-8: The `flow-measure` command shall read the batch logs of the primary checkout, whichever worktree of the clone it runs in.
- REQ-9: The `flow-measure` command shall write nothing, start no resident process and read git and files only after the ledger read transaction is closed.
- REQ-10 (REQ-1): If the project is not a git repository, names no integration branch, or git cannot answer, then the `flow-measure` command shall still answer the ledger numbers, give the parts that need git as not read with the reason, and exit 0.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4): 묶음 랜딩 픽스처에서 `join`·`check`·`preflight`·`ledger_write` 가 정해 둔 초이고 합이 PASS→랜딩과 같아요. `slot_wait` 와 `test` 는 이유와 함께 못 읽음이에요.
  verify: `cargo nextest run --locked --offline --test flow_measure_cli -E 'test(/^landing_parts_of_a_batch/)'`
- AC-2 (REQ-3): 푸시 구간은 랜딩한 head 를 처음 담은 reflog 항목이 `update by push` 이고 바로 앞 항목이 담지 않을 때만 읽어요. fetch 로 먼저 들어온 경우, reflog 가 그 push 부터 시작하는 경우, ref 가 없는 경우는 못 읽음이고, 뒤의 다른 push 값을 쓰지 않아요.
  verify: `cargo nextest run --locked --offline --test flow_measure_cli -E 'test(/^landing_parts_push/)'`
- AC-3 (REQ-5, REQ-10): 로그 없는 랜딩, 조인 없는 head, `card.land_started` 없는 랜딩, git 이 아닌 폴더에서 해당 구간만 이유와 함께 못 읽음이고 0 이 아니며 종료 0 이에요.
  verify: `cargo nextest run --locked --offline --test flow_measure_cli -E 'test(/^landing_parts_not_read/)'`
- AC-4 (REQ-6, REQ-7): 표본 4개인 구간은 `n` 과 표본 부족을, 5개 이상은 P50·P90 을 내요.
  verify: `cargo nextest run --locked --offline --test flow_measure_cli -E 'test(/^landing_parts_summary/)'`
- AC-5 (REQ-8, REQ-9): 링크 워크트리에서 돌려도 기본 워크트리의 로그를 읽고, 실행 앞뒤로 레저 바이트와 ref 와 로그가 같아요.
  verify: `cargo nextest run --locked --offline --test flow_measure_cli -E 'test(/^landing_parts_from_a_linked_worktree/)'`

## Scope

- write: `.moai/specs/SPEC-20261129-flow-measure-landing-parts/`, `src/flow_measure.rs`, `src/ops/flow_measure.rs`, `tests/flow_measure_cli.rs`, `docs/design-review/appendix/operations/flow_measure.md`
- read-only: `src/card/land.rs`, `src/card/land/batch.rs`, `src/card/remote_copy.rs`, `src/heavy_slot.rs`, `src/check_affected.rs`, `src/ledger/**`
- forbidden: 레저 쓰기, 랜딩 동작 변경, 네트워크, 상주 프로세스

## Plan

1. SPEC 커밋, 리더에게 D-1 을 물어요.
2. RED: AC-1 ~ AC-5 의 테스트를 임시 저장소와 임시 HOME 으로 써요.
3. GREEN: 레저를 읽고 닫은 뒤 git 과 로그를 평범한 행으로 읽어 순수 계산에 넘겨요. 도움말과 문서를 고쳐요.
4. 확인: `moai check affected --card`. `moai bundle check` 의 `audit_floor` 가 1 이라 가드 뮤턴트는 요구되지 않아요(2026-11-29, head f6207d1bc2).
5. 이 저장소에서 한 번 돌린 값을 카드 노트에 기준선으로 남겨요.

## Risks

- 로그는 `target/` 청소로 사라져요. 그러면 `check`·`preflight` 표본이 줄고 답이 표본 부족을 말해요.
- 로그 파일의 수정 시각을 체크가 끝난 시각으로 읽어요. 파일을 복사하거나 만지면 값이 틀려요.
- 묶음의 둘째 이후 head 의 `preflight` 에는 앞 head 의 랜딩 시간이 들어 있어요.
- 단일 `card land` 는 로그를 남기지 않아 `check` 와 `preflight` 를 못 읽어요.
- 같은 head 로 랜딩 기록이 여러 번이면(남긴 기준 때문에 열린 카드) 랜딩마다 따로 재요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `slot_wait` 와 `test` 는 못 읽음으로 답하고 합쳐진 `check` 를 내요. 기록을 남기는 일은 따로 만든 카드의 몫이에요. 이 일을 맡긴 카드의 기준 1(다섯 구간)은 그 기록이 생기기 전까지 met 이 아니에요 | 리더 결정 2026-11-29(원장의 decision 노트 11393). 대기열 대기와 테스트 시간이 어디에도 남지 않아요 | 기록이 랜딩되면 두 구간을 채워요 |
| D-2 | `join` 은 PASS 판정부터 묶음이 조인된 시각까지예요(랜딩 차례를 기다린 시간이 들어 있어요) | 조인 자체는 1초 안이고 따로 기록되지 않아요. 남는 시각은 조인 커밋 하나예요 | 구간 이름과 정의를 바꿔요 |
| D-3 | 백분위의 최소 표본은 5 예요 | nearest rank 의 P90 은 5개 미만에서 최댓값과 같아요 | 상수 하나 |
| D-4 | 로그는 기본 워크트리(`git worktree list` 의 첫 항목)에서 읽어요 | 묶음 랜딩은 리더가 기본 워크트리에서 불러요 | 읽는 폴더를 바꿔요 |
| D-5 | 푸시는 `refs/remotes/<remote>/<통합 브랜치>` 의 reflog 에서 읽어요 | 랜딩 뒤의 원격 복사가 남기는 로컬 기록이에요. 원격에 묻지 않아요 | 항목을 빼요 |
| D-6 | SPEC-20261125-flow-measure 의 D-6("원장만 읽는다")을 이 구간들에 한해 바꿔요 | 구간의 끝이 git 과 로그에 있어요 | 이 SPEC 을 되돌려요 |

## Result

2026-11-29, head `dbe62c9ff2` 에서 AC 검증 명령을 적힌 그대로 슬롯(`--max 2`) 안에서 실행했어요. 각 필터는 테스트 1개를 골랐어요.

- AC-1: met — `landing_parts_of_a_batch` 1 passed, 12 skipped
- AC-2: met — `landing_parts_push` 1 passed, 12 skipped
- AC-3: met — `landing_parts_not_read` 1 passed, 12 skipped
- AC-4: met — `landing_parts_summary` 1 passed, 12 skipped
- AC-5: met — `landing_parts_from_a_linked_worktree` 1 passed, 12 skipped

맡긴 카드의 기준 1(다섯 구간)은 met 이 아니에요: 슬롯 대기와 테스트 시간이 기록되지 않아요(D-1, 기록은 따로 만든 카드).

### 바뀐 점

- RED 뒤 푸시 규칙을 좁혔어요. "랜딩 뒤 head 를 담은 첫 push" 는 fetch 로 먼저 들어왔거나 reflog 가 뒤에서 시작하면 다른 push 의 시각을 냈어요. 테스트가 그 경우 27초를 보여 줘 실패한 뒤 REQ-3 대로 고쳤어요.

### 이 저장소에서 한 번 돌린 값

`target/debug/moai-cli flow-measure --project . --hours 12 --now 1795944819`(2026-11-29T09:33:39Z, head `dbe62c9ff2`, 읽기 전용). 창 안 랜딩 18건이에요.

| 구간 | 표본 | P50 | P90 |
| --- | --- | --- | --- |
| `join` | 10 | 2612 s | 6264 s |
| `check` | 9 | 1165 s | 1503 s |
| `preflight` | 9 | 11 s | 19 s |
| `ledger_write` | 18 | 0 s | 1 s |
| `push` | 18 | 6 s | 21 s |
| `slot_wait`, `test` | 0 | 못 읽음 | 못 읽음 |

- `join`·`check`·`preflight`·`ledger_write` 를 모두 읽은 9건은 합이 `pass_to_landed_sec` 와 같아요.
- 못 읽은 값: `join` 8건(조인 커밋 없음 7, 순서 어긋남 1), `check` 9건(조인 커밋 없음 7, 덮는 PASS 로그 없음 2), `preflight` 9건(덮는 PASS 로그 없음).
- 로그는 기본 워크트리의 `target/land-batch/` 만 읽어요. 다른 워크트리에서 돌린 묶음의 로그와 지워진 로그는 표본에 없어요.
