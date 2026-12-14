---
id: SPEC-20261214-land-gate-precompile
title: "랜딩 게이트에 보내기 전에 조인을 로컬에서 컴파일하고, 같은 실패가 두 번 이어지면 큐가 멈춰요"
status: approved
revision: 1
approval: {by: user, at: 2026-12-14, basis: "사용자 결정(승인 권장안, 2026-12-14 17:50 KST; 리더 USER-DECISION 노트 15264, 결정 로그 2026-12-14 17:50 KST 행)", digest: "sha256:f9bc6538eb80b50ed81e45a5468313a6b8e2163dbbf464cbd41b95f19c6d43a7"}
created: 2026-12-14
---

# 랜딩 게이트에 보내기 전에 조인을 로컬에서 컴파일하고, 같은 실패가 두 번 이어지면 큐가 멈춰요

## Intent

2026-12-13 00:00부터 12-14 16:00 KST까지 랜딩 게이트 50회 중 26회가 실패했고, 그중 18회는 이미 아는 실패의 반복이었어요: 같은 컴파일 오류(`error[E0425]: cannot find value `pace``) 10회(한 번에 3~5번 연속 재전송), 같은 테스트(`check_affected_selection_replay`) 8회. 컴파일 오류는 맥에서 몇 분이면 잡히는데 약 38분짜리 게이트로 매번 확인했어요. 컴파일 오류는 실패한 테스트 이름을 남기지 않아서 배치가 집합을 반으로 줄여 가며 게이트를 다시 보냈고, 같은 테스트가 계속 실패하는데도 큐는 다음 라운드에 같은 방식으로 다시 보냈어요.

이 SPEC은 세 가지를 바꿔요.

1. 게이트에 `candidate/land-**`를 밀기 전에 조인 트리를 로컬에서 컴파일해요. 깨지면 밀지 않고 원인 head를 이름으로 알려요.
2. 게이트나 로컬 검사가 같은 실패(같은 테스트나 같은 컴파일 오류)로 연속 두 번 빨강이면 `land-queue`는 다시 보내지 않고 멈춰요. 이유와 "수정 카드를 열라"는 안내를 출력해요.
3. 배치의 분류에서 모든 head가 혼자서도 같은 테스트를 실패하면, 그 실패는 head의 것이 아니므로 아무도 떨어뜨리지 않고 멈춰요.

## Docs

랜딩을 돌리는 리더를 위한 것이에요. 큐가 보낸 조인이 컴파일되지 않으면 GitHub에 가지 않고 몇 분 안에 `check_failed`로 원인 카드와 첫 컴파일 오류가 나와요. 같은 실패로 게이트가 두 번 연속 빨강이면 `card land-queue`가 `stopped: repeated_failure`를 답하고 다시 보내지 않아요. 손으로 하는 `card land-batch`는 이 멈춤을 읽지 않아서 수정 카드의 랜딩은 막히지 않아요.

## Interview

- none: 초안을 쓸 때까지 사용자에게 물은 것은 없어요. 근거는 결정 로그 2026-12-14 17:35 KST 행(해결안 1·3)이에요. 선택지는 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- GitHub 쪽 워크플로, 샤딩, 캐시(다른 카드의 일).
- Windows 전용 컴파일 오류의 로컬 재현: 맥의 `cargo check`는 `cfg(windows)` 코드를 컴파일하지 않아요. 게이트가 잡고, 테스트 이름이 없으면 비교하지 못해요.
- 링크 오류, 테스트 실행(사전 컴파일은 타입 검사까지만 해요).
- `orchestrate`·`wait`·`health`의 큐 요약 표시 변경, 스킬 문서 변경(리더 쪽 후속).
- 실패한 head를 큐에서 빼는 기존 규칙(`gate_red`)의 변경.

## Requirements

