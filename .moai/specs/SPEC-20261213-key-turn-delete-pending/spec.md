---
id: SPEC-20261213-key-turn-delete-pending
title: "Windows에서 차례 잠금이 접근 거부를 기다리게 하기"
status: approved
revision: 1
created: 2026-12-13
approval: {by: user, at: 2026-12-13, basis: "사용자 선택(리더 채팅 질문, 승인 + 나머지 세 곳은 후속 카드, 2026-12-13 05:56 KST; 리더 USER-DECISION 노트 14874, 결정 로그 285행)", digest: "sha256:87070a46f70ebd41d6121ad09c81d57061f6b242aecf0bd93aef86f549c162d0"}
---

# Windows에서 차례 잠금이 접근 거부를 기다리게 하기

## Intent

GLM 키 돌려쓰기의 차례 잠금(`src/key_vault.rs` `take_turn_lock`)은 잠금 파일을 `create_new`로 만들어 잡고, `AlreadyExists`일 때만 기다려요. 그 밖의 오류는 바로 `key_turn_busy`("cannot be taken")로 거절해요. Windows에서는 지워지는 중(delete pending)인 파일을 새로 만들면 `ERROR_ACCESS_DENIED`가 나온다고 Microsoft 문서가 말해요. 그러면 동시에 실행한 두 번째 실행이 기다리지 않고 실패할 수 있어요. 랜딩 게이트의 Windows 실행(run 49019195220)에서 `contending_launches_never_take_the_same_name_twice`가 이 문구로 한 번 실패했어요. 앞선 릴리스 측정에서는 통과해서 간헐 실패예요. 이 원인이 그 실행에서 실제로 일어났는지는 Windows에서 아직 확인하지 않았고, 이 SPEC의 재현 단계가 오류 번호로 확인해요.

근거(2026-12-13 05:32 KST에 읽음):

- [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew), 저장본 sha256 `b53375525e038ee0ad17b75e94fd83ccf6be4080085bb06aae64d18f520f007a`
- [DeleteFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-deletefilew), 저장본 sha256 `5c38267bcc5f9c655ade1673d60d21f09454a28017acc1e32fb577a2a408f10a`
- Rust 1.94.1 std: `create_new`는 `CreateFileW(CREATE_NEW)`, `remove_file`은 `DeleteFileW`, `symlink_metadata`는 `FILE_SHARE_DELETE` 핸들을 열어요. `ERROR_ACCESS_DENIED`(5)는 `PermissionDenied`예요.

## Docs

Windows에서 같은 프로젝트를 동시에 여러 번 실행해도 차례 잠금이 잠깐 접근 거부를 받았다고 바로 실패하지 않고, 정해진 대기 시간 안에서 다시 시도해요. 대기 시간이 끝나도 안 되면 지금처럼 `key_turn_busy`로 멈추고, 사유에 `(os error 5)` 같은 오류 번호가 붙어요. 다른 운영체제의 동작은 바뀌지 않아요.

## Non-goals

- 대기 시간(`TURN_LOCK_WINDOW_MS`), 재시도 간격, 낡은 잠금 기준을 바꾸지 않아요.
- `flock`이나 `File::try_lock`으로 잠금 방식을 바꾸지 않아요(결정 137B).
- 같은 모양의 다른 잠금(`src/user_assets.rs` `acquire_user_lock`, `src/statusline/counts.rs` `take_lock`, `src/card/guard/repoint.rs` `swap_record`)은 이 SPEC에서 고치지 않고 리더에게 후속으로 알려요.

## Requirements

- REQ-1: When the create of the turn lock is refused because the lock file exists, the launcher shall wait and retry until the retry window ends.
- REQ-2 (REQ-1): IF the retry window ends while the lock file still exists, THEN the launcher shall refuse with `key_turn_busy` saying the lock is held by another launch.
- REQ-3: When the create of the turn lock on Windows is refused with permission denied, the launcher shall wait and retry within the same retry window.
- REQ-4 (REQ-3): IF the retry window ends while the create is still refused with permission denied, THEN the launcher shall refuse with `key_turn_busy` saying the lock cannot be taken.
- REQ-5 (REQ-3): IF the create was refused with permission denied, THEN the launcher shall leave whatever is at the lock path in place.
- REQ-6: Where the host is not Windows, the launcher shall refuse at once with `key_turn_busy` on a permission-denied create.
- REQ-7 (REQ-1): IF the create fails with any other error, THEN the launcher shall refuse at once with `key_turn_busy`.
- REQ-8: The "cannot be taken" refusal shall carry the OS error number of the refused create when there is one, and never a key name or a value.

