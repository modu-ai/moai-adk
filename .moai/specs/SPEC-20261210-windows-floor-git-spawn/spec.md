---
id: SPEC-20261210-windows-floor-git-spawn
title: "Resolve bare git spawns in the five floor-listed files"
status: approved
revision: 1
created: 2026-12-10
approval:
  by: user
  at: 2026-12-10
  basis: "leader-moai-adk의 위임 승인 요청(결정 131)에 대한 사용자 선택과 자율 진행 지시, 결정 로그 156행"
  digest: "sha256:6dc8f76b2792b1fc4db51aa3750bb35533754c664540e993bdd7262b303d4a39"
---

# Resolve bare git spawns in the five floor-listed files

## Intent

릴리스 실행 48364982772의 Windows 검사에서 제품의 bare-git 스폰이 "git could not run: program not found"로 실패했어요. 비바닥 경로 59파일은 C-893 슬라이스 D로 이미 `crate::program::resolve("git")` 해상도를 적용했고, 하한 목록에 들어 이번에 남은 다섯 파일(src/hook_guards.rs 6곳·src/hook_engine.rs 2곳·src/go_state.rs 3곳·src/secret_deny.rs 1곳·src/worktree_include.rs 1곳, 합계 13곳)에 같은 기계 치환을 적용해요. 해상도는 못 찾으면 bare name을 그대로 돌려 macOS·Linux의 기존 동작은 바뀌지 않아요.

## Docs

`none:` 테스트 픽스처와 제품의 스폰 해상도만 바뀌고 사용자에게 보이는 동작은 Windows에서 "git을 못 찾는" 실패가 사라지는 것 외에는 변화가 없어요.

## Requirements

- REQ-1: src/hook_guards.rs의 bare `Command::new("git")` 스폰 여섯 곳 shall `crate::program::resolve("git")`로 해상도를 적용해 바꾼다.
- REQ-2: src/hook_engine.rs의 bare `Command::new("git")` 스폰 두 곳 shall 같은 해상도를 적용해 바꾼다.
- REQ-3: src/go_state.rs의 bare `Command::new("git")` 스폰 세 곳 shall 같은 해상도를 적용해 바꾼다.
- REQ-4: src/secret_deny.rs의 bare `Command::new("git")` 스폰 한 곳 shall 같은 해상도를 적용해 바꾼다.
- REQ-5: src/worktree_include.rs의 bare `Command::new("git")` 스폰 한 곳 shall 같은 해상도를 적용해 바꾼다.
- REQ-6: 다섯 파일의 변경 shall 이 치환만이고, `crate::program::resolve`가 못 찾으면 bare name을 그대로 돌려 macOS·Linux의 기존 경로와 결과가 같게 한다.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-4, REQ-5, REQ-6): 다섯 파일에서 남은 bare 스폰이 0이고, `cargo fmt --all` 후 세션 id 없이 실행한 `moai check affected --card 053221c6bf1b9c11f7dad86e267d9dcceb292f79..<head>`의 모든 단계가 exit 0이어요(기존 가드·훅 테스트가 그대로 통과해 REQ-6을 보여요) · verify: `grep -c 'Command::new("git")' src/hook_guards.rs src/hook_engine.rs src/go_state.rs src/secret_deny.rs src/worktree_include.rs` 모두 0
- AC-2 (REQ-1..REQ-6): 다음 릴리스 실행의 Windows 검사에서 이 다섯 모듈 관련 실패가 0이어요 · verify: 해당 릴리스 실행 로그(실측은 CI — 그 전까지 이 기준은 열어 둠)

## Interview

- Q1: 하한 목록 다섯 파일의 bare git 스폰 해상도를 이 SPEC으로 승인할까요? → A: "승인"(사용자 위임 결정 131과 자율 진행 지시 2026-12-09 23:35 KST, 결정 로그 156행; 승인 digest는 요청 전 `moai spec show`가 출력한 `sha256:6dc8f76b2792b1fc4db51aa3750bb35533754c664540e993bdd7262b303d4a39`).

## Result

- AC-1: met — `grep -c 'Command::new("git")'` 다섯 파일 모두 0(해상도 13곳: hook_guards 6·hook_engine 2·go_state 3·secret_deny 1·worktree_include 1); `env -u CLAUDE_CODE_SESSION_ID moai check affected --card 053221c6bf1b9c11f7dad86e267d9dcceb292f79..ca30cc055036042d4747aedaea920e698dd0463b` result=PASS(diff_check=0 fmt=0 ledger=0 clippy=0 windows_clippy=0, git_env_scrub 하한 재보정 포함, 로그 target/check-affected-ca30cc055036/summary.txt)
- AC-2: not_run — 다음 릴리스 실행의 Windows 검사 실측 대기(카드 기준 4, `card submit --keep-open 4`로 열어 둠)

## Scope

- write: `src/hook_guards.rs`, `src/hook_engine.rs`, `src/go_state.rs`, `src/secret_deny.rs`, `src/worktree_include.rs`

## Plan

1. 다섯 파일에 슬라이스 D와 같은 치환을 적용한다.
2. `cargo fmt --all` 후 AC-1의 grep과 check affected를 실행한다.
3. SPEC Result를 채우고 제출한다. Windows 실측(AC-2)은 다음 릴리스 실행으로 남긴다.
