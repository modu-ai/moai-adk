---
id: SPEC-20261213-landing-pipeline-waste
title: "랜딩 게이트의 반복 실패를 줄이기"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "카드 결정 노트 15072와 결정 기록 321번(리더 기록): 2026-12-13 22:35 KST에 사용자가 리더 채팅에서 '추천안대로 승인'을 골랐어요. 레인은 옮기기 전에 head ca857bc554에서 moai spec show 로 같은 approval_digest 를 확인했어요. 레인은 그 선택을 직접 보지 않았고 노트를 옮겨 적었으며 승인을 스스로 정하지 않았어요."
  digest: "sha256:008faa9bf6f301f84e724baf491946e3dac4a5a95e0064152b4030c19a45f09c"
---

# 랜딩 게이트의 반복 실패를 줄이기

## Intent

2026-12-13 랜딩 게이트는 12번 중 9번 실패했고, 실패 run에만 약 4시간 50분이 들었어요(카드 `C-1077`). 원인 세 가지를 줄여요.

1. `card land-queue`는 게이트에서 떨어진 head를 기억하지 않아 같은 head가 다음 묶음에 다시 들어가요(`C-315`의 `selection_replay` 실패 6번).
2. `land-gate.yml`의 Linux job이 실패해도 Windows job(25~36분)이 끝날 때까지 기다려요.
3. `src/card`의 새 파일이 floor 분류 테스트 `card_floor_walk`를 거치지 않고 게이트까지 가면 묶음 전체가 빨개져요.

카드 본문의 사실 두 가지를 바로잡아요. run 49107901268의 floor walk 실패 파일은 `self_pull.rs`·`ended_holders.rs`가 아니라 `C-939` head `34e6385e3d`의 `src/card/review_brief.rs`였고, 그 head에는 floor walk 테스트 자체가 없었어요(`554ad59ddc`가 조상이 아니에요). 그리고 팁의 카드 검사는 `src/card` 새 파일에서 이미 `card_floor_walk`를 골라요. 그래서 (3)은 이 동작을 고정하는 테스트만 더해요.

## Docs

`card land-queue`는 게이트가 테스트 이름을 대며 떨어뜨린 head를 새 head가 올 때까지 묶음에서 빼고 `exceptions`에 `gate_red:`로 적어요. 손으로 하는 `card land-batch`는 그대로 그 head를 판정해요. `land-gate.yml`은 Linux job이 실패하면 run을 취소해요. 취소된 run의 Linux 실패는 로컬 검사로 넘어가지 않고 red예요.

## Non-goals

- 새 head 없이 `gate_red` 기록을 지우는 명령이나, 팁이 움직이면 자동으로 다시 넣는 규칙.
- Windows job이 먼저 실패할 때 Linux job을 취소하는 것.
- 테스트 이름이 남지 않는 red(Windows만 실패, `clippy`)를 기억하는 것.
- `card land`(head 하나 단독 랜딩)의 기록.
- triage 규칙 자체, `src/check_affected.rs`, `tools/repo_scans.json`의 변경.

## Interview

- Q1: `SPEC-20261213-landing-pipeline-waste` revision 1을 승인할까요? 리더 채팅의 질문이에요. Decisions 표의 D-1부터 D-7까지는 승인 대상에 든 추천안 그대로예요. -> A: '추천안대로 승인' (2026-12-13 22:35 KST, 결정 기록 321번, 노트 15072)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a batch drops a head for a failed join check that names at least one failing test other than a machine failure, the batch shall record a `card.gate_red` event with the card, the full head, the tests and the reason.
- REQ-2 (REQ-1): IF the failed check names no such test, THEN the batch shall record no `card.gate_red` event.
- REQ-3: IF every head of a probed set of two or more fails one test alone, THEN the batch shall leave that test out of each head's `card.gate_red` record.
- REQ-4: IF the `card.gate_red` event cannot be written, THEN the batch shall keep its result and name the failure in its answer.
- REQ-5: While the chosen head of a card has a `card.gate_red` event, `card land-queue` shall keep that head out of every group.
- REQ-6: While the chosen head of a card has a `card.gate_red` event, `card land-queue` shall list the card in `exceptions` with a reason that starts with `gate_red:`.
- REQ-7: When the chosen head of a card differs from every recorded head, `card land-queue` shall judge it as any other head. · failure: none — no record means today's behaviour
- REQ-8: The `card land-batch` command shall judge a named head regardless of `card.gate_red` events.
- REQ-9: When the `linux` job of the land gate fails, the workflow shall cancel the run from a job that runs no repository code. · failure: none — a refused cancel leaves the run to end `failure`, which the gate already reads as red
- REQ-10: The land gate workflow shall grant `actions: write` to the cancelling job only.
- REQ-11: The cancelling job shall have no `uses` step.
- REQ-12: When a cancelled run has a `linux` job that ended in failure, the landing gate shall answer red.
- REQ-13 (REQ-12): IF the jobs of a cancelled run cannot be read, THEN the landing gate shall answer red.
- REQ-14: The landing gate shall answer green only for a `success` run whose `linux` and `windows` jobs both succeeded.
- REQ-15: When a range adds or deletes a Rust file under `src/card`, the card selection shall plan the `card_floor_walk` library tests. · failure: none — this behaviour holds today and is only pinned

