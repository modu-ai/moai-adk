---
id: SPEC-20261206-batch-landing-reuse
title: "묶음 랜딩이 같은 일을 반복하지 않게: 자격 검사를 체크 앞으로, 워크트리와 자리 유지, 실패 로그 보존, 실패 테스트로 나쁜 head 추정"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-06, basis: "리더 대화의 사용자 선택(2026-12-06 14:29 KST): SPEC을 승인 (추천)으로, D-1을 이번 묶음에서만 빼기 (추천)으로 골랐어요. USER-DECISION 노트 13153과 결정 기록 같은 시각 줄을 읽어 대조했어요. 요구사항 14개는 나누지 않아요(리더 판단). digest는 moai spec show로 읽은 approval_digest예요.", digest: "sha256:d0e6fcbdd09ee9deb33f8b21a97f9ed576a0f79a0a58d332f106f5881d0adefe"}
---

# 묶음 랜딩이 같은 일을 반복하지 않게: 자격 검사를 체크 앞으로, 워크트리와 자리 유지, 실패 로그 보존, 실패 테스트로 나쁜 head 추정

## Intent

`moai card land-batch`는 하나만 나쁜 묶음도 전체 체크를 여러 번 처음부터 돌려요. 최근 24시간 실측으로 리뷰 PASS에서 랜딩까지 P50 3.0시간, P90 12시간이고, 랜딩 체크 한 번이 P50 43분(그중 테스트 34분)이에요. 12-06 5차 묶음(4개)은 전체 체크를 네 번 연달아 돌렸어요(실패 35분, 통과 34분, 실패 26분, 하나씩). 원인은 코드에 있어요(NeXT `c3b5578e15`): 체크마다 새 워크트리를 만들고 끝나면 지워서 빌드를 매번 처음부터 하고(`batch.rs` `run_check`), 실패하면 이유를 찾지 않고 반으로 나눠 처음부터 다시 돌며(`take.div_ceil(2)`), 실패한 테스트 로그는 워크트리와 함께 지워지고(`work` 제거), 체크와 무관한 랜딩 자격 검사(`land_preflight`)는 체크가 통과한 뒤에야 돌아서 거절되면 체크를 다시 해요. 이 SPEC은 같은 일을 반복하지 않게 하되 랜딩 게이트는 한 줄도 약하게 하지 않아요: PASS 없는 head는 랜딩되지 않고, 실패 뒤 이전 결과는 재사용되지 않아요. 읽는 사람은 `land-batch`를 돌리는 리더와 드롭된 카드의 작성자예요. 사용자 결정(2026-12-06 14:11 KST, 병목 개선 1단계)으로 시작해요.

## Docs

랜딩 묶음의 답이 늘어나요. 실패한 체크 하나마다 `runs[]` 항목에 `logs`가 생겨, 묶음이 끝난 뒤에도 primary의 `target/land-batch/` 아래에서 그 체크의 단계별 로그(예: `06-test.log`)를 읽을 수 있어요. 어느 head가 실패를 만들었다고 추정되면 답의 `dropped[]` 이유가 실패한 테스트 이름과 그 테스트가 속한 파일을 말해요. 예: `suspect_check_failed: the set failed on card_land_batch_cli::x and passed without this head, which changed tests/card/card_land_batch_cli.rs`. 체크 횟수는 `checks_run`으로 그대로 읽어요. 자격이 없는 head(리뷰 판정 없음 등)는 체크가 돌기 전에 `land_refused`로 빠져요. 이 개념은 NeXT-Flow의 랜딩 단계에 속해요. 문서를 고치는 곳은 `skills/moai/references/flows/next-flow.md`의 묶음 랜딩 줄이고, 이 SPEC의 구현 슬라이스가 아니라 SYNC 단계에서 해요(바이트 상한 고정 때문에 이 카드는 건드리지 않아요).

## Non-goals

