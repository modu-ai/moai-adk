---
id: SPEC-20261215-leader-lookup
title: "리더 찾기: `--name leader`가 `leader-<project>` 항목을 찾게 하기"
status: draft
revision: 1
created: 2026-12-15
---

# 리더 찾기: `--name leader`가 `leader-<project>` 항목을 찾게 하기

## Intent

런처(`moai cc|glm -l`)는 리더를 `leader-<project>`로 등록하는데, `moai lane-run prompt`와 스킬 문서는 `moai session-register --show --name leader`로 찾아요. 리더가 살아 있어도 `free`가 나와서 레인이 배차를 기다리지 않고 스스로 카드를 잡을 수 있어요 (C-1056).

## Docs

스킬 문서와 lane-run prompt의 명령 표기는 그대로 두고 그대로 동작해요.

## Non-goals

- 레지스트리의 거절 규칙을 바꾸지 않아요.
- `src/lane_registry.rs`와 `skills/moai`는 바꾸지 않아요.

## Requirements

- REQ-1: When `--show`, 등록(갱신), `--release`가 `--name leader`를 받고 살아 있는 `leader` 항목이 없으며 `leader-<project>` 항목이 살아 있으면, the command shall `leader-<project>` 항목을 대상으로 하고 그 이름을 답한다.
- REQ-2: The command shall 살아 있는 `leader` 항목을 우선하고, 둘 다 없으면 `free`로 답한다.
- REQ-3 (REQ-1): IF 다른 세션이 리더 항목을 갱신하거나 등록하려 하면, THEN the command shall 지금처럼 거절하고 레지스트리를 그대로 둔다.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): `leader_lookup_*` 테스트가 통과해요 · verify: `cargo test --offline --locked --test session_registry_cli`

## Scope

- write: `src/ops/session_register.rs`
- write: `tests/session_registry_cli.rs`
- write: `.moai/specs/SPEC-20261215-leader-lookup`
- forbidden: `src/lane_registry.rs`

## Plan

`resolve_name`을 `src/ops/session_register.rs`에 두고 실패 테스트를 먼저 써요.

## Risks

`--name leader`를 쓰던 갱신·해제가 `leader-<project>` 항목에 닿아요. 세션 id와 `instance` 검사는 그대로예요.

## Interview

없어요.

## Decisions

`src/lane_registry.rs`는 C-1103이 잡고 있어 ops 층에서 풀어요.

## Result

- `src/ops/session_register.rs`의 `resolve_name`이 `--show`, 등록(갱신), `--release`에 적용돼요.
- `tests/session_registry_cli.rs`에 `leader_lookup_*` 테스트를 더했어요.
- `cargo test --offline --locked --test session_registry_cli`: 고치기 전 39개 통과, 3개 실패(종료 코드 101).
- 고친 뒤 42개 모두 통과했어요(종료 코드 0).
- `src/lane_registry.rs`는 바꾸지 않았어요.