## Acceptance

- AC-1 (REQ-3): Windows 분기에서 접근 거부가 두 번 난 뒤 잠금을 얻어요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_waits_out_a_denied_create_on_windows)'`
- AC-2 (REQ-4, REQ-5, REQ-8): 접근 거부가 계속되면 대기 시간 뒤에 `key_turn_busy`, "cannot be taken (os error N)"으로 거절하고, 잠금 자리의 오래된 파일은 남아요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_denied_to_the_window_end_refuses_and_removes_nothing)'`
- AC-3 (REQ-6): Windows가 아닌 분기에서는 생성 한 번 만에 거절해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_refuses_a_denied_create_at_once_off_windows)'`
- AC-4 (REQ-7): 다른 오류는 Windows 분기에서도 생성 한 번 만에 거절해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_refuses_any_other_error_at_once)'`
- AC-5 (REQ-1, REQ-2): 기존 잠금·키 돌려쓰기 테스트가 고치지 않고 통과해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(key_vault::tests::)'` 그리고 `cargo nextest run --offline --locked --test key_rotation_cli --test key_vault_cli --test key_names_cli --test key_helper_cli --test launcher_key_vault`
- AC-6 (REQ-1, REQ-3): 반복 경합 테스트 `repeated_contention_never_refuses_a_launch`(8개 스레드, 25회)에서 거절이 하나도 없고 잠금이 남지 않아요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::repeated_contention_never_refuses_a_launch)'`
- AC-7 (REQ-3): Windows 러너에서 재현 커밋(테스트와 오류 번호만 추가)은 AC-6 테스트가 `os error 5`로 실패하고, 최종 head는 통과해요 · verify: manual, 두 head에서 `moai card ci-check <card> --generation <g> --os win` 후 `gh run view <run-id> --log`의 해당 테스트 줄 인용
- AC-8 (REQ-1, REQ-6): 카드 체크가 `result=PASS`예요 · verify: `moai card ci-check <card> --generation <g>`
- AC-9 (REQ-8): 소스를 읽는 스캔이 행 변경 없이 통과해요 · verify: `cargo nextest run --offline --locked --test home_write_scan --test home_env_readers`

## Scope

- write: `src/key_vault.rs`, `.moai/specs/SPEC-20261213-key-turn-delete-pending/`
- read-only: `tests/home_write_scan.rs`, `tests/home_env_readers.rs`, `tests/key_rotation_cli.rs`
- forbidden: `Cargo.toml`, 대기 시간 상수 변경, 기존 단언 삭제나 완화

## Plan

1. 재현 커밋: "cannot be taken"에 `(os error N)`을 붙이고(분류는 그대로), 반복 경합 테스트를 추가해요. macOS에서 걸린 시간을 재고, Windows 러너에서 실패와 오류 번호를 확인해요.
2. 이음새와 실패하는 테스트: `take_turn_lock`이 `take_turn_lock_with(home, folder, cfg!(windows), create_private_new)`를 부르게 하고, AC-1~AC-4 테스트를 추가해요(AC-1, AC-2는 여기서 실패해야 해요).
3. 수정: `AlreadyExists`는 지금처럼 낡은 잠금 확인 뒤 대기, Windows의 `PermissionDenied`는 낡은 잠금 확인 없이 대기, 나머지는 바로 거절. 대기 끝 문구는 마지막 오류를 따라요. doc 주석과 `@cc:careful`을 맞춰요.
4. guard mutant 4개(접근 거부 분기 제거, `windows &&` 제거, 접근 거부 뒤 낡은 잠금 확인, 다른 오류 대기)를 돌려 각 테스트가 빨개지는지 확인해요.
5. 검증 후 `## Result`를 채우고 READY를 써요.

## Risks

- 원인은 Windows에서 아직 확인하지 않았어요. 최근 Windows가 NTFS에서 POSIX 방식으로 지우면 삭제 대기 창이 좁을 수 있어요. 재현 커밋의 오류 번호가 답해요. 세 번 안에 재현되지 않으면 카드 기준 1은 met으로 적지 않고 uncertain으로 보고해요.
- Windows에서 진짜 권한 문제(ACL 등)면 바로가 아니라 대기 시간 뒤에 거절해요. 호스트를 시작하지 않는 결과는 같아요.
- 대기는 공평하지 않아서, 아주 바쁜 러너에서는 "is held by another launch"로 끝날 수 있어요. 이 문구는 이번 결함과 달라서 구분돼요.
- 같은 테스트가 다른 이유(기록 쓰기, 잠금 삭제)로 Windows에서 실패하면 다른 결함이에요. 말없이 이 수정에 섞지 않아요.

