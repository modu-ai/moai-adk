---
id: SPEC-20261217-key-vault-turn-lock-wait
title: "차례 잠금 대기가 바쁜 Windows 러너에서도 거절하지 않게 하기"
status: approved
revision: 2
created: 2026-12-17
approval: {by: user, at: 2026-12-17, basis: "사용자 선택(리더 채팅 질문, 2026-12-17 13:19 KST): 선택지 1 + 2 승인 — 같은 락 파일 기준 대기 창(상한 10초)과 Windows 자기 락 삭제 접근 거부 재시도. 개정 2(head edfffe45e7)가 그 선택을 담음", digest: "sha256:cb765b9365710c72256594f94d912e5712b3c716481d1397d0883b01ca8d0c30"}
---

# 차례 잠금 대기가 바쁜 Windows 러너에서도 거절하지 않게 하기

## Intent

`key_vault::tests::repeated_contention_never_refuses_a_launch`(8개 실행이 동시에 시작해 25회 반복)가 Windows 랜딩 게이트에서 간헐적으로 실패해요. 처음은 게이트 49258138487(2026-12-14, 10.2초 만에 두 번), 이번은 게이트 49934227634(2026-12-17)예요. 같은 테스트가 게이트 49889769176과 49896978095에서는 통과해서 간헐 실패예요. 이 테스트가 막는 것은 "경합 중인 고르기가 거절되지 않고 차례를 얻는다"이고, 실패하면 GLM 키 돌려쓰기가 있는 사용자의 실행이 `key_turn_busy`로 멈춰요.

읽은 사실(2026-12-17 KST, 모두 이 저장소와 게이트 로그에서 읽음):

- 거절 사유는 `the turn lock of the project folder proj-0123abcd is held by another launch`예요(`target/leader/gate-49934227634-failed.log`의 panic 줄, `src/key_vault.rs:2935:25`, round 0). 이 문구는 만들기가 `AlreadyExists`를 받은 뒤 대기 창이 끝났을 때만 나와요(`src/key_vault.rs:1595-1601`, 창 끝 `1614-1616`). 접근 거부(`PermissionDenied`) 분기의 문구는 `cannot be taken (os error 5)`라서(`1607-1609`, `1583-1586`) 이번 실패는 `SPEC-20261213-key-turn-delete-pending`이 고친 창이 아니에요.
- 테스트가 2.427초에 끝났어요(같은 로그의 FAIL 줄). 대기 창 `TURN_LOCK_WINDOW_MS`가 2000ms(`src/key_vault.rs:75`)라서, 거절은 창이 다 끝난 때에 났어요.
- 앞선 SPEC `SPEC-20261213-key-turn-delete-pending`의 Risks가 이 문구를 이미 예상했어요("아주 바쁜 러너에서는 `is held by another launch`로 끝날 수 있어요").

좁힌 창: 락을 쥔 실행의 임계 구역은 읽기, 임시 파일 쓰기와 `sync_all`, 이름 바꾸기, 락 삭제예요(`src/key_vault.rs:1666-1681`, `1349-1360`). 8개가 같이 시작하면 일곱 번째와 여덟 번째 실행은 앞선 실행 여섯 개의 임계 구역 합을 기다려요. 고정 창 2초는 "락 하나가 오래 걸리는 것"이 아니라 "줄 전체가 끝나는 시간"을 재고 있어서, 줄은 계속 움직이는데도 뒤쪽 실행이 거절될 수 있어요. 이것이 가장 그럴듯한 원인이고 아직 Windows에서 관측하지 않았어요(추정).

다른 후보: 임계 구역 끝의 락 삭제가 실패해도 `let _ = fs::remove_file(...)`로 버려져요(`src/key_vault.rs:1681`). 삭제가 실패하면 락 파일이 낡은 락 기준 `TURN_LOCK_STALE_MS`(10초)까지 남아 모든 대기자가 같은 문구로 거절돼요. 이것도 같은 로그만으로는 가려낼 수 없어요(추정, 관측하지 않음). 사용자가 두 후보를 모두 고치기로 골랐어요(2026-12-17, 리더 결정 노트): 이 SPEC은 앞의 것을 대기 방식으로, 뒤의 것을 삭제 재시도로 고쳐요(D-3). 두 후보 중 어느 쪽이 이 실패의 원인인지는 이 SPEC도 주장하지 않아요. 효과는 수정 전·후 Windows 재현으로 확인해요(AC-7).

