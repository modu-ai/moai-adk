---
id: SPEC-20261211-land-batch-triage
title: "랜딩 묶음 조인이 실패하면 실패한 테스트로 원인 head를 먼저 가려요"
status: approved
approval: {by: user, at: 2026-12-11, basis: "USER-DECISION C-989 노트 14542 — 사용자가 리더 채팅에서 직접 승인(결정 로그 226, revision 3 승인 225를 대신), 리더가 head 2c1625b7d4에서 moai spec show의 digest를 직접 읽어 확인", digest: "sha256:1dce05880e355abe66ec6ea26caa1f41e43bae45b05b5bca3502c27fd634817e"}
revision: 4
created: 2026-12-11
parent: null
---

# 랜딩 묶음 조인이 실패하면 실패한 테스트로 원인 head를 먼저 가려요

## Intent

`moai card land-batch`의 조인 검사가 실패하면 오늘은 head 집합을 반으로 자르며 매번 선택 대상 전체를 처음부터 다시 돌려요. 묶음 99(2026-12-11 03:41~05:50 KST)는 검사 실행 9번에 2시간 9분이 걸려 1장만 랜딩했고(`target/land-batch/5392ce2a8bd7-1` ~ `b15b7ed251a7-9`), 묶음 100도 조인 검사 실패 뒤 2시간 넘게 같은 길을 갔어요. 원인은 셋이에요.

1. 오늘의 의심 head 추정(`check::suspect_of`)은 실패한 테스트가 가리키는 파일의 주인이 head 하나일 때만 돼요. 묶음 99 첫 실행의 실패 3개(`cli_success_terminal`, `go_mcp_cli`, `update_screen_words_cli`)는 head 둘의 파일이라 추정이 비었고, 둘이 함께일 때만 나는 실패(C-949 × C-943)는 파일로는 어느 head 탓인지 알 수 없어요. 그래서 절반 자르기로 갔어요.
2. 기계 상태 때문에 난 실패가 head의 잘못으로 읽혀요. 실행 2·6·7·8·9의 실패는 전부 `audit_prep_cli` 테스트(여러 개)였고 메시지는 `free disk under the floor: limit 10 percent, free 9 percent`였어요(`b15b7ed251a7-9-failed/07-test.log`). head의 변경과 무관한데 이 실패가 head 하나만의 실행(실행 6·8·9)에서도 나서 세 head가 모두 "check_failed: the check exited 1 on the join of this head alone"로 떨어졌고, 그중 C-963은 그 실행의 실패가 기계 상태뿐이었어요.
3. 절반 자르기의 각 실행은 head 집합의 델타 전체를 한 자리에서 차례로 돌려요(실행당 약 10~20분).

바꿀 것은 원인 가리는 순서예요. 조인에서 실패한 테스트의 파일이 head 하나의 것이면 오늘처럼 그 head를 빼고 한 번 검사하고, 아니면 실패한 테스트가 속한 대상만 head 하나씩(필요하면 두 개씩)의 조인에 돌려 원인 head를 가리고, 그 probe들은 배치의 한 워크트리에서 head를 옮겨 가며 차례로 돌려 빌드를 이어 써요(중첩 실행은 배치의 slot 하나를 함께 쓰므로 워크트리를 나누면 처음부터 빌드만 더해요). 남은 head의 랜딩 근거는 오늘과 같은 검사 세트가 덮어요: probe는 어떤 head의 랜딩 증거도 되지 않아요.

## Docs

랜더·리더: 조인 검사가 실패하면 답변의 `runs[*].triage`가 실패한 테스트, 기계 상태 때문에 난 것으로 읽은 테스트, head별 probe 결과와 걸린 시간을 보여줘요. 떨어진 head의 `dropped` 이유가 `check_failed_alone`(그 head만으로 실패한 테스트 이름) 또는 `check_failed_together`(어느 head와 함께일 때 실패한 테스트 이름)로 구체적이에요. 기계 상태 실패만 있으면 head를 떨어뜨리지 않고 `stopped.code = check_environment`로 멈춰요. 예: 디스크가 문턱 아래면 `stopped: check_environment`와 해당 테스트·메시지가 답변에 있고 묶음은 아무것도 랜딩하지 않아요. 개념: `skills/moai/references/flows/next-flow.md`의 랜딩 묶음 절.