## Acceptance

- AC-1 (REQ-1, REQ-5, REQ-6): 테스트 이름을 대며 떨어진 head는 다음 큐에서 빠지고 `gate_red:`로 적혀요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_head_dropped_by_a_failed_check_is_not_queued_again -- --exact`
- AC-2 (REQ-7): 같은 카드의 새 head는 큐에 들어가요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_new_head_of_a_gate_red_card_is_queued -- --exact`
- AC-3 (REQ-2): 테스트 이름이 없는 실패는 기록하지 않아요 · verify: `cargo test --locked --offline --test card card_land_queue_cli::a_failure_that_names_no_test_is_not_remembered -- --exact`
- AC-4 (REQ-1, REQ-8): triage가 떨어뜨린 head가 기록되고, 손으로 하는 `land-batch`는 그 head를 다시 판정해요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::a_head_the_triage_drops_is_recorded_gate_red -- --exact`
- AC-5 (REQ-3): 모든 head가 혼자서 실패하는 테스트는 기록에 남지 않아요 · verify: `cargo test --locked --offline --test card card_land_batch_cli::a_test_every_head_fails_alone_records_no_gate_red -- --exact`
- AC-6 (REQ-4): 기록을 못 써도 batch 결과는 같고 실패가 답에 남아요 · verify: `cargo test --locked --offline --lib a_gate_red_record_that_cannot_be_written_is_named`
- AC-7 (REQ-9, REQ-10, REQ-11): 취소 job의 `needs`·`if`·권한·`uses` 없음·이름을 고정하고, 어긋난 사본은 거부해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::land_gate_stops_the_other_leg_when_linux_fails -- --exact`
- AC-8 (REQ-12, REQ-13, REQ-14): 취소된 run에서 Linux 실패나 읽을 수 없는 job은 red예요 · verify: `cargo test --locked --offline --lib card::land::ci_gate::tests::a_cancelled_run_after_a_red_linux_job_is_red -- --exact`
- AC-9 (REQ-9, REQ-10): 기존 워크플로 규칙 테스트가 통과해요 · verify: `cargo test --locked --offline --test card github_workflow_rules::`
- AC-10 (REQ-15): `src/card`의 새 파일과 삭제 파일이 `card_floor_walk`를 골라요 · verify: `cargo test --locked --offline --test check_affected_binary_tests a_new_or_deleted_src_card_file_selects_the_floor_walk -- --exact`
- AC-11 (REQ-8, REQ-14): 기존 랜딩 batch와 게이트 테스트가 통과해요 · verify: `cargo test --locked --offline --test card card_land_`

## Scope

