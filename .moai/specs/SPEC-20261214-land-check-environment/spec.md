---
id: SPEC-20261214-land-check-environment
title: "랜딩 로컬 검사가 작업 폴더 위치와 세션 변수 때문에 실패하지 않아요"
status: approved
revision: 1
created: 2026-12-14
approval: {by: user, at: 2026-12-14, basis: "사용자 결정(기본값대로 승인, 2026-12-14 15:03 KST; 리더 USER-DECISION 노트 15234, 결정 로그 2026-12-14 15:03 KST 행)", digest: "sha256:5df4aec8a186eef06f3de43b37eec5dbbc3c9a538deda70ba67bec2809a7c2fe"}
---

# 랜딩 로컬 검사가 작업 폴더 위치와 세션 변수 때문에 실패하지 않아요

## Intent

랜딩 로컬 검사(단독 `card land`, `--resolve-tree` 조인, `land_gate: local`, 배치의 로컬 폴백)가 코드와 상관없는 두 가지 환경 때문에 늘 FAIL이에요.

1. 검사용 작업 폴더가 시스템 임시 폴더에 있어요(`src/card/land/batch.rs` `place`). `tests/hook_path_boundary_cli.rs`의 `lasting_checkout`은 빌드 폴더가 임시 폴더이면 panic해서 `fp_*` 3건이 FAIL이에요.
2. 랜딩을 돌린 세션의 `CLAUDE_CODE_SESSION_ID`가 검사 프로세스까지 전달돼요. 그래서 `hooks_cli`의 `mixed_line_merge_*` 3건이 레인 거절 문구를 받아 FAIL이에요.

이 SPEC은 `SPEC-20261210-land-join-private-worktree` REQ-1(작업 폴더는 기본 체크아웃 밖, 시스템 임시 폴더)을 **기본 체크아웃 루트에 `node_modules`가 없는 프로젝트에 한해** 바꿔요. 그 SPEC의 이유(위로 올라가는 모듈 해석이 기본 체크아웃의 낡은 `node_modules`에 닿음)가 성립하는 프로젝트는 오늘 그대로예요.

## Docs

랜딩을 돌리는 사람을 위한 것이에요. Rust 프로젝트처럼 루트에 `node_modules`가 없으면 검사 작업 폴더가 `<프로젝트>/target/land-workshop/` 아래에 생겼다가 검사가 끝나면 지워져요. 세션 안에서 랜딩해도 검사는 세션이 없는 것처럼 돌아요.

## Interview

- none: 초안을 쓸 때까지 사용자에게 물은 것은 없어요. 선택지는 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- GitHub 랜딩 게이트의 동작.
- 테스트 스위트의 변경(`tests/hook_path_boundary_cli.rs`, `tests/hooks_cli.rs`).
- 의존성 설치 규칙, 실패 로그 폴더의 위치와 이름, heavy slot 규칙.
- 세션 변수 말고 다른 환경 변수.

## Requirements