- 랜딩 게이트 약화: PASS 없는 head는 랜딩되지 않고, 체크 전 자격 검사를 더해도 체크 뒤 검사는 그대로 남아요.
- 실패 뒤 이전 결과 재사용: 모든 체크는 지금의 tip에서 방금 만든 join에 대해 새로 돌아요.
- 체크 파이프라인 자체의 변경(단계 선택, 재사용, 병렬 수, 가벼운 단계 순서): 다른 카드가 맡아요.
- 묶음 사이의 빌드 폴더 공유: Cargo가 폴더 전체를 잠그기 때문에 한 묶음 안에서만 이어 써요.
- `test` 단계가 아닌 실패(fmt, clippy, trailers, test_tables, ledger)의 원인 추정: 그 실패는 지금처럼 반으로 나눠요.
- libtest·nextest가 아닌 러너의 로그 해석.
- 실패 로그 폴더의 자동 삭제: 이 SPEC은 남기기만 해요.

## Requirements

- REQ-1: When the heads of a batch have been joined and before the first check runs, the batch shall judge every head with the landing's read-only refusals on the join chain and drop each refused head without running a check for it.
- REQ-2 (REQ-1): IF the landing refuses a head after a check passed although the early judgment let it through, THEN the batch shall drop that head and check the remaining joins again, as it does today.
- REQ-3: When a batch needs its first check, the batch shall take one heavy slot with the queue's front place and hold it until the batch ends, so that each of its checks inherits that slot.
- REQ-4 (REQ-3): IF the slot is refused or the machine is too busy, THEN the batch shall stop with `check_not_started` and land nothing.
- REQ-5: When the second or a later check of a batch starts, the batch shall move its one private worktree to the new join, so that the build folder of the earlier check carries over.
- REQ-6 (REQ-5): IF the worktree cannot be moved, THEN the batch shall replace it with a new worktree at the join, or stop with `check_not_started` when that fails too.
- REQ-7: When a batch ends by landing, by stopping or by an error, the batch shall remove its private worktree.
- REQ-8 (REQ-7): IF the removal fails, THEN the answer shall name the folder that stayed.
- REQ-9: When a check fails, the batch shall move the log folder of that run under `target/land-batch/` of the primary checkout before its worktree moves on, and name the new path in the run's entry of the answer.
- REQ-10 (REQ-9): IF the log folder cannot be moved, THEN the answer shall say that the logs were not kept and why, and the set is halved as it is today without an estimate.
- REQ-11: When a check of two or more heads fails in the `test` step, the batch shall read the failing test names from the kept log and, when exactly one head changed the file that those tests map to, check the set without that head once.
- REQ-12 (REQ-11): IF the failing names map to no head or to several heads, or the set without the suspect fails again, THEN the batch shall put the suspect back and halve the set as it does today.
- REQ-13: When the set without the suspect passes, the batch shall land that set and drop the suspect with a reason that names the failing test and the file. · failure: none — the passing set is the end of the failure, and a refusal on landing it is REQ-2.
- REQ-14: The batch shall land a head only after a check that passed on a join holding that head on the tip it was run from.

## Acceptance

- AC-1 (REQ-1, REQ-2): a head without a review verdict is dropped as `land_refused` before any check runs, `checks_run` counts only the runs of the remaining heads, and a head refused only after the check still drops as today · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli::early_)'`
- AC-2 (REQ-3, REQ-4): a batch with two checks records the slot wait of the first and an inherited slot for the second (`slot_wait_sec` null), and a refused slot lands nothing · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli::slot_)'`
- AC-3 (REQ-5, REQ-6, REQ-7, REQ-8): the second check runs in the folder of the first with the build marker the first left, and no private worktree of the batch remains after any ending · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli::reuse_)'`
- AC-4 (REQ-9, REQ-10): after a failed check the log folder exists under the primary `target/land-batch/` after the batch ended and the answer names it · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli::logs_)'`
- AC-5 (REQ-11, REQ-12, REQ-13): with four heads and one bad head whose changed test file the failing log names, the batch runs two checks, lands the three others and drops the bad head with the test and file in its reason; with a log that names no changed file it runs no more checks than today · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli::suspect_)'`
- AC-6 (REQ-14): the existing gate tests of `card land-batch` pass unchanged, and a head with no PASS is never landed · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli)'`

## Scope

- write: `src/card/land/batch.rs`
- write: `src/card/land/check.rs`
- write: `src/landcore/worktree.rs`
- write: `tests/card/card_land_batch_cli.rs`
- write: `.moai/specs/SPEC-20261206-batch-landing-reuse/**`
- read-only: `src/card/land.rs`
- read-only: `src/check_affected.rs`
- read-only: `src/heavy_slot.rs`
- forbidden: `src/check_affected.rs`, `src/heavy_slot.rs`: the check pipeline and the slot queue belong to other cards.

