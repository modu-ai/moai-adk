---
id: SPEC-20261213-lock-delete-pending-siblings
title: "Windows에서 사용자 잠금이 접근 거부를 잠깐 기다리게 하기"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 선택(리더 채팅 질문, 승인·연속 2초까지 대기, 2026-12-13 11:48 KST; 리더 USER-DECISION 노트 14901, 결정 로그 289행)", digest: "sha256:6213a3b15cc34e75b5a50d7d4a11052c2eca591f6b1875d84d8aac4fdfc8c543"}
---

# Windows에서 사용자 잠금이 접근 거부를 잠깐 기다리게 하기

## Intent

`SPEC-20261213-key-turn-delete-pending`은 GLM 키 차례 잠금이 Windows의 접근 거부(os error 5)를 기다리지 않고 실패하던 결함을 고쳤어요. 같은 모양이 `~/.moai/bundle-assets.lock`을 잡는 `src/user_assets.rs` `acquire_user_lock`에도 있어요. 잠금 파일을 `create_new`로 만들고 `AlreadyExists`만 기다려요. 잠금을 쥔 쪽의 `UserLock::drop`은 flock 가드 없이 파일을 지워요. 그래서 다음 실행이 지워지는 중인 파일을 만들면 Windows에서 접근 거부를 받아 `moai bundle add`/`remove`가 바로 실패할 수 있어요. 이 잠금에서 접근 거부가 실제로 난 것은 관측하지 않았어요(추정). 근거는 같은 모양의 차례 잠금에서 Windows 러너가 16개 동시 실행에 `os error 5`를 낸 것(run 49028450907)이에요.

## Docs

Windows에서 번들을 설치하거나 지우는 `moai` 명령 두 개가 겹쳐도, 잠금 파일이 지워지는 짧은 순간의 접근 거부 때문에 바로 실패하지 않고 잠깐 다시 시도해요. 접근 거부가 2초 넘게 이어지면 지금처럼 잠금 경로와 오류 번호를 알려 주며 멈춰요. 다른 운영체제의 동작은 바뀌지 않아요.

## Non-goals

- `src/statusline/counts.rs` `take_lock`: 기다리는 구조가 없어요. 두 번 바로 시도하고 `false`를 돌려주며, 상태줄 렌더는 기다리지 않는 경로예요. 접근 거부로 한 번 건너뛰어도 다음 렌더가 다시 해요. 고치지 않아요.
- `src/card/guard/repoint.rs` `swap_record`: 한 번만 시도하고, 잡혀 있는 잠금도 바로 거절해요. 접근 거부만 기다리면 앞뒤가 안 맞아요. 거절 메시지에 OS 오류가 이미 담기고 다시 실행하면 돼요. 고치지 않아요.
- `LOCK_WAIT`(120초), `LOCK_STALE`(30분), 5ms 재시도 간격, flock 가드는 바꾸지 않아요.
- 낡은 잠금 삭제가 계속 실패하면 대기 없이 반복하는 기존 결함은 이번에 고치지 않고 후속으로 남겨요.

## Requirements

- REQ-1: When the create of the user lock is refused because the lock file exists, the bundle command shall wait and retry until the lock wait ends.
- REQ-2 (REQ-1): IF the lock wait ends while the lock file still exists, THEN the bundle command shall refuse saying the lock stayed held.
- REQ-3: Where the existing lock file is older than the stale age, the bundle command shall remove it and retry.
- REQ-4: When the create of the user lock on Windows is refused with permission denied, the bundle command shall wait and retry within the same lock wait.
- REQ-5 (REQ-4): IF the create stays denied for two seconds in a row or the lock wait ends, THEN the bundle command shall refuse saying the lock path and the error with its OS error number.
- REQ-6 (REQ-4): IF the create was refused with permission denied, THEN the bundle command shall leave whatever is at the lock path in place.
- REQ-7: Where the host is not Windows, the bundle command shall refuse at once on a permission-denied create.
- REQ-8 (REQ-1): IF the create fails with any other error, THEN the bundle command shall refuse at once.

## Acceptance