## Docs

같은 프로젝트의 실행이 한꺼번에 여러 개 시작돼도, 앞선 실행이 락을 계속 넘겨 주는 동안은 뒤쪽 실행이 `key_turn_busy`로 멈추지 않고 기다려요. 같은 락 파일이 대기 창 내내 그대로이면 지금처럼 멈추고, 그때의 사유에 기다린 시간과 본 락 파일 수가 붙어요. Windows에서 실행이 자기 락을 지우다 접근 거부를 받으면, 락을 그대로 남겨 뒤 실행을 낡은 락 기준까지 막지 않고 대기 창 안에서 삭제를 다시 시도해요.

## Non-goals

- `TURN_LOCK_WINDOW_MS`, 재시도 간격, `TURN_LOCK_STALE_MS`를 바꾸지 않아요. 시간 상한만 올리는 것은 수정이 아니에요.
- 락 방식(`create_new` 파일)을 `flock`이나 `File::try_lock`으로 바꾸지 않아요(결정 137B).
- 접근 거부 분기(`SPEC-20261213-key-turn-delete-pending`), 낡은 락 삭제, 다른 운영체제의 동작은 바꾸지 않아요.
- 삭제가 접근 거부가 아닌 다른 오류로 실패하거나 Windows가 아닌 호스트에서 실패하는 경우의 처리는 바꾸지 않아요(지금처럼 버려요).
- 테스트 `repeated_contention_never_refuses_a_launch`의 모양(8개 × 25회)과 단언을 바꾸지 않아요. 사용자가 3df3d7a185에서 승인한 모양이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When a create of the turn lock finds a lock file that is a different file from the one found on the previous attempt, the launcher shall restart its wait window.
- REQ-2 (REQ-1): IF the identity of the lock file cannot be read, THEN the launcher shall keep the wait window it has.
- REQ-3 (REQ-1): IF the same lock file is still there when the wait window ends, THEN the launcher shall refuse with `key_turn_busy` saying the lock is held by another launch.
- REQ-4 (REQ-1): IF the launcher has waited `TURN_LOCK_STALE_MS` since its first attempt, THEN the launcher shall refuse with `key_turn_busy` whatever lock file is there.
- REQ-5: When the launcher refuses because the lock is held by another launch, the launcher shall state in the reason the milliseconds it waited and the number of different lock files it saw. · failure: none — the reason is built from two numbers the wait loop already holds
- REQ-6: When the removal of the launcher's own turn lock is refused with permission denied on Windows, the launcher shall retry the removal within the wait window.
- REQ-7 (REQ-6): IF the removal is still refused when the wait window ends, THEN the launcher shall leave the lock file in place and return the pick it recorded.

## Acceptance