## Non-goals

- 랜딩 근거를 줄이지 않는다: probe는 실패한 테스트의 대상만 돌려서 랜딩 증거가 아니고, 랜딩하는 head 집합은 `SPEC-20261210-land-delta`의 규칙(주기마다 전체 세트, 아니면 수신증이 덮지 않은 델타)의 조인 검사를 통과해야 해요.
- 실패한 테스트만 돌려서 랜딩하지 않는다.
- 델타·수신증·주기 규칙, `card land`·`card land-sync`의 검사, 릴리스 CI의 전체 세트는 바꾸지 않는다.
- 테스트 재시도(`--retries 2`)와 flaky 판정은 바꾸지 않는다.
- 기계 상태 실패를 테스트에서 걸러내거나 PASS로 세지 않는다: 멈출 뿐이에요.
- 오늘의 `suspect_of`·절반 자르기를 지우지 않는다: probe를 못 돌릴 때와 확인 실행이 실패할 때의 대체 경로로 남겨요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a join check fails and its test logs name the failing tests, the batch shall sort each failing test as a machine failure or a head failure before it drops or re-checks anything. · failure: none — the sorting is the outcome and an unreadable log takes the fallback of REQ-9.
- REQ-2: When every failing test of the join check carries the disk-floor refusal text `free disk under the floor` in its output, the batch shall stop with `stopped.code` = `check_environment`, name those tests and the text, and drop and land no head.
- REQ-3 (REQ-2): IF some failing tests carry that text and others do not, THEN the batch shall list the machine failures in the run's `triage.machine` and use only the other failing tests to name a head.
- REQ-4: When failing tests remain as head failures, each of them belongs to a test file of the join, and the one-head suspect of REQ-13 names no head, the batch shall run the test targets of those tests, and only those, on the join of each moving head alone before the halving of the set.
- REQ-5 (REQ-4): IF a probe cannot run or its log cannot be read, THEN the batch shall take the fallback of REQ-9 and say so in `triage.fallback`.
- REQ-6: When a head's own probe fails a test that failed on the join, the batch shall drop that head with the reason `check_failed_alone` and the failing tests, and run no further single-head check for it. · failure: none — a drop only declines to land the head and the head can be submitted again.
- REQ-7: When no single-head probe fails a test that failed on the join, the batch shall run the same targets on the join of each pair of remaining heads and drop the later head of the leader's given order of each failing pair with the reason `check_failed_together`, naming the earlier head and the tests.
- REQ-8 (REQ-7): IF no pair fails either, THEN the batch shall take the fallback of REQ-9 and say so in `triage.fallback`.
- REQ-9: When the triage names no head, or a failing test belongs to no test file of the join, the batch shall continue with the halving of the set that holds today (SPEC-20261206-batch-landing-reuse REQ-12). · failure: none — the rule that holds today is the outcome.
- REQ-13: When every failing test of the join check belongs to a test file that exactly one moving head changed, the batch shall check the set without that head once and drop that head with the reason `suspect_check_failed`, as it does today, with no probe before it. · failure: none — the rule of SPEC-20261206-batch-landing-reuse REQ-11 to REQ-13 stays as it is, and a set that still fails without the suspect is halved.
- REQ-10: When heads remain after the drops, the batch shall run the join check of the remaining set by the rule of `SPEC-20261210-land-delta` before it lands any of them. · failure: none — a failure of that run drops or halves by REQ-9 as before.
- REQ-11: When more than one probe is due, the batch shall run them one after another in its own private worktree, which each probe moves to its join so that the build folder carries over. · failure: none — a nested run shares the one heavy slot of the batch, so a second worktree adds a cold build and no capacity.
- REQ-12: The batch shall record in the run row of the answer the failing tests, the machine failures, each probe's head or pair, its exit and its failing tests, and the seconds the triage took. · failure: none — the record is the outcome.

## Acceptance