- REQ-1: When the checker places the private worktree of a landing check and the root of the primary checkout holds no `node_modules`, it shall create the worktree in a per-run folder under `<project>/target/land-workshop/`.
- REQ-2 (REQ-1): IF that per-run folder cannot be created, THEN the run shall be refused as `check_not_started` with the reason, and nothing is landed.
- REQ-3: While the root of the primary checkout holds a `node_modules`, the checker shall keep the per-run folder under the system temporary directory, as today.
- REQ-4: The processes of a landing check (the dependency install, the check program and the steps of the wide run) shall not see `CLAUDE_CODE_SESSION_ID` or `CODEX_THREAD_ID`.
- REQ-5: When a check has ended, the checker shall put both variables back as they were before it · failure: none — a variable that cannot be put back is a variable of a process that is about to end.
- REQ-6: When a run ends, the checker shall delete only the per-run folder it made · failure: none — the removal is the one of today, on the same exit paths.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-6): 루트에 `node_modules`가 없는 픽스처에서 검사 프로그램이 보는 작업 폴더가 `<project>/target/land-workshop/` 아래이고, 끝나면 그 실행 폴더만 지워지며, 폴더를 만들 수 없으면 `check_not_started`예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_check_env_)'`
- AC-2 (REQ-3): 루트에 `node_modules`가 있는 픽스처에서는 작업 폴더가 기본 체크아웃 밖 시스템 임시 폴더예요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_check_env_)'`
- AC-3 (REQ-4, REQ-5): 호출자가 두 변수를 지정해도 검사 프로그램은 둘 다 보지 못하고, 랜딩 뒤 기록에는 호출자 세션이 그대로 남아요 · verify: `cargo nextest run --locked --offline --test card -E 'test(land_check_env_)'`
- AC-4 (REQ-1): 기존 랜딩 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test card -E 'test(card_land) or test(land_join_place_cli::) or test(boundary_world)'`
- AC-5 (REQ-1, REQ-4): 이 저장소의 일회용 복제본과 임시 원장에서 `CLAUDE_CODE_SESSION_ID`를 넣은 채 빌드한 바이너리로 단독 `card land`를 돌리면 `hook_path_boundary_cli`의 `fp_*`와 `hooks_cli`의 `mixed_line_merge_*`가 통과해요 · manual: 실행 명령, 검사 로그의 summary 줄, 두 테스트 묶음의 통과 줄

## Scope

- write: `.moai/specs/SPEC-20261214-land-check-environment/spec.md`
- write: `src/card/land/batch.rs`
- write: `tests/card/land_join_place_cli.rs` (새 `land_check_env_` 테스트와 옛 위치를 못박은 단언)
- write: `tests/card/card_land_batch_cli.rs`, `tests/card/card_land_sync_cli.rs`, `tests/card/card_land_boundary_cli.rs`, `tests/fixtures/land_boundary/land_git_calls.txt`, `tests/fixtures/land_boundary/land_batch_git_calls.txt`, `tests/fixtures/land_boundary/land_sync_git_calls.txt` (작업 폴더 경로를 못박은 곳만, 단언 의도는 그대로)
- read-only: `src/session_current.rs`, `src/check_affected.rs`, `src/card/land.rs`, `src/landcore/worktree.rs`, `tests/hook_path_boundary_cli.rs`, `tests/hooks_cli.rs`
- forbidden: `CLAUDE.md`, `.moai/project.yaml`, 검사 단계·선택의 축소, 작업 폴더 밖 삭제, 원격 설정, Docker

## Plan

1. RED: `land_check_env_` 테스트(AC-1~AC-3)를 먼저 쓰고 실패를 기록해요.
2. `batch.rs` `place`: 기본 체크아웃 루트의 `node_modules` 유무로 실행 폴더의 부모를 고르고, `tempfile`의 `tempdir_in`으로 만들어요. 정리 코드는 그대로예요.
3. `batch.rs` `run`: `session_current::SOURCES` 변수를 검사 동안 빼고 끝나면 되돌리는 가드를 둬요(`EnvDefault`와 같은 방식).
4. 옛 위치를 못박은 단언과 골든을 갱신하고, AC 테스트, 카드 체크, guard mutant, AC-5 실측을 돌려요.

## Risks

- 작업 폴더가 기본 체크아웃 안으로 들어가면 위로 올라가며 파일을 찾는 도구가 기본 체크아웃의 `.cargo/config.toml` 같은 설정을 만날 수 있어요. 2026-12-10 전까지 이 저장소의 검사 트리는 `target/land-batch/` 아래에 있었고, 지금 레인 워크트리도 `.claude/worktrees/` 아래에서 검사해요.
- 루트에는 `node_modules`가 없고 하위 폴더에만 있는 JS 프로젝트는 `target/` 아래로 가요. 하위 폴더의 `node_modules`는 작업 폴더에서 위로 올라가는 경로에 없어서 닿지 않아요.
- 프로젝트 자체가 임시 폴더 아래에 있으면 `target/`도 임시 폴더라 `fp_*`는 전과 같이 거절해요.
- 세션 변수를 빼는 동안 같은 프로세스의 다른 스레드가 읽으면 비어 보여요. 랜딩은 검사 동안 원장을 쓰지 않아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 작업 폴더는 기본 체크아웃 루트에 `node_modules`가 없으면 `<project>/target/land-workshop/`, 있으면 지금처럼 시스템 임시 폴더예요. | 결정 로그 12-14 14:59 KST 행의 방향(`target/` 아래)을 이 저장소에 적용하면서, 임시 폴더로 옮긴 이유(기본 체크아웃의 낡은 `node_modules`로 해석이 새서 실제 JS 프로젝트의 랜딩이 거절됨)가 성립하는 프로젝트는 지켜요. | 대안 A: 모든 프로젝트를 `target/` 아래로(위 JS 프로젝트 문제가 돌아올 수 있어요). 대안 B: 위치는 그대로 두고 `hook_path_boundary_cli`가 `MOAI_BOUNDARY_TEST_WORLD`를 쓰게 해요(제품 동작 변경 없음) |
| D-2 | 빼는 변수는 제품이 세션 id를 읽는 두 이름(`CLAUDE_CODE_SESSION_ID`, `CODEX_THREAD_ID`)이에요. | 검사 결과가 랜딩을 돌린 세션에 따라 달라지면 안 돼요. `card ci-check`도 같은 변수를 빼고 검사해요. | 대안: `CLAUDECODE` 등 다른 표지도 빼요 |

## Result

구현과 검증이 끝났어요(rev 1, 승인 digest는 그대로예요). 구현 head `2090cdc86f`, base `ff66c1214a`.

**구현**
- `src/card/land/batch.rs` `new_workshop`: 기본 체크아웃 루트에 `node_modules`(링크 포함)가 없으면 실행별 작업 폴더를 `<project>/target/land-workshop/` 아래에 만들고, 있으면 지금처럼 시스템 임시 폴더에 만들어요(REQ-1, REQ-3). 폴더를 만들 수 없으면 `check_not_started`예요(REQ-2). 정리 코드는 그대로라 자기 실행 폴더만 지워요(REQ-6).
- `without_session`과 `EnvHidden`: 의존성 설치, 검사 프로그램, 넓은 검사가 도는 동안 `CLAUDE_CODE_SESSION_ID`·`CODEX_THREAD_ID`를 이 프로세스에서 빼고, 끝나면(오류 경로 포함) 기록보다 먼저 되돌려요(REQ-4, REQ-5).
- 테스트: `tests/card/land_join_place_cli.rs`의 `land_check_env_*` 7개와 `batch.rs`의 가드 단위 테스트 1개. 옛 시스템 임시 폴더 위치를 못박던 단언 3곳과 골든 하네스는 새 위치로 갱신했고 의도는 그대로예요.

**검증**
- RED: 구현 전 `land_check_env_` 5개 실패 2개 통과(exit 100), 구현 뒤 7/7 통과(exit 0).
- AC-1~AC-3: `cargo nextest run --locked --offline --test card -E 'test(land_check_env_)'` 통과. AC-4: `-E 'test(card_land) or test(land_join_place_cli::) or test(boundary_world)'` 380/380 통과(exit 0).
- 가드 뮤턴트 10줄, 모두 해당 테스트가 exit 100으로 실패했고 되돌렸어요.
- AC-5 실측(head `2090cdc86f`, `<project>/target/land-workshop/` 아래 분리 워크트리, `CLAUDE_CODE_SESSION_ID`가 설정된 세션에서): 세션 변수를 둔 채 `fp_*`+`mixed_line_merge_*` 37건은 35 통과 2 실패(exit 100, `mixed_line_merge_is_added_to_the_force_push_question`, `mixed_line_merge_is_recorded_in_observe_after_a_force_push`), 두 변수를 뺀 채(검사 자식 환경) 37/37 통과(exit 0). `fp_*`는 작업 폴더가 `target/` 아래라 두 경우 모두 통과해요. 실제 `card land`는 통합 브랜치를 옮기므로 돌리지 않고 검사기가 만드는 조건(위치와 환경)을 재현했어요.
- 위험 경로: 작업 폴더 정리는 `land_check_env_`의 첫 테스트가 실제 실행에서 자기 실행 폴더만 지우는지 확인해요.
- 남은 일: Linux·Windows 실행은 not_run. 고친 뒤 설치는 리더의 몫이에요(초록 팁에서).