- write: `src/card/land/batch.rs`
- write: `src/card/land/batch/gate_red.rs`
- write: `src/card/land/queue.rs`
- write: `src/card/land/ci_gate.rs`
- write: `.github/workflows/land-gate.yml`
- write: `tests/card/card_land_queue_cli.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `tests/card/card_land_gate_cli.rs`
- write: `tests/card/github_workflow_rules.rs`
- write: `tests/check_affected_binary_tests.rs`
- write: `.moai/specs/SPEC-20261213-landing-pipeline-waste/spec.md`
- read-only: `src/gate.rs`, `src/check_affected.rs`, `tools/repo_scans.json`

테스트는 임시 저장소·임시 HOME·대역 run source만 써요. 원격에 닿지 않아요.

## Plan

1. (3) AC-10을 먼저 더해요. 팁에서 이미 통과하니 뮤턴트(스캔 항목 제거)로 확인해요.
2. (1) `C-1071`(`batch.rs`)과 `C-1051`(`queue.rs`)이 랜딩된 팁에서 AC-1~6의 실패를 먼저 보고, `batch/gate_red.rs`를 더해 탈락 지점 세 곳에서 부르고 `queue.rs`가 읽게 해요.
3. (2) `C-926`(`land-gate.yml`, `github_workflow_rules.rs` 예약)이 랜딩된 뒤 AC-7·8의 실패를 먼저 보고, 워크플로에 `stop-on-red` job을 더하고 `ci_gate.rs`가 `cancelled`를 판정하게 해요.
4. 새 가드 테스트마다 뮤턴트를 확인하고 카드 체크를 돌려요.

## Risks

- 팁 자체가 빨갛거나 테스트가 플레이키하면 head 하나짜리 묶음에서 멀쩡한 head가 빠질 수 있어요. `exceptions`의 `gate_red:`에 테스트 이름이 보이고, 손으로 `land-batch`하면 랜딩돼요.
- 원인이 팁에서 고쳐져도 head가 그대로면 빠진 채예요. 다시 조인하면(새 head) 들어가요.
- 테스트 이름이 없는 red는 다시 들어와요.
- GitHub가 실제로 Windows job을 취소하는지는 첫 실제 red run에서만 볼 수 있어요.
- (1)은 green 팁에서 설치한 뒤부터 동작해요. 지난 실패는 채워 넣지 않아요.
- `actions: write`는 게이트 워크플로의 새 권한이에요. 조직 정책이 막으면 취소가 실패하고 지금과 같아져요.

## Decisions

승인 대상에 아래 추천안이 들어 있어요. 다른 선택이면 승인 전에 고쳐요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 저장소 코드를 돌리지 않는 별도 job `stop-on-red`에만 `actions: write`를 줘요. 승인된 `SPEC-20261212-land-gate-ci` REQ-12의 "모든 job read"를 이 job 하나에서 바꿔요 | run 취소 API는 `actions: write`가 필요해요([GitHub 문서](https://docs.github.com/en/rest/actions/workflow-runs)). 다른 안은 lander가 Linux 실패를 먼저 읽고 리더의 `gh`로 취소하는 것이고, 그러면 권한은 안 늘지만 기준 2의 "워크플로가 취소"를 바꿔야 해요 | job 삭제 |
| D-2 | Linux 실패만 Windows를 취소해요 | Windows 실패로 Linux를 끊으면 실패 테스트 목록과 receipt가 없어져요. 카드 문구("한 레그가 실패하면")보다 좁아요 | 양방향 취소 |
| D-3 | "head가 낸 실패"는 triage의 증거(head 하나, suspect, alone, together)와 테스트 이름이에요. 변경 경로의 파일 소유만 보지 않아요 | floor walk 테스트는 `src/gate.rs`에 있고 `C-939`는 그 파일을 고치지 않았어요. 소유만 보면 놓쳐요 | 파일 소유로 좁힘 |
| D-4 | 로컬 폴백 검사의 red도 같은 규칙으로 기록해요 | 같은 head가 다시 들어오는 낭비가 같아요 | 게이트 run만 기록 |
| D-5 | 새 head나 손으로 하는 `land-batch`만 풀어요 | 팁 기준으로 풀면 랜딩이 있을 때마다 다시 들어와요 | 키에 팁 추가 |
| D-6 | 취소된 run에서 Linux 실패나 읽을 수 없는 job은 red예요 | 로컬 폴백(Mac)은 Linux 전용 실패를 통과시켜 랜딩할 수 있어요 | 폴백으로 되돌림 |
| D-7 | (3)은 테스트 고정만 해요. `C-939`의 `review_brief.rs` 분류는 그 카드에서 해요 | 선택은 이미 동작하고, 실패 원인은 그 head의 낡은 베이스예요 | 선택 규칙 추가 |

## Result

첫 슬라이스(리더 지시, 2026-12-14): 커밋 `2f69ff0c8d`(AC-10 고정 테스트)와 `919783fa1e`(빨간 head 기억과 취소 판정)예요. 베이스는 `1c6db3461d`예요.

- 구현: REQ-1~8(`card.gate_red` 기록과 `land-queue`의 `gate_red:` 예외), REQ-12~14(Linux 실패 뒤 취소된 run은 red), REQ-15(고정 테스트). 재시도(`TRY n PASS`)로 통과한 테스트는 실패로 세지 않아요.
- 남음: REQ-9~11(`stop-on-red` job). 결정 337~339로 게이트 설계가 바뀌어 개정 2에서 다시 정해요. AC-7·AC-9는 이 슬라이스에 없어요.
- 게이트 경로의 `failed-tests.txt`는 `FAIL` 줄만 모아서, 재시도 통과 거름은 지금은 로컬 검사에서만 동작해요. 워크플로를 고칠 때 `TRY n PASS` 줄도 모아야 해요.
- 알려진 동작: 손으로 랜딩했지만 `review`에 남은 카드의 기록된 head는 `landed_open` 대신 `gate_red:`로 보여요. 탈락 판정(probe) 목록이 잘리면 적게 기록해요.
- docs-inbox 파일은 `/docs/`가 비공개라 커밋하지 않았어요(리더 결정).
- verify 명령, guard mutant, 카드 체크 결과는 카드의 READY 노트에 기록해요.