- AC-1 (REQ-1, REQ-2): 조인 검사의 실패 테스트가 전부 `free disk under the floor` 출력을 가지면 묶음이 head를 떨어뜨리지 않고 아무것도 랜딩하지 않은 채 `check_environment`로 멈추며 그 테스트와 문구를 답변에 적어요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_machine_failure_only_stops_and_drops_nothing)'`
- AC-2 (REQ-3): 기계 상태 실패와 head 실패가 섞이면 기계 실패는 `triage.machine`에 있고 head를 고르는 데 쓰이지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_mixed_failures_name_a_head_from_the_head_failures_only)'`
- AC-3 (REQ-4, REQ-6): head 4개 중 1개만 제 조인에서 실패하는 묶음에서 probe가 그 head를 `check_failed_alone`으로 떨어뜨리고 probe에 돌린 대상은 실패한 테스트의 대상뿐이에요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_probe_drops_the_one_head_that_fails_alone)'`
- AC-4 (REQ-7): 어느 head 하나로는 통과하고 둘이 함께일 때만 실패하면 순서가 뒤인 head가 `check_failed_together`로 떨어지고 앞선 head가 이유에 있어요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_pair_failure_drops_the_later_head_and_names_the_earlier)'`
- AC-5 (REQ-10): 남은 head는 probe가 아니라 조인 검사 실행 뒤에야 랜딩하고, 그 실행은 델타 규칙의 대상 집합을 돌려요(probe의 대상 집합만이 아니에요) · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_survivors_land_only_after_the_set_check_of_the_delta_rule)'`
- AC-6 (REQ-5, REQ-8, REQ-9): probe를 못 돌리거나 짝도 통과하면 오늘의 의심 head 추정과 절반 자르기가 그대로 돌아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_falls_back_to_halving_when_no_probe_names_a_head) or test(card_land_batch_cli::split_a_failing_head_is_found_by_halving_and_the_others_land)'`
- AC-7 (REQ-11, REQ-12): probe가 여럿이면 배치의 한 워크트리에서 차례로 돌고(probe마다 다른 작업 폴더를 만들지 않아요) 답변의 `triage`가 기록한 값(실패 테스트·probe별 종료·걸린 초)을 담아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli::triage_probes_run_one_after_another_in_the_batch_worktree_and_the_answer_records_them)'`
- AC-8 (REQ-10, REQ-13): 기존 묶음 테스트(의심 head 추정의 `suspect_*` 포함)가 수정 없이 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land_batch_cli) or test(card_land_boundary_cli)'`
- AC-9 (REQ-11, REQ-12): 묶음 99와 같은 모양(head 4개, 그중 둘이 함께일 때만 실패하는 짝과 단독 실패 1개)에서 전후 걸린 시간을 재서 SPEC Result에 적어요 · verify: `manual: SPEC Result의 측정표(전: 묶음 99의 실행 9번 2시간 9분, 후: 같은 픽스처의 triage 초와 확인 실행 초)가 있고 후가 전보다 짧다`

## Scope

- write: `src/card/land/batch.rs`(실패 뒤 분기, 확인 실행, 대체 경로), `src/card/land/check.rs`(실패 테스트 분류, probe 대상 계산), `src/card/land/batch/triage.rs`(새 파일: probe 실행과 결과), `src/card/land.rs`(모듈 선언·답변 필드), `tests/card/card_land_batch_cli.rs`(AC 테스트와 픽스처), `tests/fixtures/land_boundary/`(골든이 바뀔 때), `skills/moai/references/flows/next-flow.md`(랜딩 묶음 절)
- read-only: `src/check_affected.rs`(Selection·좁힌 실행), `src/heavy_slot.rs`(자리 얻기), `src/card/land/receipt.rs`·`runner_row.rs`(수신증 판독), `tests/audit_prep_cli.rs`(기계 상태 문구의 출처)
- forbidden: 테스트 삭제·skip, probe 결과로 랜딩, 델타·수신증·주기 규칙의 변경, `CLAUDE.md`, 릴리스 워크플로, 공유 파일(`src/lib.rs`·`src/help.rs`·`src/profile.rs`·`tests/areas.toml`·`src/ops/card.rs`)은 필요하면 `card line-lease`로만

## Plan