## Interview

- none: 선택지가 조사 결과와 리더 배차에서 정해져 사용자에게 따로 물은 질문이 없어요. 선택은 Decisions에 기본값으로 두고 승인에서 함께 확인받아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 접근 거부를 기다리는 것은 Windows에서만 해요 | Windows의 삭제 대기가 접근 거부로 나타나요. 다른 OS의 접근 거부는 진짜 권한 문제라 바로 알려야 해요 | `windows &&` 조건 제거 |
| D-2 | 접근 거부 뒤에는 낡은 잠금 삭제를 하지 않아요 | 거부된 상태의 파일을 지우는 새 삭제 경로를 만들지 않아요 | 거부 분기에서 낡은 잠금 확인 호출 |
| D-3 | 대기 시간이 끝났을 때 문구는 마지막 오류를 따라요 | 계속된 접근 거부는 다른 실행이 잡은 것이 아니에요 | 한 문구로 합치기 |
| D-4 | "cannot be taken" 사유에 OS 오류 번호를 붙여요 | 지금은 오류가 버려져서 원인을 확인할 수 없어요. 번호에는 키 이름이나 값이 없어요 | 번호 제거 |
| D-5 | 다른 잠금 세 곳은 이번에 고치지 않아요 | 카드 범위 밖이에요. 리더가 후속 카드나 `docs/later.md` 줄로 정해요 | 후속 카드 |

## Result

측정 대상은 source head `3df3d7a185b6d4480ab6fa431add5bf6c0c6630c`(base `9f1bf06d26030b19d5c06f67747651ffbf5be602`)예요. 로컬 verify 명령은 2026-12-13 07:24 KST에 한 번씩 실행했고 모두 exit 0이에요. 아래 guard mutant는 모두 exit 100이에요.

- AC-1: met — 로컬 verify 1개 통과. Windows 접근 거부 분기를 지운 mutant에서 이 테스트가 빨개졌어요.
- AC-2: met — 로컬 verify 1개 통과. Windows 접근 거부 분기를 지운 mutant와 접근 거부 뒤에 낡은 잠금 확인을 돌린 mutant에서 이 테스트가 빨개졌어요.
- AC-3: met — 로컬 verify 1개 통과. `windows` 조건을 뺀 mutant와 다른 오류를 기다리게 한 mutant에서 이 테스트가 빨개졌어요.
- AC-4: met — 로컬 verify 1개 통과. 다른 오류를 기다리게 한 mutant에서 이 테스트가 빨개졌어요.
- AC-5: met — `test(key_vault::tests::)` 35개 통과, CLI 타깃 다섯 개 68개 통과.
- AC-6: met — 로컬 verify 1개 통과.
- AC-7: met — 승인된 조건과 다른 점이 있어요. 승인된 8개 스레드 × 25회의 재현 커밋 `8f30f7f223`은 Windows에서 통과해 재현하지 못했어요(run 49026213616). 같은 테스트를 임시로 16 × 100으로 넓힌 커밋 `4a796cf59e`는 3번 시도 모두 `cannot be taken (os error 5)`로 실패했어요(run 49028450907). 수정 커밋 `974cd5e091`은 같은 16 × 100 부하에서 첫 시도에 통과했고(40.3초, 151개 중 151개, run 49031989789), source 최종 head `3df3d7a185`는 8 × 25로 Windows에서 151개 중 151개 통과했어요(run 49033908011). run 49028450907의 임시 probe는 핸들을 쥔 채 잠금 파일을 지우고 다시 만들었을 때 `Ok(())`를 받아서, 그 러너는 POSIX 방식으로 지워요. 접근 거부가 삭제가 실행되는 짧은 창에서 나온다는 것은 추정이고 관측하지 않았어요.
- AC-8: met — GitHub Actions 카드 체크 run 49033908010, head `3df3d7a185`, `result=PASS`(runner actions-linux). 이 실행에서 `windows_clippy`는 not_run이고, Windows run 49033908011은 Windows 러너에서 `clippy=0`이었어요.
- AC-9: met — 42개 통과.

D-5의 다른 잠금 세 곳은 후속 작업으로 남겨요.
