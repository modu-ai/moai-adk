---
id: SPEC-20261219-ledger-busy-retry
title: "레저 쓰기가 busy를 만나면 상한 안에서 다시 시도하기"
status: approved
revision: 1
created: 2026-12-19
approval: {by: user, at: 2026-12-19, basis: "사용자 승인 2026-12-19 19:46 KST: SPEC-20261219-ledger-busy-retry 1판, 안 ① (한 번 5초, 모두 합쳐 30초까지 다시 시도), 리더 채팅 AskUserQuestion '①으로 승인'", digest: "sha256:fd5e918b9acd7501bd379d4b81a73f2b744317d4a18853ad49cf6bd7262c8bcb"}
---

# 레저 쓰기가 busy를 만나면 상한 안에서 다시 시도하기

## Intent

동시에 여러 `moai` 프로세스가 레저에 쓰면, 쓰기 하나가 다른 프로세스의 쓰기 잠금을 5초(`BUSY_TIMEOUT`) 안에 얻지 못해 곧바로 `ledger busy`로 실패해요. 사용자 명령은 재시도 없이 그 자리에서 끝나요. 카드 C-1152가 적은 관찰:

- 팁 `9e26549c50`의 랜딩 게이트 run 50474832739에서 Windows p2of2가 `tests/card/card_cli.rs:27` `card_cli::six_adds_at_once_all_land_with_six_different_numbers`로 실패했어요. 메시지는 `ledger busy: another process holds the ledger past the busy timeout (unavailable for now); send the call again`(kind io, retryable true)예요.
- 같은 날 C-1151의 take·scope 100회 경합 테스트도 Windows에서 연달아 실패했어요. 같은 원인일 가능성이 높다고 카드가 적었어요(원인은 아직 확인하지 못했어요).

읽은 사실(2026-12-19, 이 저장소의 코드에서 읽음):

- `src/ledger/open.rs:21`의 `BUSY_TIMEOUT`은 5초이고, 쓰기 연결(`open_at_timeout`, `open.rs:434`)의 SQLite busy handler가 그만큼만 기다려요.
- 쓰기의 유일한 길 `WriteLedger::with_write_tx`(`open.rs:124`)는 `BEGIN IMMEDIATE`가 busy로 끝나면 `LedgerError::Busy`를 그대로 돌려줘요. 이때 호출자의 `f`는 아직 돌지 않았어요.
- `LedgerError::Busy`는 `Kind::Io`, `retryable: true`로 답해요(`src/ledger/mod.rs:235`). "다시 보내 주세요"가 사용자의 몫이라서, 경합이 심한 러너에서 사용자 명령이 곧바로 실패해요.
- 연결을 열 때의 확인(`verify_identity`의 `PRAGMA journal_mode = DELETE`, 마이그레이션 확인)도 같은 5초 안에서 잠금을 만나면 `Busy`로 끝나요(`open.rs:182-212`).
- `tx.commit()`이 busy로 끝나는 경우는 `f`가 이미 돌았으므로 같은 호출을 다시 돌릴 수 없어요. 이 SPEC은 그 경우를 바꾸지 않아요.

바꾸려는 것: 쓰기 시작(`BEGIN IMMEDIATE`)과 쓰기 연결 열기가 busy를 만나면, 정해진 전체 상한 안에서 시도를 되풀이해요. 상한을 넘으면 지금과 같은 `LedgerError::Busy`(retryable)로 답해요. 되풀이는 `f`가 돌기 전에만 일어나서 쓰기가 두 번 일어나는 길은 없어요.

결정이 필요해요(사용자): 아래 선택지 가운데 하나를 골라요. 추천은 ①이에요.

- ① 시도 되풀이(추천): 한 시도는 지금의 `BUSY_TIMEOUT`(5초)을 그대로 쓰고, 시도 사이에 짧은 무작위 간격을 두면서 전체 30초 안에서 되풀이해요. 한 번의 시도가 짧게 끝나는 경로(읽기 전용 연결, 상태줄의 50ms)는 건드리지 않아요. 장점: 기다림이 길어지는 경우는 경합이 실제로 있을 때뿐이고, 상한이 코드에 한 줄로 보여요. 단점: 최악에는 명령이 30초 걸려요.
- ② `BUSY_TIMEOUT`만 늘림(예: 30초): 고치는 줄이 하나예요. 단점: 읽기 전용 연결의 확인, 복구와 마이그레이션 복사처럼 이 상수를 쓰는 다른 경로(`recover.rs`, `migrate.rs`)의 대기도 함께 늘어나요.
- ③ 지금대로 두고 호출자(명령)마다 재시도: 고칠 곳이 명령 수만큼 늘고 빠뜨리기 쉬워요.

## Docs