- REQ-1: When a landing checks a join through the land gate, the checker shall compile the join in the batch's private worktree with `cargo check --all-targets --locked --offline` before it pushes `candidate/land-**`, under the slot the batch holds.
- REQ-2 (REQ-1): IF that compile ends with a compiler error, THEN the checker shall push nothing and return a failed run whose log holds the compiler output.
- REQ-3 (REQ-1): IF the compile cannot be judged (the tree has no `Cargo.toml` at its root, cargo cannot be started, or a failed run holds no compiler error line), THEN the checker shall write `precompile: not run: <why>` to the gate log and let the push go on as today.
- REQ-4: While a failed run is a failed precompile, the batch shall judge it like a failed local check: halve the set, compile each half before any push, and drop the head whose join alone does not compile as `check_failed: the join of this head alone does not compile: <first error line>`.
- REQ-5: When a head is dropped for a compile error, the batch shall record it in the `card.gate_red` row of the head with the entry `compile: <first error line>` in its tests, so `land-queue` keeps the head out until the card has a new head · failure: none — a row that cannot be written changes nothing else of the batch and is named in the answer, as every `card.gate_red` row.
- REQ-6: When the batch has checked a join (precompile, gate or local check), it shall append one `card.land_check` event, with no card, that holds the cards and heads of the set, how it was checked (`precompile`, `gate` or `local`), whether it ended `green` or `red`, and for a `red` the failure signatures: the failing tests as `<binary> <test>` (not machine failures, not tests a retry passed) or `compile: <first error line> (<file>)` · failure: none — a record that cannot be written changes nothing else of the batch and is named in the answer.
- REQ-7: When `card land-queue` runs and the two newest `card.land_check` events are both `red` and share a signature, it shall send no group and run no batch · failure: none — nothing runs, so nothing can fail.
- REQ-8: While `card land-queue` is stopped by REQ-7, its answer shall hold `stopped` with the code `repeated_failure`, the shared signatures, the time and cards of the two checks, and the next step `open a fix card for <signature>`; with `--preflight` the answer is the same and nothing is written.
- REQ-9: While the newest check recorded after those two events is `green`, or `red` without a signature shared with the one before, `card land-queue` shall send groups as before.
- REQ-10: The command `card land-batch` shall never read the stop of REQ-7, so a head named by hand is judged again.
- REQ-11: When the triage of a failed check of a set of two or more heads finds that each head fails the same failing test alone, the batch shall drop no head for that test · failure: none — the test stays a failure of the check and the rule of REQ-12 or today's halving holds.
- REQ-12 (REQ-11): IF every failing test of the check is of that kind, THEN the batch shall stop with the code `check_failed_everywhere`, naming the tests, and land nothing.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5): 일회용 저장소에서 두 head 중 하나가 빌드를 깨는 조인은 `candidate/land-**` 푸시 없이 로컬에서 거절되고, 답이 원인 카드와 첫 컴파일 오류를 이름으로 대고, 나머지 head는 게이트로 가요. Cargo.toml이 없거나 cargo가 시작되지 않거나 컴파일러 오류 줄이 없으면 `precompile: not run`이 로그에 남고 푸시는 그대로예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_precompile_)'`
- AC-2 (REQ-6, REQ-7, REQ-8, REQ-9, REQ-10): 같은 테스트나 같은 컴파일 오류로 연속 두 번 빨강이면 `land-queue`가 그룹을 보내지 않고 `repeated_failure`와 이유를 출력해요. 서로 다른 실패 사이, 또는 사이에 초록이 있으면 멈추지 않고, `--preflight`는 아무것도 쓰지 않으며, `card land-batch`는 멈춤을 읽지 않아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_repeat_)'`
- AC-3 (REQ-11, REQ-12): 모든 head가 혼자서도 같은 테스트를 실패하는 조인에서 배치가 아무도 떨어뜨리지 않고 `check_failed_everywhere`로 멈춰요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_shared_failure_)'`
- AC-4 (REQ-1, REQ-2, REQ-6): 기존 랜딩 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land) or test(land_join_place_cli::) or test(boundary_world) or test(land_queue)'`
- AC-5 (REQ-1, REQ-2): 이 저장소의 일회용 복제본에서 한 줄을 깨뜨려(`error[E0425]`) `cargo check --all-targets --locked --offline`을 돌리면 컴파일러 오류 줄과 exit 101이 나오고, 같은 복제본에서 차가운 빌드와 따뜻한 빌드의 걸리는 시간을 재서 기록해요 · manual: 실행 명령, 두 시간, 오류 줄

## Scope