1. SPEC 커밋(이 파일) → 승인 요청(digest) → 승인 대기. 승인 전 구현 커밋 없음.
2. `check.rs`: 실패한 테스트 목록에서 기계 상태 실패를 나누는 읽기 함수(로그의 해당 테스트 출력에서 `free disk under the floor`를 읽어요)와, 실패한 테스트의 대상(바이너리 이름)을 `Selection`으로 만드는 함수.
3. `batch/triage.rs`: head 하나·두 개의 조인에 실패한 테스트의 대상만 고른 `Selection`으로 델타 실행 경로를 돌리는 probe(배치의 개인 워크트리를 조인으로 옮겨 가며 차례로; 이 파일이 프로세스를 직접 띄우면 랜딩 경계 스캔이 막아요), 결과를 `triage` 기록으로.
4. `batch.rs`: 검사가 실패하면 기록과 분류 → 기계 실패만이면 `check_environment`로 멈춤 → 의심 head 하나가 가려지면 오늘 그대로(REQ-13) → 아니면 probe → 떨어뜨림 → 남은 집합의 확인 실행(오늘의 델타 규칙) → head를 못 가리면 오늘의 절반 자르기.
5. `tests/card/card_land_batch_cli.rs`: AC-1~AC-7 테스트(가짜 검사 프로그램이 head 조합별로 실패하게 만든 임시 프로젝트)와 증거 가드의 guard-mutant.
6. 같은 묶음 모양 픽스처로 전후 시간 측정 → SPEC Result.
7. `cargo fmt --all` → `moai check affected --card` 맨 채로 → SPEC Result → `card submit`.

## Risks

- probe는 대상 일부만 돌리므로 "head 하나로 통과"는 그 head가 안전하다는 증거가 아니에요: 그래서 probe는 떨어뜨리는 데만 쓰고 랜딩 근거는 남은 집합의 확인 실행이 맡아요(REQ-10).
- 기계 상태 문구가 바뀌면 분류가 비어요: 그 경우 오늘의 경로로 가고(REQ-9) 틀린 head를 떨어뜨리는 일은 오늘과 같아요. 문구는 `tests/audit_prep_cli.rs`가 보는 제품 메시지를 한 곳에서 읽어요.
- probe는 델타 실행 경로를 지나므로 fmt·clippy 같은 단계와 라이브러리 단위 테스트도 함께 돌아요(좁혀지는 것은 테스트 대상 파일뿐이에요): 한 probe가 전체 검사보다 짧지만 `cargo nextest` 한 번보다는 길어요. 그래서 probe는 의심 head 추정이 head를 못 가릴 때만 돌아요(REQ-4, REQ-13). 측정은 AC-9.
- 짝 probe는 조합이 늘면 비싸요: head는 최대 4개라 짝은 6개이고 3개 이상이 함께일 때만 나는 실패는 대체 경로로 가요(REQ-8).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | probe는 실패한 테스트가 속한 대상 전체(바이너리)를 돌린다: 테스트 이름 필터가 아니라 `Selection`의 대상 | 델타 실행이 이미 쓰는 좁힌 `Selection` 경로를 그대로 쓰고 새 필터 코드가 없어요; 대상 하나는 몇 초~몇 분이에요 | 이름 필터로 줄이면 더 빠르지만 테스트 이름 파싱이 새 위험이에요 |
| D-2 | 짝 실패는 리더가 준 순서의 뒤 head를 떨어뜨린다 | 순서는 리더의 우선순위이고 규칙이 결정적이에요; 앞 head가 랜딩해야 뒤 head가 새 팁에서 다시 제출돼요 | 규칙을 "변경 파일이 실패 테스트와 가까운 쪽"으로 바꿀 수 있지만 추정이 늘어요 |
| D-3 | 기계 상태 실패는 head를 떨어뜨리지 않고 묶음을 멈춘다(`check_environment`) | 묶음 99에서 C-963은 디스크 문턱 실패만으로 "단독 실패"로 떨어졌어요; 멈추면 아무것도 잃지 않고 리더가 환경을 고친 뒤 다시 돌려요 | 대신 같은 검사를 한 번 더 돌리면 시간이 오늘만큼 들어요 |
| D-4 | 오늘의 의심 head 추정과 절반 자르기는 남긴다(revision 3: 의심 head 추정은 triage 앞에, 절반 자르기는 뒤에) | 추정이 head를 가리면 검사 한 번이 곧 남은 집합의 확인 실행이라 probe보다 싸요; 절반 자르기는 probe가 head를 못 고르는 경우(3개 이상이 함께, 읽을 수 없는 로그)의 안전망이에요 | 대체 경로가 한 번도 안 쓰이면 따로 지워요 |
| D-5 | probe 결과는 떨어뜨리는 데만 쓰고 랜딩 근거로 쓰지 않는다 | 사용자 지시(게이트를 약하게 하지 않는다)와 `SPEC-20261210-land-delta`의 증거 규칙 | 없음(이 규칙은 풀지 않아요) |
| D-6 | probe는 배치의 한 워크트리에서 차례로 돌린다(revision 2; revision 1은 동시 실행) | `heavy_slot` REQ-5: 중첩 호출은 바깥 slot을 재사용해서 배치 아래의 probe는 새 slot을 못 얻고, 워크트리를 나누면 처음부터 빌드만 더해요(리더 결정 (a), C-989 노트 14492) | 별도 SPEC으로 배치가 slot을 놓고 probe마다 slot을 자식 프로세스로 잡는 구조를 만들 수 있어요 |
| D-7 | 의심 head 추정(REQ-13)이 head를 가리면 probe 없이 오늘 그대로 간다; triage는 추정이 head를 못 가릴 때만(revision 3) | 카드 검사가 기존 `suspect_*` 테스트 2개에서 실패했어요: probe를 먼저 두면 의심 head가 분명한 경우에도 검사가 2번에서 6번으로 늘고 AC-8이 깨져요(리더 결정 (a), C-989 노트 14537) | probe를 먼저 두고 `suspect_*` 테스트의 기대를 고칠 수 있지만 SPEC-20261206 REQ-13의 "검사 두 번" 보장이 사라져요 |
| D-8 | 실패한 테스트가 속한 파일을 못 찾으면 probe 없이 오늘의 절반 자르기로 간다(revision 4) | 기존 `suspect_a_log_that_names_no_file_halves_the_set_as_before`가 "파일이 없는 로그는 추정이 아니고 절반 자르기"를 못 박고 AC-8이 수정 없이 통과를 요구해요; triage가 쓰는 파일 있는 경우(어느 head도 안 바꾼 파일, 여러 head가 바꾼 파일)는 그대로 남아요 | 파일 없는 경우에도 probe를 돌리고 그 테스트의 기대를 고칠 수 있지만 SPEC-20261206 REQ-12가 바뀌어요 |