`moai card …` 같은 레저 쓰기 명령이 경합 때문에 `ledger busy`로 끝나기까지의 최대 시간이 5초에서 30초로 늘어요. 그 안에서 잠금이 풀리면 명령은 사용자가 다시 보내지 않아도 끝나요. 30초를 넘으면 지금과 같은 메시지와 `retryable: true`로 답해요.

## Non-goals

- 읽기 전용 연결의 대기(`open_read_only_within`, 상태줄의 50ms 상한)와 `BUSY_TIMEOUT` 상수의 값을 바꾸지 않아요.
- 레저를 WAL로 바꾸지 않고(rollback journal만 받아요), 잠금 방식과 스키마를 바꾸지 않아요.
- `tx.commit()`이 busy로 끝나는 경우는 다시 시도하지 않아요(`f`가 이미 돌았어요).
- 테스트의 단언을 느슨하게 하거나 지우지 않아요. 경합 테스트(`card_cli`, `card_dispatch_cli`, C-1151의 take·scope 테스트)는 지금 그대로 이 변경 뒤에도 통과해야 해요.
- Windows 원인을 이 SPEC이 확정하지 않아요(아래 Risks).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a write transaction cannot take the ledger's write lock within one wait, the ledger shall try again until a total wait of 30 seconds has passed.
- REQ-2 (REQ-1): IF the total wait has passed without the write lock, THEN the ledger shall answer `LedgerError::Busy` as it does today, with the closure of the caller never run.
- REQ-3: When a write transaction is tried again, the ledger shall run the caller's closure at most once, and only after the write lock is held. · failure: none — a closure that failed rolls back as it does today
- REQ-4: When a writable connection is opened and the ledger is locked by another process, the open shall try again within the same 30 seconds. · failure: none — an open that still meets a lock after the total wait answers `Busy` as it does today (REQ-2)
- REQ-5: While a reader waits for the ledger, the reader shall keep the wait it was given. · failure: none — the read-only open and the status line (50 ms) are not changed

## Acceptance

- AC-1 (REQ-1, REQ-3): 다른 연결이 쓰기 잠금을 한 번의 대기보다 오래 쥐고 있다가 놓으면, 쓰기가 사용자가 다시 보내지 않아도 끝나고 `f`는 한 번만 돌아요(한 번의 대기를 짧게 줄인 연결로 확인) · verify: `cargo nextest run --offline --locked --lib -E 'test(=ledger::open::busy_retry_tests::a_write_waits_past_one_busy_wait_and_runs_once)'`
- AC-2 (REQ-2): 잠금이 끝까지 풀리지 않으면 전체 상한(짧게 줄인 값) 뒤에 `Busy`로 답하고 `f`는 돌지 않아요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=ledger::open::busy_retry_tests::a_write_past_the_total_wait_answers_busy_and_never_runs)'`
- AC-3 (REQ-4): 열 때 잠금을 만나도 상한 안에서 열려요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=ledger::open::busy_retry_tests::an_open_waits_past_one_busy_wait)'`
- AC-4 (REQ-5): 읽기 전용 열기의 대기가 지금 그대로예요(`open_read_only_within`이 준 대기를 넘기지 않아요) · verify: `cargo nextest run --offline --locked --lib -E 'test(=ledger::open::busy_retry_tests::a_reader_keeps_its_own_wait)'`
- AC-5 (REQ-1): 동시 쓰기 경합 테스트가 그대로 통과해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(=card_cli::six_adds_at_once_all_land_with_six_different_numbers)'`
- AC-6 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai check affected --card <base>..<head>`

## Scope

- write: `src/ledger/open.rs`(시도 되풀이와 그 테스트 모듈), `.moai/specs/SPEC-20261219-ledger-busy-retry/`
- read-only: `src/ledger/mod.rs`, `src/ledger/recover.rs`, `src/ledger/migrate.rs`, `src/statusline/state.rs`, `tests/card/card_cli.rs`
- forbidden: `BUSY_TIMEOUT`의 값, 읽기 전용 연결의 대기, 스키마와 저널 방식, 기존 단언 삭제나 완화

## Plan

1. 실패하는 테스트 먼저: `busy_retry_tests` 모듈에 AC-1~AC-4를 써서 빨갛게 만들어요. 짧은 대기와 짧은 전체 상한을 넣을 이음새(`with_write_tx_within`, 한 시도의 대기와 전체 상한을 인자로 받는 내부 함수)를 둬요. 공개 `with_write_tx`는 30초와 `BUSY_TIMEOUT`으로 그 함수를 불러요.
2. `open.rs`: `BEGIN IMMEDIATE`가 `Busy`로 끝나면 `f`를 돌리기 전에 무작위 간격(10~50ms) 뒤에 다시 시도하고, 전체 상한을 넘으면 `Busy`로 답해요. `open_write`의 연결 확인이 `Busy`로 끝나는 경우에도 같은 상한을 써요.
3. guard mutant(되풀이 제거, 상한 검사 제거, `f` 뒤 재시도 추가, 읽기 전용 열기에 되풀이 추가)를 돌려 각 테스트가 빨개지는지 확인해요.
4. `## Result`를 채우고 READY를 써요.