- AC-1 (REQ-4): Windows 분기에서 접근 거부가 두 번 난 뒤 잠금을 얻어요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::user_lock_waits_out_a_denied_create_on_windows)'`
- AC-2 (REQ-5, REQ-6): 접근 거부가 이어지면 거부 상한 뒤(주입한 짧은 값)에 `(os error N)`을 담아 거절하고, 한 번보다 많이 시도하며, 심어 둔 낡은 파일은 남아요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::user_lock_denied_past_the_cap_refuses_and_removes_nothing)'`
- AC-3 (REQ-7): Windows가 아닌 분기에서는 생성 한 번 만에 거절해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::user_lock_refuses_a_denied_create_at_once_off_windows)'`
- AC-4 (REQ-8): 다른 오류는 Windows 분기에서도 생성 한 번 만에 거절해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::user_lock_refuses_any_other_error_at_once)'`
- AC-5 (REQ-1, REQ-2): 잡혀 있는 잠금을 기다리다 대기가 끝나면 `stayed held`로 거절해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::user_lock_held_to_the_deadline_refuses_as_held)'`
- AC-6 (REQ-3): 낡은 잠금은 지우고 얻어요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::user_lock_reclaims_a_stale_lock)'`
- AC-7 (REQ-1, REQ-4): 반복 경합(8개 스레드 × 25회)에서 거절이 없고 잠금 파일이 남지 않아요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=user_assets::tests::repeated_contention_never_refuses_the_user_lock)'`
- AC-8 (REQ-1, REQ-2): 기존 `user_assets`와 번들 CLI 테스트가 고치지 않고 통과해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(user_assets::tests::)'` 그리고 `cargo nextest run --offline --locked --test bundle_user_assets_cli`
- AC-9 (REQ-8): 소스를 읽는 스캔이 행 변경 없이 통과해요 · verify: `cargo nextest run --offline --locked --test home_write_scan --test home_env_readers`
- AC-10 (REQ-4): Windows 러너에서 최종 head의 새 테스트가 통과해요. 16 × 100으로 임시로 넓힌 반복 경합을 수정 전에 최대 세 번 돌리고, 재현되지 않으면 uncertain으로 적어요 · verify: manual, `moai card ci-check <card> --generation <g> --os win` 후 `gh run view <run-id> --log`의 해당 테스트 줄 인용
- AC-11 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `src/user_assets.rs`, `.moai/specs/SPEC-20261213-lock-delete-pending-siblings/`
- read-only: `src/statusline/counts.rs`, `src/card/guard/repoint.rs`, `tests/home_write_scan.rs`, `tests/home_env_readers.rs`, `tests/bundle_user_assets_cli.rs`
- forbidden: `Cargo.toml`, 대기·낡음 상수 변경, 기존 단언 삭제나 완화

## Plan

1. 재현 커밋: 반복 경합 테스트를 추가해요. Windows 시도 때만 16 × 100으로 임시로 넓혀 `ci-check --os win`을 돌려요.
2. 이음새와 실패하는 테스트: 기존 반복문을 `create_user_lock(path, windows, deadline, denial_cap, create)`로 동작 그대로 옮기고 AC-1~AC-6 테스트를 넣어요. AC-1, AC-2는 여기서 실패해야 해요. `lock_path`와 `guard_path` 호출은 `acquire_user_lock`에 남겨요(스캔 행).
3. 수정: Windows의 접근 거부만 낡은 잠금 확인 없이 5ms 간격으로 다시 시도하고, 연속 거부가 상한을 넘거나 대기가 끝나면 거절해요. 거부가 아닌 답이 오면 연속 거부 시간을 처음부터 다시 세요. doc 주석과 `@cc:careful`을 맞춰요.
4. guard mutant(접근 거부 분기 제거, `windows &&` 제거, 접근 거부 뒤 낡은 잠금 삭제, 다른 오류 대기, 거부 상한 제거)를 돌려 각각 테스트가 빨개지는지 확인해요.
5. 검증 후 `## Result`를 채우고 READY를 써요.

## Risks

- flock 가드 때문에 이 잠금에서 동시에 만드는 쪽은 하나뿐이라, Windows에서 재현되지 않을 수 있어요. 그러면 근거는 Windows 러너에서 통과한 분기 테스트이고, 재현은 uncertain이에요.
- Windows의 진짜 권한 문제는 바로가 아니라 2초 뒤에 거절해요.
- `ci-check --os win`은 재시도까지 실패한 테스트가 있으면 `UNKNOWN`을 낼 수 있어요. 그때는 러너 로그를 직접 읽어요.

## Interview

- none: 승인 전이에요. 승인 선택에 아래 D-1(범위)과 D-2(거부 상한)를 함께 담아 물어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `user_assets`만 고치고 `counts`·`repoint`는 고치지 않아요. 카드 기준 1("세 곳 모두")은 리더가 이 범위에 맞게 바꿔요 | 두 곳은 기다리는 구조가 없어요(Non-goals) | 두 곳에 대기를 새로 넣는 SPEC으로 다시 승인 |
| D-2 | 접근 거부는 연속 2초까지만 기다려요(기존 120초 대기 안) | 삭제 창은 짧고, 120초를 다 기다리면 진짜 권한 문제에서 명령이 2분 동안 말없이 멈춰요. 차례 잠금의 대기도 2초예요 | 상한을 없애고 120초까지 대기 |
| D-3 | 접근 거부를 기다리는 것은 Windows에서만 하고, 거부 뒤에는 낡은 잠금 삭제를 하지 않아요 | `SPEC-20261213-key-turn-delete-pending` D-1, D-2와 같아요 | 조건 제거 |
| D-4 | 재현은 최선(16 × 100, 최대 세 번)이고, 안 되면 uncertain으로 보고해요 | flock 가드가 동시 생성을 하나로 줄여요 | 가드를 우회하는 별도 재현 도구 |