## Interview

- Q1: 병목이 랜딩 로직인가? → A: 조인 실패 뒤의 재검사 순서가 병목이에요. 묶음 99는 실행 9번 중 실패 원인이 head인 것은 첫 번째·네 번째·다섯 번째 실행뿐이고 나머지(2, 6~9)는 디스크 문턱이라는 기계 상태 실패였어요(위 Intent의 측정).
- Q2: 이 설계를 승인할 것인가? → A: (사용자 결정 대기: 리더가 digest를 읽고 사용자에게 물어요.)

## Result

작성: 2026-12-11 14:10 KST (agent-eve). 구현 head `2fd70ec450`(SPEC revision 3 승인 `f14b6549ee` 위, revision 4 문구는 `2c1625b7d4`).

바뀐 곳
- `src/card/land/check.rs`: 실패 출력 읽기(`failure_text`), 기계 상태 실패 분류(`machine_failures`, 문구 `free disk under the floor`), probe 대상 이름(`probe_targets`), 실패한 테스트의 파일 유무(`every_test_has_a_file`). 단위 테스트 3개.
- `src/card/land/batch/triage.rs`(새 파일): head 단독 probe, 짝 probe, 결과 기록(`triage`).
- `src/card/land/batch.rs`: 조인 검사 실패 뒤의 분기. 순서: 기계 상태만이면 `check_environment` 정지 → 의심 head 하나가 가려지면 오늘 그대로(REQ-13) → 실패한 테스트가 모두 파일이 있으면 probe(REQ-4) → head를 못 가리거나 파일 없는 테스트면 오늘의 절반 자르기(REQ-9). probe는 직접 `cargo`를 띄우지 않고 델타 검사 경로를 좁힌 `Selection`으로 돌려요(랜딩 경계 스캔이 랜딩 파일의 프로세스 실행을 막아요).
- `tests/card/card_land_batch_cli.rs`: AC-1~AC-7 테스트 7개(가짜 검사 프로그램, 모든 head가 같은 `tests/card/shared.rs`를 더해 한 head의 파일이 아니게 해요).