## Risks

- Windows 실패의 원인이 5초 대기가 짧아서라는 것은 카드의 가설이에요. 이 환경(Mac)에서는 Windows 러너의 경합을 재현할 수 없어요. 효과는 다음 Windows 랜딩 게이트의 `card_cli`·`card_dispatch_cli` 경합 테스트 결과로 관측하기 전까지 주장하지 않아요. 원인이 다른 곳(예: 잠금을 쥔 채 오래 도는 쓰기)이면 이 변경만으로는 실패가 남아요.
- 최악의 대기가 5초에서 30초로 늘어요. 짧은 시간 안에 끝나야 하는 호출자(훅의 시간 제한, 상태줄)가 쓰기 경로를 부르면 시간 제한에 먼저 걸릴 수 있어요. 지금 쓰기 경로를 부르는 호출자는 `src/hook_latency.rs`(측정용)와 카드·SPEC 명령이에요. 상태줄과 읽기 경로는 이 변경 밖이에요.
- 한 시도가 5초이므로 전체 30초 안에서 잠금을 쥔 프로세스가 죽었거나 멈춘 경우에도 30초를 기다린 뒤에야 `Busy`로 답해요(지금은 5초).
- 이 SPEC은 `src/ledger/`(tier 2 바닥) 변경을 담아요. 독립 감사가 필요해요.

## Interview

- Q1: busy 처리의 방식을 ① 시도 되풀이(전체 30초), ② `BUSY_TIMEOUT`만 늘림, ③ 명령마다 재시도 가운데 무엇으로 할지 → A: (사용자 결정 대기, 추천 ①)

## Result

- 구현: `src/ledger/open.rs`에 `WRITE_BUSY_TOTAL`(30초), `retry_busy`, `retry_pause`(시계 나노초와 pid로 고른 10~50ms 쉼)를 더했어요. `with_write_tx`는 `with_write_tx_within(BUSY_TIMEOUT, WRITE_BUSY_TOTAL, f)`를 부르고, `f`가 돌기 전의 `BEGIN IMMEDIATE`만 다시 시도해요. 커밋은 다시 시도하지 않아요. `open_write`는 `open_write_within`을 부르고, 열기·`upgrade_done_guard`·`ensure_event_index`·`upgrade_card_link_hosts`를 각각 따로 하나의 공유 전체 시간 안에서 다시 시도해요. 그래서 끝난 업그레이드를 두 번 돌리지 않아요. 읽기 전용 열기와 `BUSY_TIMEOUT`은 건드리지 않았어요.
- 테스트(AC-1~AC-4): `ledger::open::busy_retry_tests`의 `a_write_waits_past_one_busy_wait_and_runs_once`, `a_write_past_the_total_wait_answers_busy_and_never_runs`, `an_open_waits_past_one_busy_wait`, `a_reader_keeps_its_own_wait`가 4건 통과해요. `--lib ledger::`는 61건 통과해요(moai-impl이 돌렸고 exit 0). 가드 뮤턴트는 각각 이름 붙은 테스트만 빨갛게 해요(exit 101). 전체 대기를 4분의 1로 줄이면 AC-2 테스트, 재시도 조건을 `false &&`로 바꾸면 AC-1·AC-2·AC-3 테스트, 열기 단계의 재시도를 빼면 AC-3 테스트, 읽기에 재시도를 더하면 AC-4 테스트가 빨개져요.
- 위험 경로(throwaway HOME에서 별도 sqlite3 프로세스가 `BEGIN IMMEDIATE`를 쥔 채 새 debug 바이너리의 `moai card add`를 실행): 9초 보유는 `card add`가 exit 0이고, 보유가 풀린 뒤에 카드 1건이 쓰였어요(5초 한 번의 대기를 넘겨 기다렸어요). 40초 보유는 32초 뒤 exit 1과 `ledger busy ... retryable: true`로 답했고 카드는 쓰이지 않았어요. 최대 대기는 전체 30초에 마지막 시도 한 번(최대 5초)이 더해져 약 35초예요. 한 시도는 끝까지 기다린 뒤에 상한을 검사해요.
- 확인하지 않은 것: AC-5(`card_cli::six_adds_at_once_all_land_with_six_different_numbers`)와 AC-6(`check affected --card`)은 부모 세션이 제출할 때 돌리고 READY 노트에 기록해요. 이 Result는 그 결과를 주장하지 않아요. Windows에서의 효과는 주장하지 않고, 다음 Windows 랜딩 게이트에서 확인해요.