- write: `.moai/specs/SPEC-20261214-land-gate-precompile/spec.md`
- write: `src/card/land/batch.rs`, `src/card/land/batch/triage.rs`, `src/card/land/batch/gate_red.rs`, `src/card/land/queue.rs`, `src/card/land/ci_gate.rs`
- write: `src/card/land/batch/precompile.rs`, `src/card/land/batch/land_check.rs` (새 파일)
- write: `tests/card/main.rs` (새 테스트 모듈 등록), `tests/card/land_precompile_cli.rs`, `tests/card/card_land_queue_cli.rs`, `tests/card/card_land_batch_cli.rs`, `tests/card/card_land_gate_cli.rs`, `tests/card/card_land_boundary_cli.rs`, `tests/fixtures/land_boundary/land_sync_git_calls.txt` (사전 컴파일의 git 호출 순서와 검사 이벤트를 못박은 곳만, 단언 의도는 그대로)
- read-only: `src/card/land.rs`, `src/card/land/check.rs`, `src/card/ci_check.rs`, `src/ledger/open.rs`, `src/ledger/schema.rs`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, 게이트·검사 단계의 축소, `.github/` 워크플로, 원격 설정, Docker

## Plan

1. RED: `land_precompile_`, `land_repeat_`, `land_shared_failure_` 테스트를 먼저 쓰고 실패를 기록해요.
2. `precompile.rs`: 조인 트리의 `cargo check --all-targets --locked --offline`을 비공개 워크트리에서 돌리고, 컴파일러 오류 줄(`error[E…]`, `error:`)을 첫 오류 줄과 파일로 읽어요. `run_gated`가 푸시 전에 부르고, 실패하면 게이트 없이 실패한 실행으로 돌려줘요.
3. `land_check.rs`: `card.land_check` 이벤트를 쓰고 읽어요. 배치 루프가 검사마다 한 줄 쓰고, `queue.rs`가 가장 새 두 줄로 멈춤을 판단해요.
4. `triage.rs`: 혼자서도 모든 head가 실패하는 테스트를 떨어뜨림에서 빼고 전부 그런 경우 멈춰요.
5. AC 테스트, 카드 체크(GitHub), guard mutant, 위험 경로, AC-5 실측을 돌려요.

## Risks

- 사전 컴파일은 비공개 워크트리의 첫 빌드가 차가워서 몇 분 걸려요(AC-5가 잰 값을 Result에 적어요). 게이트 한 번(약 38분)과 비교하면 짧지만, 모든 조인에 더해져요. 같은 배치의 다음 조인은 같은 워크트리를 옮겨 써서 따뜻해요.
- `cargo check --all-targets`는 타입 검사까지만 해서 링크 오류와 `cfg(windows)` 컴파일 오류는 못 잡아요. 그런 실패는 오늘처럼 게이트가 잡아요.
- 같은 실패 판정은 시그니처 한 줄이라도 겹치면 같다고 봐요. 서로 다른 head가 우연히 같은 플레이키 테스트를 실패하면 큐가 멈추지만, 손으로 하는 `card land-batch`와 다음 비빨강 기록이 풀어 줘요.
- 큐가 멈춘 동안 수정 카드는 `card land-batch`로 손수 랜딩해야 해요. 큐가 자동으로 풀리지는 않아요.
- 공유 파일 겹침: 랜딩 검사 환경 SPEC(`SPEC-20261214-land-check-environment`)이 같은 `batch.rs`를 바꿔요. 이 브랜치는 그 head 위에서 시작했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 사전 컴파일은 `cargo check --all-targets --locked --offline`이에요. | 카드는 "테스트 바이너리 포함 컴파일"을 말해요. `--all-targets`는 테스트 타깃까지 타입 검사해 오류 10회 모두를 잡고, 221개 테스트 바이너리를 링크하지 않아서 `cargo test --no-run`보다 빨라요. | 대안 A: `cargo test --no-run`(링크 오류까지 잡지만 더 느려요). 대안 B: `cargo check --lib`(테스트 타깃 오류를 놓쳐요) |
| D-2 | 컴파일러 오류 한 줄이 시그니처예요: `compile: <첫 error 줄> (<파일>)`. 파일은 `--> 경로:줄:열`의 경로예요. | 같은 오류 문구가 다른 파일이면 다른 실패예요. 줄 번호는 조인마다 달라질 수 있어서 뺐어요. | 대안: 오류 문구만(파일 무시). 대안: 컴파일러 출력 전체의 해시(조인마다 달라서 반복을 못 잡아요) |
| D-3 | 멈춤은 가장 새 두 검사 기록만 읽어요(상태 파일 없음). 간격 사이에 초록이나 다른 실패가 있으면 풀려요. | 새 상태를 만들면 풀리는 규칙이 하나 더 생겨요. 기록이 있으면 멈춤은 계산 결과예요. | 대안: 연속 세 번. 대안: 시간 창(예: 2시간 안의 같은 실패) |
| D-4 | `card.land_check`는 카드 없는 프로젝트 이벤트예요. | `event.card_id`가 NULL이 될 수 있고, 한 검사가 여러 카드의 조인이기 때문이에요. | 대안: 카드마다 한 줄 |
| D-5 | 사전 컴파일이 실패해도 그 검사를 `card.land_check`에 `precompile`로 적어요. | 큐가 멈추는 일의 하나가 같은 컴파일 오류의 반복이고, 사전 컴파일에서 잡혀도 반복이면 같은 신호예요. | 대안: 게이트 실행만 적어요 |