검증(heavy slot 안에서 실제로 실행한 것)
- `cargo nextest run --locked --offline --lib --test card --test landcore_boundary_scan -E 'test(card_land_batch_cli) or test(card_land_boundary_cli) or test(suspect_tests) or test(landing_files_start_no_process)'` — 구현 head 코드로 97개 모두 통과(AC-8: 기존 `suspect_*`·`split_*` 포함 수정 없이).
- 첫 카드 검사(head `d049865d2d`)는 4개 실패(경계 스캔 1, `suspect_*` 2, `card_land_boundary_cli` 1)였고 위 수정으로 모두 고쳤어요. 그 head는 증거가 아니에요.
- 새 가드 테스트의 뮤턴트(구현 head 이전 `2677a4e4cf`에서 두 개를 한 번에 적용해 각 테스트를 따로 읽음; 두 가드 줄은 그 뒤로 그대로예요): 기계 상태 정지 조건을 `false &&`로 막으면 `triage_machine_failure_only_stops_and_drops_nothing`이, 짝 실패에서 뒤 head 대신 앞 head를 떨어뜨리면 `triage_pair_failure_drops_the_later_head_and_names_the_earlier`가 실패해요(둘 다 exit 100). 되돌린 뒤 작업 트리는 커밋과 같았어요.
- 카드 검사(`check affected --card`) 결과는 READY 노트가 인용해요.

AC-9(전후 시간) — 일부만 잰 상태예요
- 전(측정): 묶음 99는 03:41~05:50 KST 2시간 9분, 검사 실행 9번(실행당 약 14분), 그중 5번(2, 6~9)이 `audit-prep` 디스크 문턱 같은 기계 상태 실패였고 C-973 하나만 랜딩했어요.
- 후: 기계 상태만의 실패는 이제 첫 실행 뒤 멈춰요(14분 안팎). 파일이 둘 이상의 head에 걸린 실패(묶음 99의 모양)는 head마다 좁힌 델타 probe로 가려요. probe 한 번은 fmt·clippy와 라이브러리 단위 테스트를 함께 돌려서 전체 검사보다는 짧고 `cargo nextest` 한 번보다는 길어요. 이 경로의 probe 시간은 재지 않았어요. 앞서 `update_screen_words_cli` 바이너리 하나를 직접 돌린 6분(그중 테스트 42초, 부하 30 안팎, 처음부터 빌드)은 이 경로의 시간이 아니에요.
- not_run: 실제 `land-batch`를 같은 모양으로 처음부터 끝까지 돌려 전후를 직접 잰 실험(카드를 실제로 랜딩하게 되고 리더의 slot을 오래 점유해서). 가짜 검사 프로그램으로는 호출 횟수만 확인했어요: head 4개 중 1개가 단독 실패하면 조인 1번, probe 4번, 생존 head 검사 1번이에요.

알려진 틈
- 한 head의 조인에 실패한 테스트의 바이너리가 아직 없으면(다른 head가 추가한 바이너리) 그 probe는 head를 지목하지 못해요. 이름이 안 나온 경우 오늘의 절반 자르기로 가므로 head를 잘못 떨어뜨리지는 않아요.
- 실패한 테스트가 라이브러리·`bin` 단위 테스트이면 probe는 대상 이름이 없고(모든 검사가 이미 그 테스트를 돌려요) head 단독 probe가 같은 실패를 그대로 재현해요.
- `skills/moai/references/flows/next-flow.md`(랜딩 묶음 절)는 바꾸지 않았어요: 템플릿과 소스 매니페스트(공유 파일)에 묶여 있어서 이 카드의 범위 밖 작업이 따라붙어요. 한 줄 보강이 필요하면 별도 카드가 맡아요.
