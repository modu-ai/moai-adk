---
id: SPEC-20261218-continue-keeps-mode
title: "session-register --continue는 mode를 유지하고, 살아 있는 리더 항목은 이어받지 못해요"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 선택(리더 채팅 질문, 2026-12-18 12:52 KST): '승인 (Recommended)' — SPEC 1판 그대로(다른 --mode는 거절, 살아 있는 리더 리스는 --continue 거절)", digest: "sha256:71097270ff2dd29fac73179bbb5847f326bde7255a27436799cdd5f7d00ccaba"}
---

# session-register --continue는 mode를 유지하고, 살아 있는 리더 항목은 이어받지 못해요

## Intent

`session-register --continue`는 항목의 mode를 읽지 않아요(`src/lane_registry.rs`의 `continue_proof`). 그래서 같은 워크트리의 다른 세션이 리스가 살아 있는 리더 항목을 이어받을 수 있고, 이어받은 항목은 mode가 빠져요(`holds_live_leader`가 같은 인스턴스의 갱신만 리더로 보기 때문이에요). 리더 항목은 `card land --by leader` 권한과 묶여 있어서 보안 문제예요. 또 `/clear`는 항목의 4시간 리스를 끝내지 않아서, 호스트 세션이 없는 레인이 `held`로 남아 새 세션의 보통 등록이 `conflict`로 거절돼요. 이 요건 하나를 같이 풀어요: 리스가 살아 있어도 기록된 호스트 세션의 프로세스가 호스트에 없는 agent 항목은 `--continue`로 이어받아요.

## Docs

`moai session-register --help`의 `--continue` 설명이 바뀌어요. 리더 항목은 리스가 끝난 뒤에만 이어받고 mode는 그대로 남아요. agent 항목은 호스트 세션이 사라졌다면(`--lane-check`의 `host_session: absent`) 리스가 살아 있어도 다른 워크트리에서 이어받아요.

## Requirements

- REQ-1: When `session-register --continue`가 mode `leader`인 항목을 가리키고 그 항목의 리스가 끝나지 않았으면, the 명령 shall 거절하고 아무것도 쓰지 않아요 · failure: none — 거절이 안전한 동작이에요.
- REQ-2: When `--continue`가 항목을 이어받으면, the 명령 shall 이어받은 항목에 바뀌기 전 항목의 mode를 남겨요.
- REQ-3 (REQ-2): IF 호출이 준 `--mode`가 바뀌기 전 항목의 mode와 다르면, THEN the 명령 shall 거절하고 아무것도 쓰지 않아요.
- REQ-4: When `--continue`가 리스가 살아 있는 agent 항목을 가리키고 그 항목이 기록한 호스트 세션의 프로세스가 호스트에 없으면(`host_session: absent`와 같은 근거), the 명령 shall 워크트리가 달라도 그 항목을 이어받고 묵은 세션 id를 `previous_sessions`에 남겨요.
- REQ-5 (REQ-4): IF 호스트 세션 상태가 `present`이거나 읽을 수 없으면(`unknown`), THEN the 명령 shall 지금의 워크트리 증명으로 판정해요.

## Acceptance

- AC-1 (REQ-1): 리스가 살아 있는 리더 항목에 같은 워크트리의 다른 세션이 `--continue`를 하면 거절되고 레지스트리가 바뀌지 않아요 · verify: `cargo test --test session_registry_cli continue_refuses_a_live_leader_entry`
- AC-2 (REQ-2, REQ-3): 리스가 끝난 리더 항목을 정당하게 이어받은 뒤에도 항목의 mode가 `leader`로 남고, 다른 `--mode`를 주면 거절돼요 · verify: `cargo test --test session_registry_cli continue_keeps_the_mode_of_the_entry`
- AC-3 (REQ-4, REQ-5): 리스가 살아 있고 호스트 세션이 없는 agent 항목은 다른 워크트리에서도 이어받아져 `previous_sessions`에 묵은 id가 남고, 호스트 세션이 있거나 읽을 수 없는 항목은 지금처럼 워크트리가 다르면 거절돼요 · verify: `cargo test --test session_registry_cli continue_takes_a_lane_whose_host_session_is_absent`
- AC-4: 기존 `--continue` 테스트가 그대로 통과해요 · verify: `cargo test --test session_registry_cli ac1_continue`

## Scope

- write: `src/lane_registry.rs`
- write: `src/leader_round/registration.rs`
- write: `tests/session_registry_cli.rs`
- write: `.moai/specs/SPEC-20261218-continue-keeps-mode/spec.md`

## Plan

1. `continue_proof`가 항목의 mode와 리스를 읽어 REQ-1을 거절로 만들고, 호스트 세션 상태를 읽어 REQ-4를 증명으로 더해요.
2. 이어받은 항목이 바뀌기 전 항목의 mode를 쓰고(REQ-2), 다른 `--mode`는 거절해요(REQ-3).
3. 시작 조건: `SPEC-20261217-session-registry-cleanup`의 카드가 먼저 랜딩해야 해요. 두 카드가 같은 등록 코드를 바꿔요.
4. 뮤턴트: 리더 항목 거절 한 줄, mode 유지 한 줄, 호스트 세션 absent 증명 한 줄을 각각 지우면 AC-1, AC-2, AC-3이 실패해야 해요.

## Interview

- none: 카드 본문과 리더의 관찰 노트 15584가 세 요건의 근거와 결정을 이미 담고 있어요.

## Result

Built on the tip `f16cbc6681`; the draft and approval commits were replayed from the earlier base `9952efa010`.

- REQ-1: `continue_proof` (`src/lane_registry.rs`) refuses an entry of mode `leader` whose lease has not ended and writes nothing. Pinned by `continue_refuses_a_live_leader_entry`.
- REQ-2, REQ-3: the continued entry keeps the mode of the replaced entry (`carried_mode`, already present, now pinned), and `register_with` refuses a `--mode` that differs from the entry's mode before anything is written. A entry with no recorded mode also refuses a given `--mode`. Pinned by `continue_keeps_the_mode_of_the_entry`.
- REQ-4, REQ-5: `host_state_of` wraps the existing `host_wake::host_session_state` probe that `--lane-check` uses; only a live `agent` entry whose host session is absent resumes from any worktree, with the old id first in `previous_sessions`. A present or unreadable host session keeps the worktree proof. Pinned by `continue_takes_a_lane_whose_host_session_is_absent`.
- Docs: the `--continue` text of `session-register --help` (`src/ops/session_register.rs`, added to the card scope after approval); no help fixture under `tests/fixtures/help/` holds it.
- Not changed: `src/leader_round/registration.rs` (`holds_live_leader` needs no change because a live leader entry is refused and an ended one keeps its mode).
- Checks run: the whole `session_registry_cli` target 47 passed, with `session_id_source`, `session_registry_owner_id`, `lane_team_names`, `lane_safe_to_reset` and `session_lane_check_cli` all passing; `cargo clippy --all-targets -D warnings` exit 0. Not run: Windows targets.
