---
id: SPEC-20261217-session-registry-cleanup
title: "세션·등록 정리 묶음: 리더 전용 finish, 리더 리스 자동 연장, assign 배정 풀이, 끝난 세션 이어받기, 범위 거절 글"
status: draft
revision: 1
created: 2026-12-17
---

# 세션·등록 정리 묶음

## Intent

later.md 정리(결정 298·301, 백업 줄 240·242·243·267·280)의 다섯 가지를 한 묶음으로 고쳐요: 리더 전용 `card finish`, 리더 세션이 살아 있는 동안의 리스 자동 연장, `card assign`의 배정자 풀이, 같은 이름·프로젝트 끝난 세션의 이어받기, `card check` 범위 거절 글에 그 경로를 덮는 열린 카드 넣기.

## Docs

- `card finish`의 리더 전용 게이트: 등록된 리더 세션만 받아요.
- 리더 리스는 리더 세션이 살아 있는 동안 상태 줄이 훅이 자동으로 늘려요(오늘처럼 lease가 만료되는 일이 없어요).
- `card assign --auditor`는 레지스트리의 전체 세션 id나 레인 이름을 받고, 둘로 풀리지 않는 짧은 id는 거절 글을 내요.
- 같은 이름·같은 프로젝트의 끝난 세션은 워크트리가 달라도 `--continue`로 이어받아요.
- `card check`의 범위 거절 글이 그 경로를 덮는 열린 카드를 함께 이름해요.

## Non-goals

- `card finish`의 착지 증명·판정 검사·기준 요건은 그대로예요.
- 리더 리스 자동 연장은 쓰기 권한을 넓히지 않아요(기존 `session-register renew`를 부르는 것).
- 배정 풀이는 짧은 id 추측을 하지 않아요(풀 수 없으면 거절).

## Requirements