- AC-1 (REQ-1): 락 파일이 대기 창(2초)보다 긴 동안 계속 새 파일로 바뀌다가 풀리면 만들기가 락을 얻어요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_wait_restarts_when_the_lock_file_changes)'`
- AC-2 (REQ-3): 같은 락 파일이 창 내내 그대로이면 창이 끝난 뒤에만 `key_turn_busy`(held by another launch)로 거절하고 파일은 남아요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_same_file_to_the_window_end_refuses)'`
- AC-3 (REQ-4): 락 파일이 끝없이 바뀌어도 `TURN_LOCK_STALE_MS`가 지나면 거절해요(짧은 상한을 이음새로 줘서 확인) · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_wait_ends_at_the_ceiling_whatever_changes)'`
- AC-4 (REQ-2): 락 파일의 정체를 읽을 수 없으면 지금과 같은 고정 창으로 거절해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_unreadable_identity_keeps_the_fixed_window)'`
- AC-5 (REQ-5): 거절 사유에 기다린 시간(ms)과 본 락 파일 수가 있고 키 이름이나 값은 없어요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_refusal_reports_the_wait_and_the_files_seen)'`
- AC-6 (REQ-1, REQ-3): 기존 잠금·키 돌려쓰기 테스트가 고치지 않고 통과하고 `repeated_contention_never_refuses_a_launch`도 그대로 통과해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(key_vault::tests::)'` 그리고 `cargo nextest run --offline --locked --test key_rotation_cli --test key_vault_cli --test key_names_cli --test key_helper_cli --test launcher_key_vault`
- AC-7 (REQ-1): Windows 러너에서 같은 테스트를 임시로 16개 × 100회로 넓힌 커밋이 수정 전 head에서 한 번 이상 `held by another launch`로 실패하고 최종 head에서는 세 번 모두 통과해요. 수정 전 head가 세 번 안에 실패하지 않으면 기준을 met으로 적지 않고 uncertain으로 보고해요 · verify: manual, 두 head에서 `moai card ci-check <card> --generation <g> --os win` 후 `gh run view <run-id> --log`의 해당 테스트 줄 인용
- AC-8 (REQ-1): 카드 체크가 `result=PASS`예요 · verify: `moai check affected --card <base>..<head>`
- AC-9 (REQ-5): 소스를 읽는 스캔이 행 변경 없이 통과해요 · verify: `cargo nextest run --offline --locked --test home_write_scan --test home_env_readers`
- AC-10 (REQ-6): Windows 분기에서 삭제가 접근 거부를 두 번 받은 뒤 지워지고 락이 남지 않아요(삭제 호출을 이음새로 줘서 확인) · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_removal_waits_out_a_denied_remove_on_windows)'`
- AC-11 (REQ-7): 삭제가 창 끝까지 접근 거부면 락 파일을 남기고 기록한 pick을 돌려줘요. Windows가 아닌 분기와 다른 오류는 삭제를 한 번만 시도해요 · verify: `cargo nextest run --offline --locked --lib -E 'test(=key_vault::tests::turn_lock_removal_denied_to_the_window_end_keeps_the_pick) | test(=key_vault::tests::turn_lock_removal_tries_once_off_windows_and_on_other_errors)'`

## Scope

- write: `src/key_vault.rs`, `.moai/specs/SPEC-20261217-key-vault-turn-lock-wait/`
- read-only: `tests/home_write_scan.rs`, `tests/home_env_readers.rs`, `tests/key_rotation_cli.rs`
- forbidden: `Cargo.toml`, `TURN_LOCK_WINDOW_MS`·`TURN_LOCK_RETRY_MS`·`TURN_LOCK_STALE_MS` 값 변경, 기존 단언 삭제나 완화, Docker

## Plan

1. 재현 커밋(최종 head에는 넣지 않아요): 같은 테스트를 16개 × 100회로 넓히고 거절 사유의 기다린 시간과 본 락 파일 수를 찍고(REQ-5의 숫자를 먼저 넣어요), 락 삭제가 실패하면 그 오류 번호도 찍어서, 수정 전 head를 Windows 러너에서 세 번 돌려요. 락 하나가 계속 남은 실패(본 파일 수 1, 삭제 오류 있음)와 줄이 움직이는 실패(본 파일 수가 2 이상)를 가려요. 이 숫자는 효과를 설명하는 데 쓰고, 두 수정은 이 숫자와 상관없이 해요.
2. 이음새와 실패하는 테스트: `take_turn_lock_with`가 대기 창과 상한을 받게 하고, 락 삭제를 같은 방식의 이음새(`remove_turn_lock_with(path, windows, window, remove)`)로 빼고, AC-1~AC-5, AC-10, AC-11 테스트를 추가해요(AC-1과 AC-10은 여기서 실패해야 해요).
3. 수정: 락 파일의 정체(만든 시각, 없으면 고친 시각)가 지난 시도와 다르면 창을 다시 시작하고, 상한 `TURN_LOCK_STALE_MS`에서 끝내요. 정체를 읽지 못하면 지금과 같은 창이에요. `advance_turn`의 끝에서 Windows의 접근 거부는 `TURN_LOCK_RETRY_MS` 간격으로 `TURN_LOCK_WINDOW_MS` 안에서 다시 지우고, 끝까지 안 되면 락을 남기고 pick을 돌려줘요. doc 주석과 `@cc:careful`을 맞춰요.
4. guard mutant(창 다시 시작 제거, 상한 제거, 정체 못 읽을 때 창 다시 시작, 거절 사유의 숫자 제거, 삭제 재시도 제거, 삭제 재시도의 `windows &&` 제거, 삭제 실패를 pick 실패로 올림)를 돌려 각 테스트가 빨개지는지 확인해요.
5. 같은 재현 커밋을 최종 head 위에서 Windows 러너에 세 번 돌려요(AC-7). 그 뒤 `## Result`를 채우고 READY를 써요.

