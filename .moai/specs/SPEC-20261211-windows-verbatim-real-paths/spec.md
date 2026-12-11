---
id: SPEC-20261211-windows-verbatim-real-paths
title: "Keep real paths in git's spelling where the product stores or compares them"
status: draft
revision: 1
created: 2026-12-11
---

# Keep real paths in git's spelling where the product stores or compares them

## Intent

Windows에서 `fs::canonicalize`는 `\\?\C:\…` 형태(verbatim)를 돌려줘요. 제품이 이 값을 그대로 저장하거나 git이 알려 준 `C:/…` 철자와 비교하면 같은 폴더를 다르게 판정하고, 슬래시 조인은 os error 123으로, git 인자는 "could not create leading directories"로 실패해요. 릴리스 실행 48644978825의 Windows 실패 가운데 제품 쪽 원인 16개와 같은 계열 2개를 한 헬퍼로 고쳐요. macOS·Linux에서는 canonical 경로가 그대로여서 동작이 바뀌지 않아요.

## Docs

`none:` 사용자에게 보이는 명령과 출력은 Windows에서 같은 폴더를 다르게 판정하던 실패가 사라지는 것 외에 달라지지 않아요.

## Requirements

- REQ-1: The `install::plain_path` helper shall return a path without the Windows verbatim prefix (`\\?\` and `\\?\UNC\`) and every other path with the same bytes as it was given.
- REQ-2: The `install::canonical_plain` helper shall return the canonical path of an existing folder without the verbatim prefix.
- REQ-3 (REQ-2): IF the folder does not exist, THEN `install::canonical_plain` shall return the same error that `fs::canonicalize` returns.
- REQ-4: The work tree identity report shall name the folders git reported through `install::canonical_plain`.
- REQ-5: The lane reset check shall compare the session folder with the worktrees git lists through `install::canonical_plain`.
- REQ-6: The style and routing plans shall resolve the home folder through `install::canonical_plain`.
- REQ-7: The worktree apply step shall compare an existing worktree path with the target in one spelling and pass git the plain spelling of the target.
- REQ-8: The answer of the worktree apply step shall name the target path as it was given.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 헬퍼의 단위 테스트가 verbatim 두 접두사 제거, 그 밖의 경로 보존(UTF-8이 아닌 바이트 포함), 존재하지 않는 폴더의 오류를 보여요 · verify: `cargo nextest run --locked --offline --lib plain_path_tests`
- AC-2 (REQ-4, REQ-5, REQ-6, REQ-7, REQ-8): macOS·Linux에서 대상 통합 테스트가 그대로 통과해 canonical 경로가 바뀌지 않았음을 보여요 · verify: `cargo nextest run --locked --offline --test worktree_cli --test worktree_place_cli --test lane_safe_to_reset --test leader_round_cli --test reservation_repair_cli --test home_style_cli --test home_routing_cli`
- AC-3 (REQ-4, REQ-5, REQ-6, REQ-7, REQ-8): 다음 릴리스 실행의 Windows 검사에서 `lane_safe_to_reset`·`leader_round_cli`·`reservation_repair_cli`·`home_style_cli`·`worktree_cli`·`worktree_place_cli`의 verbatim 경로 실패가 0이어요 · verify: 해당 릴리스 실행 로그(실측은 CI — 그 전까지 이 기준은 열어 둠)

## Scope

- write: `src/install.rs`, `src/identity.rs`, `src/lane_reset.rs`, `src/home_style.rs`, `src/home_routing.rs`, `src/worktree.rs`, `tests/host_wake_cli.rs`

## Plan

1. `install::plain_path`·`canonical_plain`과 단위 테스트를 더한다.
2. 저장·비교 지점 다섯 곳(identity, lane_reset, home_style, home_routing, worktree)에 헬퍼를 적용한다.
3. `host_wake_cli` ac4가 세션 JSON을 `json!`으로 만들게 해 Windows 소켓 경로를 읽게 한다.
4. `cargo fmt --all` 후 `check affected --card`를 실행하고 SPEC Result를 채운다. Windows 실측(AC-3)은 다음 릴리스 실행으로 남긴다.