## Result

구현 결과 (2026-12-14, 측정은 아래 명령 그대로 실행):

- 사전 컴파일(REQ-1~REQ-5): `src/card/land/batch/precompile.rs`가 게이트 경로의 `run_gated`에서 `ci_gate::attempt` 앞에 `cargo check --all-targets --locked --offline`을 조인의 비공개 워크트리에서 돌려요. 컴파일 오류가 있으면 푸시 없이 실패 실행을 돌려주고, 판단할 수 없는 경우(루트 `Cargo.toml` 없음, cargo 시작 불가, 오류 줄 없는 실패)는 게이트 로그에 `precompile: not run: <why>`를 쓰고 게이트로 넘어가요. 머리 하나만으로도 컴파일이 깨지면 `check_failed: the join of this head alone does not compile: <첫 오류 줄>`로 빼고 `card.gate_red`에 `compile: <첫 오류 줄>`을 남겨요.
- 검사 기록과 멈춤(REQ-6~REQ-10): `land_check.rs`가 검사마다 카드 없는 `card.land_check` 이벤트를 쓰고, `queue.rs`가 최신 두 기록이 모두 빨강이고 서명이 겹치면 `repeated_failure`로 멈춰요(`--preflight`도 같은 답, 쓰기 없음). `card land-batch`는 읽지 않아요.
- 같은 실패 묶음(REQ-11, REQ-12): `triage.rs`가 모든 머리가 혼자서도 같은 테스트에 실패하면 그 테스트를 머리 탓으로 돌리지 않고, 그것뿐이면 `check_failed_everywhere`로 멈춰요.
- 테스트: AC-1 `test(land_precompile_)`, AC-2 `test(land_repeat_)`, AC-3 `test(land_shared_failure_)`, AC-4 기존 `test(card_land) or test(land_join_place_cli::) or test(boundary_world) or test(land_queue)`를 한 번에 돌려 391개 전부 통과(exit 0). 라이브러리 `--lib -E 'test(card::land)'` 60/60 통과. 가드 뮤턴트 7개 모두 exit 100.
- 기존 테스트를 못박은 곳만 고쳤어요(단언 의도 그대로): 경계 테스트의 git 호출 골든 두 줄 순서(`worktree add`가 `remote get-url` 앞), 배치 이벤트 기대값에 `card.land_check` 세 줄, 게이트 테스트의 "로컬 wide 검사 없음" 단언이 사전 컴파일의 `cargo check`를 무시하도록, 모든 머리가 혼자 실패하는 테스트 하나의 기대 드롭 수.
- AC-5 측정(깨진 한 줄 `let _ = pace;`를 넣은 이 저장소의 던져 버릴 복제본, 16코어, 부하 약 19~30): `cargo check --all-targets --locked --offline` 처음(콜드) 41초 exit 101, 두 번째(웜) 29초 exit 101, 첫 오류 줄 `error[E0425]: cannot find value \`pace\` in this scope`, 파일 `src/lib.rs`.
- 안 한 것: 실제 cargo로 만든 조인에 대한 전체 게이트 경로 실행(테스트는 가짜 cargo·가짜 gh를 써요). Windows 전용 컴파일 오류(`cfg(windows)`)와 링크 오류는 `cargo check`로 못 잡고 게이트가 맡아요.