## Risks

- 원인은 Windows에서 아직 관측하지 않았어요. 1단계의 숫자가 답해요. 두 수정(대기 방식, 삭제 재시도)을 모두 넣은 최종 head에서도 Windows 재현이 `held by another launch`로 실패하면, 이 SPEC이 짚지 못한 원인이에요. 그때는 효과가 있다고 적지 않고 uncertain으로 보고하고 SPEC을 다시 개정해요.
- 삭제 재시도가 다른 원인으로 죽은 코드일 수 있어요. 사용자가 이것까지 고르기로 했고(D-3), 이음새 테스트가 분기를 지켜요. 재현에서 삭제 오류가 한 번도 안 찍히면 Result에 그렇게 적어요.
- 삭제 재시도는 접근 거부가 계속될 때 `advance_turn`의 반환을 최대 대기 창만큼 늦춰요. pick은 이미 기록한 뒤라서 값은 같아요.
- 락 파일의 만든 시각 해상도가 거칠면 새 파일을 같은 파일로 봐서 창이 다시 시작되지 않아요. 그 경우는 지금의 고정 창과 같아서 지금보다 나빠지지 않아요(REQ-2).
- 새 락이 계속 만들어지는 바쁜 줄에서 한 실행이 오래 밀릴 수 있어요. 상한 10초가 그 끝이에요.
- 같은 테스트가 다른 이유(기록 쓰기, 락 삭제)로 Windows에서 실패하면 다른 결함이에요. 말없이 이 수정에 섞지 않아요.

## Interview

- Q1: 대기 방식만 고칠지(선택지 1), 삭제 재시도까지 함께 고칠지(선택지 2) → A: 선택지 1 + 2 승인 (2026-12-17 13:19 KST, 사용자. 리더 노트 15614·15616). 그 선택을 개정 2에 넣었어요(D-3).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 대기 창을 "같은 락 파일이 그대로 있는 시간"으로 재요: 다른 락 파일이 보이면 창을 다시 시작해요 | 거절은 창 2.0초가 끝난 뒤 `AlreadyExists`에서 났고(로그 2.427초, 문구 `held by another launch`), 고정 창은 줄 전체의 길이를 재요. 줄이 움직이는 동안은 기다리고 멈춘 락만 거절하는 것이 앞선 SPEC의 "일시적 거절은 기다린다"와 같은 원리예요 | 창 다시 시작 제거 |
| D-2 | 고르지 않은 선택지: (a) `TURN_LOCK_WINDOW_MS`만 올리기, (b) 테스트를 결정적 시드나 느슨한 한도로 바꾸기 | (a)는 카드가 수정이 아니라고 했고 멈춘 락의 거절도 같이 늦춰요. (b)는 사용자가 승인한 테스트 모양을 약화해요(`docs/later.md` 2026-12-14 줄의 두 안 가운데 시간 한도 재기는 REQ-5의 숫자가 대신해요) | 해당 없음 |
| D-3 | 채택: Windows에서 자기 락 삭제가 접근 거부면 대기 창 안에서 다시 지우고, 끝까지 안 되면 락을 남기고 pick을 돌려줘요(`src/key_vault.rs:1681`) | 사용자가 선택지 1과 2를 모두 고르기로 했어요(2026-12-17 13:19 KST, 리더 결정 노트). 같은 로그로 두 후보를 가릴 수 없어서 둘 다 고쳐요. 접근 거부만 기다려요: 다른 운영체제의 접근 거부는 진짜 권한 문제예요(앞선 SPEC의 D-1과 같은 이유) | 삭제 재시도 제거 |
| D-4 | 한 실행이 기다리는 총 상한은 기존 `TURN_LOCK_STALE_MS`(10초)예요 | 새 상수를 만들지 않아요. 낡은 락 기준 이상은 기다릴 이유가 없어요 | 상수를 따로 두기 |

## Result

수정 head `dc890b80b540495566a7b2c580186a66d6d12cf9`예요(앞선 `a5b385f848`에 락 파일 정체를 생성시각과 수정시각 쌍으로 읽는 수정을 더했어요).