- REQ-1: When `card finish` runs with `--by leader`, the command shall accept it only when the calling session is the session of the registry's live leader entry.
- REQ-2 (REQ-1): IF the calling session is not that session, THEN the command shall refuse with a message that names the holder.
- REQ-3 (REQ-1): IF the registry holds no live leader entry, THEN `card finish --by leader` shall be refused as it refuses today.
- REQ-4: While the leader session is alive, the statusline (or the session's hook path) shall renew the leader registry lease automatically.
- REQ-5 (REQ-4): IF the leader session ends, THEN the lease shall not be renewed and expires as it does today.
- REQ-6: When `card assign --auditor` is given a value, the command shall resolve it to a registry session by full session id or by lane name.
- REQ-7 (REQ-6): IF the value resolves to neither, THEN the command shall refuse with a message naming what it tried.
- REQ-8 (REQ-6): IF the value names a session that does not hold a live lease, THEN the command shall refuse with the lease state in the message.
- REQ-9: When `session-register --continue` runs for a session whose name and project match an ended entry, the command shall resume that entry even when the worktree differs.
- REQ-10 (REQ-9): IF the entry is resumed, THEN the resumed entry shall keep its mode.
- REQ-11 (REQ-12): IF `card check` refuses a path outside the reservation scope, THEN the refusal shall name the open card whose reservation covers that path, when one covers it.
- REQ-12: IF a refusal of this SPEC happens, THEN the command shall leave the ledger as it was.

## Acceptance

- AC-1 (REQ-1, REQ-2): 리더 세션이 아닌 호출의 `card finish --by leader`는 거절돼요 · verify: `cargo test --test card card_finish_leader_gate_cli::`
- AC-2 (REQ-3): 살아 있는 리더의 리스가 상태 줄 갱신 때 늘어나요 · verify: `cargo test --test session_registry_cli statusline_renews_a_live_leader_lease`
- AC-3 (REQ-4, REQ-5): `card assign`이 레인 이름과 전체 id를 풀고 짧은 id·죽은 세션은 거절해요 · verify: `cargo test --test card card_assign_auditor_resolution_cli::`
- AC-4 (REQ-6): 같은 이름·프로젝트의 끝난 세션이 워크트리가 달라도 이어받아요 · verify: `cargo test --test session_registry_cli continue_resumes_an_ended_session_across_worktrees`
- AC-5 (REQ-7, REQ-8): 범위 거절이 덮는 열린 카드를 이름하고 아무것도 쓰지 않아요 · verify: `cargo test --test card card_check_scope_refusal_names_the_cover::`
- AC-6: card 체크가 result=PASS예요 · verify: `moai card ci-check C-1062 --generation 1`

## Scope

- write: `src/session_register.rs`
- write: `src/card/finish.rs`
- write: `src/card/work.rs`
- write: `src/card/take_scope.rs`
- write: `src/statusline.rs`
- write: `src/ops/card.rs`
- write: `tests/card/card_finish_leader_gate_cli.rs`
- write: `tests/card/card_assign_auditor_resolution_cli.rs`
- write: `tests/card/card_check_scope_refusal_names_the_cover.rs`
- write: `tests/session_registry_cli.rs`
- write: `.moai/specs/SPEC-20261217-session-registry-cleanup/`

`src/ops/card.rs` is a shared file of the profile: its wiring runs under `card line-lease`.

## Plan

1. 이 SPEC을 초안하고 승인을 요청해요(`LANE-BLOCKED kind=decision`).
2. 승인 뒤 카드에 SPEC을 연결하고 `card scope`로 위 파일들을 더해요. `src/ops/card.rs` 배선은 line-lease로 해요.
3. 실패하는 픽스처 테스트를 먼저 써요(다섯 항목 각각).
4. REQ-1: `src/card/finish.rs`의 `--by leader` 게이트가 레지스트리 리더 항목을 읽어 호출 세션과 비교해요. REQ-3: 상태 줄 갱신 경로가 리더 항목을 발견하면 `session-register renew`를 부르요. REQ-4: `src/ops/card.rs`의 `Assign`이 레지스트리 조회로 풀이해요. REQ-6: `src/session_register.rs`의 `--continue`가 이름·프로젝트 일치로 끝난 항목을 이어받아요. REQ-7: `src/card/take_scope.rs` 거절 글이 `card query --reservations`의 덮는 카드를 이름해요.
5. `cargo fmt --all` 뒤 GitHub 카드 체크로 READY해요.

## Risks

- REQ-3의 자동 연장은 리더가 살아 있음의 증거가 필요해요: 상태 줄 갱신은 리더 세션 자신의 환경에서 도는 것이므로 그 호출이 리스를 늘리는 것이 안전해요. 다른 세션이 대신 늘리는 길은 만들지 않아요.
- REQ-6은 워크트리가 달라진 이어받기가 예약을 건드리지 않는지 테스트로 확인해요(예약은 그대로, 등록만 이어받기).

## Interview

- none: 승인 전이에요. 승인 선택에 Q1(이 SPEC 1판 승인)을 담아 물어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 리더 전용 판정은 레지스트리의 live 리더 항목 세션과 호출 세션의 일치예요. | later.md 240("등록된 리더 세션만 받기") | 문자열 비교로 완화 |
| D-2 | 리스 자동 연장은 상태 줄 갱신 경로에서만 해요. | later.md 242(훅이나 상태 줄이 늘리기), 다른 쓰기 경로 추가 금지 | 별도 훅 추가 |
| D-3 | 배정 풀이는 전체 id·레인 이름 두 가지예요. 짧은 id는 추측하지 않고 거절해요. | later.md 267(오늘 배정 혼선 두 번) | 짧은 id 접두 풀이 |
| D-4 | 끝난 세션 이어받기는 이름·프로젝트 일치로 하고 모드를 유지해요. | later.md 280 | 워크트리 일치 요구 유지 |
| D-5 | 범위 거절 글의 덮는 카드는 `card query --reservations`로 찾아요. | later.md 243 | 글만 고치기 |

## Result

아직 없음. 승인·구현 뒤 채워요.