## Result

측정 대상은 source head `7d71e2d82a0a121099358e832959c1ec11889651`이에요. 커밋은 승인 `ae73b15acf`, 재현 테스트 `2c6abf3514`(임시 16 × 100), `create_user_lock` 이음새와 테스트 `fe4902dc04`, 수정 `590c5981f7`, 경합 테스트를 8 × 25로 되돌린 `7d71e2d82a`예요. 고친 파일은 `src/user_assets.rs` 하나예요. `acquire_user_lock`이 `cfg!(windows)`, 120초 대기 끝, `LOCK_DENIAL_CAP`(2초)을 `create_user_lock`에 넘겨요. Windows의 `PermissionDenied`는 낡은 잠금 삭제 없이 5ms마다 다시 시도하고, 연속 거부가 2초에 이르거나 대기가 끝나면 거절해요. 다른 답이 오면 연속 거부를 처음부터 세요. 다른 오류와 Windows가 아닌 곳은 바로 거절해요.

수정 전 실패 기록(macOS, 주입한 접근 거부): AC-1은 `Permission denied (os error 13)`, AC-2는 `the create is retried, calls = 1`로 실패했고 AC-3~AC-6은 통과했어요. 아래 AC-1~AC-9의 verify 명령은 `7d71e2d82a` 트리(macOS)에서 적힌 그대로 실행했어요.

- AC-1: met — 1/1 통과.
- AC-2: met — 1/1 통과.
- AC-3: met — 1/1 통과.
- AC-4: met — 1/1 통과.
- AC-5: met — 1/1 통과.
- AC-6: met — 1/1 통과.
- AC-7: met — 1/1 통과.
- AC-8: met — 12/12, 15/15 통과.
- AC-9: met — 42/42 통과.
- AC-10: met — 수정 전에 재현했고, 수정 뒤와 최종 head에서 Windows 러너가 통과했어요.
  - 수정 전: head `2c6abf3514`, GitHub run 49058472095의 Windows에서 `repeated_contention_never_refuses_the_user_lock`이 TRY 1에 `the user lock was refused: user-assets: lock ...\.moai\bundle-assets.lock: Access is denied. (os error 5)`로 실패하고 TRY 2에 통과해, 체크는 `result=PASS flaky=1`이었어요. 최대 세 번 중 첫 번째에 재현됐어요. 테스트 줄은 run에 업로드된 `05-test.log`에 있고, `gh run view 49058472095 --log`에는 `head=2c6abf3514f0`, `flaky=1 result=PASS` 요약이 보여요.
  - 수정 뒤(같은 16 × 100 부하): head `590c5981f7`, run 49061082896의 Windows에서 같은 테스트가 첫 시도에 통과했고, 135개 중 135개 통과, flaky는 없었어요.
  - 최종 head(8 × 25): `7d71e2d82a`, run 49063017007의 Windows에서 같은 테스트가 첫 시도에 통과했고, 135개 중 135개 통과, flaky는 없었어요. `gh run view 49063017007 --log`에 `head=7d71e2d82a0a ... result=PASS`가 보여요.
- AC-11: met — source head `7d71e2d82a`의 `moai card ci-check`가 `result=PASS`(run 49063017025, actions-linux, targets=9, selection=card)였어요. Result 커밋이 올라간 제출 head의 영수증은 READY 노트에 적어요.

AC 목록 밖의 테스트 두 개를 더했고 둘 다 통과해요. `user_lock_denied_to_the_deadline_refuses_with_the_error`(REQ-5, 상한 전에 대기가 끝나는 경우)와 `user_lock_denial_cap_starts_again_after_another_answer`예요.

Guard mutant 6개는 각각 테스트가 하나 이상 빨개졌고(exit 100) 원래대로 되돌렸어요. Windows 접근 거부 분기 제거, `windows &&` 제거, 접근 거부 뒤 낡은 잠금 삭제, 다른 오류 대기, 거부 상한 제거, 연속 거부를 다시 세지 않기예요.

Intent의 "이 잠금에서 접근 거부가 실제로 난 것은 관측하지 않았어요(추정)"는 위 재현(run 49058472095)으로 대체돼요. 카드 기준 1("세 곳 모두")은 D-1에 따라 철회하고 기준 3(`user_assets`만)으로 바꿨어요. `counts.rs` `take_lock`과 `repoint.rs` `swap_record`는 고치지 않았어요.

후속(이번 변경 밖): 낡은 잠금 삭제 분기는 대기 끝을 확인하지 않고 다시 시도해요. 리더가 `docs/later.md`에 적었어요.