- AC-1 (REQ-1): met · `turn_lock_wait_restarts_when_the_lock_file_changes` 통과: macOS 43/43, Windows 러너 3/3(1.391·1.372·1.406초). 앞선 head `a5b385f848`은 Windows에서 이 테스트가 3번 모두 실패했고(`lock files seen: 1`, NTFS 파일명 터널링이 생성시각을 이어받아 락 파일 교체를 같은 파일로 읽었어요) 정체를 쌍으로 바꿔 고쳤어요. 뮤턴트 M1·M1b(창 다시 시작 줄 삭제) exit 100.
- AC-2 (REQ-3): met · `turn_lock_same_file_to_the_window_end_refuses` 통과(macOS 43/43, Windows 러너에서도 통과).
- AC-3 (REQ-4): met · `turn_lock_wait_ends_at_the_ceiling_whatever_changes` 통과: macOS, Windows 러너 3/3(0.425·0.461·0.460초). 앞선 head에서는 Windows 3번 모두 실패(같은 원인)했어요. 뮤턴트 M2(상한 검사 제거) exit 100.
- AC-4 (REQ-2): met · `turn_lock_unreadable_identity_keeps_the_fixed_window` 통과. 뮤턴트 M3·M3b(읽지 못한 정체를 새 파일로 취급) exit 100.
- AC-5 (REQ-5): met · `turn_lock_refusal_reports_the_wait_and_the_files_seen` 통과. 뮤턴트 M4a(본 락 파일 수 제거)·M4b(기다린 ms 제거) exit 100. 사유에 키 이름이나 값은 없어요.
- AC-6 (REQ-1, REQ-3): met · `cargo nextest run --offline --locked --lib -E 'test(key_vault::tests::)'` 43/43 통과, `--test key_rotation_cli --test key_vault_cli --test key_names_cli --test key_helper_cli --test launcher_key_vault` 68/68 통과(기존 단언 변경 없음). Windows 러너에서 `repeated_contention_never_refuses_a_launch` 3/3 통과(4.589·4.834·4.316초).
- AC-7 (REQ-1): uncertain · 수정 전 head `8dbbf81eff`(16개 × 100회로 넓힌 커밋)를 Windows 러너에서 3번 돌렸는데 3번 모두 `result=PASS`였고 거절 줄은 한 번도 나오지 않았어요(run 49977030479 외 2건). 그래서 수정 전 실패를 이 방법으로 재현하지 못해 met으로 적지 않아요. 수정 전 실패 증거는 실제 랜딩 게이트의 두 실패예요: run 49934227634(round 0)와 run 49987836606(round 9, 7.758초, 라운드당 약 0.64초로 macOS의 약 0.12초보다 느려요, `held by another launch`). 최종 head(`dc890b80b5`) 위에 같은 16 × 100 프로브만 얹은 임시 커밋을 Windows 러너에서 3번 돌려 3번 모두 `result=PASS`(프로브 21.8·24.1·24.7초, 거절 0)였어요. 프로브 커밋은 제출에 넣지 않았어요.
- AC-8 (REQ-1): 제출 노트(READY)에 카드 체크 요약(`selection=card`, `result=`)을 인용해요. 그 요약이 `result=PASS`가 아니면 이 줄을 고쳐요.
- AC-9 (REQ-5): met · `cargo nextest run --offline --locked --test home_write_scan --test home_env_readers` 42/42 통과.
- AC-10 (REQ-6): met · `turn_lock_removal_waits_out_a_denied_remove_on_windows` 통과(macOS, Windows 러너에서도 통과). 뮤턴트 M5(재시도 조건 제거) exit 100.
- AC-11 (REQ-7): met · `turn_lock_removal_denied_to_the_window_end_keeps_the_pick`, `turn_lock_removal_tries_once_off_windows_and_on_other_errors` 통과. 뮤턴트 M6(Windows 아닌 분기에서도 재시도)·M7(삭제 실패를 pick 실패로 올림) exit 100.