## Plan

1. (조사, 했어요) 코드 근거 읽기: `run_check`(`batch.rs`)가 체크마다 `add_detached`로 워크트리를 만들고 `remove`로 지워요. `land_batch` 루프는 실패 시 `take.div_ceil(2)`로 반을 나누고, 통과 뒤에야 `land_preflight`를 돌려요. `run_timed`는 `hold_slot`으로 자리를 잡고, 환경 변수 `MOAI_HEAVY_SLOT_FD`가 가리키는 이미 잡은 자리는 줄 서지 않고 이어 써요(`heavy_slot::inherited`). 실패 로그 형식(`TRY n FAIL [..] moai::<바이너리> <테스트>`)은 실제 로그에서 읽었어요.
2. 자격 검사를 앞으로: join 직후 각 head에 `land_preflight`를 `scans_by_run=true`로 돌려요(스캔 영수증은 체크 뒤에야 알 수 있어서 이 단계는 가정하고, 체크 뒤 검사는 실제 값으로 그대로 돌아요). 떨어지는 head는 이유와 함께 빼고 남은 head를 다시 join해요.
3. 자리와 워크트리 유지: 체크가 필요한 첫 시점에 `heavy_slot::hold_ordered`(front 자리)로 한 번 잡고 환경 변수로 이어 써요. 이 코드는 `batch.rs`에 두고 `check_affected.rs`는 읽기만 해요. 워크트리는 `worktree.rs`에 `move_detached`(같은 폴더를 새 join으로 옮김)를 더해 `run_check`가 이어 써요. 묶음이 어떻게 끝나든 지우는 한 곳을 둬요.
4. 로그 보존: 실패한 체크의 `<work>/target/check-affected-<head12>`를 워크트리가 옮겨 가기 전에 primary `target/land-batch/<head12>-<n>-failed`로 `rename`해요. 같은 파일시스템이 아니면 보존 실패로 알려요(REQ-10).
5. 나쁜 head 추정: 보존한 `06-test.log`에서 실패 이름을 읽어요(nextest `FAIL [..]` 줄, libtest `... FAILED` 줄). 이름을 파일에 맞춰요: 통합 테스트 `moai::<바이너리> <모듈>::…`는 `tests/<바이너리>/<모듈>.rs` 또는 `tests/<바이너리>.rs`, 단위 테스트 `moai <경로>::tests::…`는 `src/<경로>.rs` 또는 `src/<경로>/mod.rs`, 그중 join 트리에 있는 것만 써요. head가 바꾼 파일(첫 부모와의 diff)에 그 파일이 든 head가 정확히 하나면 의심 head예요. `take` 접두 방식을 명시적인 후보 집합으로 바꿔, 의심 head를 뺀 집합을 한 번 체크해요(`check.rs`에 `suspect_of`와 로그 읽기를 두어요).
6. 테스트(`tests/card/card_land_batch_cli.rs`): 기존 가짜 체크 스크립트가 현재 작업 폴더, 빌드 표식 파일 유무, 실패 로그 줄을 남기게 해요. 모듈 이름 접두 `early_`, `slot_`, `reuse_`, `logs_`, `suspect_`로 AC-1~5를 핀하고, 기존 핀(AC-6)은 새 횟수 기대(`ranges` 길이)만 필요한 곳에서 고쳐요.
7. 위험 경로 실행(READY): 워크트리 이동과 제거, 로그 `rename`은 삭제와 이동이에요. READY에 임시 저장소에서 이 경로를 직접 돌린 결과를 실어요(링크가 낀 `target/land-batch/`, 이동이 실패하는 경우 포함).
8. 빌드 시간 측정(AC에는 없고 카드의 완료 기준 2): 같은 묶음 안 두 번째 실행의 빌드 시간 전후 값을 READY에 실어요. 측정용 cargo는 부하 규칙에 따라 워크트리의 불필요한 전체 재컴파일을 없애는 슬라이스가 랜딩된 뒤에만 돌리고, 그 전에는 `not_run`으로 적어요.
9. `cargo fmt --all` 뒤 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- 이름→파일 대응은 휴리스틱이에요. 바뀐 `src` 코드가 건드리지 않은 테스트 파일을 깨뜨리면 의심 head를 못 찾거나(`REQ-12`의 반으로 나누기로 돌아가요), 테스트만 바꾼 무고한 head를 의심할 수 있어요. 틀린 의심은 그 head 하나를 이번 묶음에서 빼는 것으로 끝나고, 랜딩 게이트와 다른 head의 PASS는 바뀌지 않아요. 의심한 head를 뺀 집합이 다시 실패하면 되돌려요(REQ-12). 드롭 이유에 근거(테스트 이름과 파일)를 적어 작성자가 바로 반박할 수 있게 해요.
- 같은 워크트리를 옮기면 이전 체크의 부수 파일이 남을 수 있어요. 옮길 때 추적 파일의 변경은 버리고(묶음 전용 워크트리라 잃을 것이 없어요) 무시된 `target/`만 남겨요. 그래서 이 이동은 READY의 위험 경로 실행 대상이에요.
- 자리를 묶음이 끝까지 쥐면 그동안 다른 체크가 기다려요. 쥐는 시간은 지금도 체크 시간과 같고, 실행 사이의 대기 시간(실측 0초와 104초)이 사라져요. 자리가 거절되면 아무것도 랜딩하지 않아요(REQ-4).
- 실패 로그 폴더가 `target/land-batch/`에 쌓여요. 이 SPEC은 지우지 않아요. 청소는 리더가 워크트리 청소와 함께 하고, 크기가 문제가 되면 별도 카드예요.
- 같은 파일(`batch.rs`, `tests/card/*.rs`)을 다른 열린 카드가 예약하고 있어요. 먼저 랜딩되는 쪽을 두 번째 카드의 작성자가 새 tip과 합쳐서 제출해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 의심 head를 뺀 집합이 통과하면 그 head는 따로 체크하지 않고 근거(실패 테스트, 파일)와 함께 이번 묶음에서 뺀다. 체크는 둘로 끝나고, 뺀 head는 작성자나 리더가 다시 제출해 단독 체크를 받는다 | 추천(체크 횟수 목표 2번 이하, 카드 기준 1). 사용자 선택 대기: 대안은 뺀 head를 한 번 더 단독 체크해 증명하는 것(체크 3번). 어느 쪽이든 PASS 없는 랜딩은 없어요 | REQ-13의 드롭 대신 단독 체크 한 번을 더하는 개정 |
| D-2 | 실패 이름→파일 대응만 쓰고 의존 분석은 하지 않는다. 대응이 안 되면 반으로 나눈다 | 카드 본문(추정이 안 되면 지금처럼 반으로 나눠요), bors-ng와 Zuul의 반으로 나누기 규칙(공식 문서 확인, 보고서 3장) | 대응 규칙을 넓히는 별도 개정 |
| D-3 | 자리 유지 코드는 `batch.rs`에 두고 `check_affected.rs`와 `heavy_slot.rs`는 바꾸지 않는다 | 다른 카드가 체크 파이프라인과 자리 순서표를 맡아요(카드 본문) | `hold_slot`을 공개하는 변경을 맡은 카드에 요청 |
| D-4 | 실패 로그 폴더는 남기기만 하고 이 SPEC은 지우지 않는다 | 삭제는 이 SPEC의 범위 밖(게이트·삭제는 사용자 결정 영역) | 보존 개수 상한을 두는 별도 SPEC |

## Interview

- Q1: 나쁜 head를 추정해 빼고 나머지가 통과하면, 뺀 head를 따로 한 번 더 체크하나요, 이번 묶음에서 그냥 빼나요? → A: 이번 묶음에서만 빼요(사용자 선택 "이번 묶음에서만 빼기 (추천)", 2026-12-06 14:29 KST, 리더 대화). 체크는 2번으로 끝나고, 뺀 head는 근거(실패 테스트와 파일)와 함께 드롭돼 작성자나 리더가 다시 올려요. 랜딩 게이트는 두 선택지에서 같아요.
- Q2: 요구사항이 14개로 12개를 넘는데 SPEC을 나누나요? → A: 나누지 않아요(리더 판단, 한 카드 한 랜딩). `spec check`의 `size_requirements` 경고는 그대로 둬요.