대기가 빠진 창: 만들기 단계예요. 실제 게이트 실패(run 49987836606, round 9)는 사유가 `is held by another launch`인데, 이 문구는 락 만들기가 `AlreadyExists`를 받은 분기에서만 나와요(`src/key_vault.rs:1665`, 접근 거부 분기 `:1671`는 `cannot be taken (os error N)`이라는 다른 문구예요). 수정 전에는 이 분기가 첫 시도부터 잰 고정 2.0초 창(`TURN_LOCK_WINDOW_MS`)이 끝나면 거절했고, 줄이 계속 움직여도 같은 창이어서 줄 전체의 길이가 창을 넘으면 거절했어요. 수정 후에는 다른 락 파일이 보일 때마다 창을 다시 시작해요(`:1658`, 상한은 `TURN_LOCK_STALE_MS`). 지우기 단계(`:1742` 이하)는 실패 로그에 접근 거부 문구가 없어서 이 실패의 원인으로 확인하지 못했고, 승인된 선택지 2로 같이 고쳤어요(AC-10, AC-11). 두 실패 로그에는 락 삭제 오류 번호가 남지 않아서 어느 쪽이 실제 원인이었는지는 이 Result로 가려내지 못해요.

실행 방법: 뮤턴트는 `moai heavy-slot-acquire` 안에서 `cargo nextest run --offline --locked --lib -E <테스트>`를 15초 한도로 돌려 exit 100(빨강)만 인정했어요. Windows 증거는 `moai card ci-check <카드> --generation 1 --os win` 이에요.

후속 수정: 4.2651.1 릴리스 CI 2차(run 50033511508)의 macOS에서 `turn_lock_wait_restarts_when_the_lock_file_changes`가 `waited 5109 ms, lock files seen: 31`로 실패했어요. 그 러너는 락 파일 교체 한 번이 약 165 ms라서 40번 교체가 테스트 상한 5초를 넘었어요. 제품 코드와 상수(`TURN_LOCK_WINDOW_MS`, `TURN_LOCK_STALE_MS`)는 바꾸지 않았고 테스트 인자만 고쳤어요. 같은 모듈의 새 테스트를 같은 눈으로 봤어요.
- `turn_lock_wait_restarts_when_the_lock_file_changes`: 교체 30번, 창 500 ms, 상한 60초예요. 교체 한 번은 최소 20 ms(`REPLACE_PAUSE_MS`)라서 교체만으로 창을 넘고(30 × 20 = 600 > 500, 테스트가 이 부등식을 단언해요) 재시작이 없으면 창에서 끝나요. 느린 러너에서는 교체 30번이 약 5초(30 × 165 ms)라 상한 60초에 12배 여유가 있어요. 첫 교체는 첫 락 파일을 보기 전이라 재시작이 없으므로 한 번이 창 안에 들어야 하는데, 창 500 ms는 관측된 165 ms의 세 배예요. `calls == 교체 횟수 + 1`과 `start.elapsed() > window` 단언은 그대로예요.
- `turn_lock_wait_ends_at_the_ceiling_whatever_changes`: 같은 첫 교체 문제가 있었어요(창 100 ms보다 교체가 오래 걸리면 상한이 아니라 창에서 거절해요). 창 500 ms, 상한 1초로 올렸고 단언은 그대로예요.
- `turn_lock_removal_denied_to_the_window_end_keeps_the_pick`: 창 100 ms 안에 두 번째 호출이 오는지를 단언했어요. 느린 러너에서 정지가 길면 한 번만 부르고 끝날 수 있어서 창을 1초로 올렸어요.
- 나머지 새 테스트는 닫는 호출이 즉시 끝나서 속도와 무관하고, 상한 단언(`waited < ceiling`, 5초)은 150 ms 창에 33배 여유라서 그대로 뒀어요.
- 확인: 교체 시간을 165 ms로 늘려 느린 러너를 흉내 낸 실행에서 `turn_lock::` 12개가 모두 통과했어요(교체 테스트 5.465초). 같은 흉내에서 고치기 전의 천장 테스트(창 100 ms)는 0.24초 만에 실패했어요(재시작 테스트의 고치기 전 인자 40번은 릴리스 CI 실패가 증거예요). 뮤턴트 M1(창 재시작 줄 제거)과 M2(상한 검사 제거)는 고친 테스트에서 exit 100이에요. macOS key_vault 43/43 통과예요. 이 수정의 macOS 증거는 다음 릴리스 CI 또는 랜딩 게이트예요.
