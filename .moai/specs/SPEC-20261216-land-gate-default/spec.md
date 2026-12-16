---
id: SPEC-20261216-land-gate-default
title: "랜딩 게이트를 GitHub 기본으로 되돌려 프로필에 새기기"
status: draft
revision: 1
created: 2026-12-16
---

# 랜딩 게이트를 GitHub 기본으로 되돌려 프로필에 새기기

## Intent

커밋 b5e92c601e(2026-12-14)가 `.moai/project.yaml`의 `work_flow`에 `"land_gate": "local"` 줄을 되살려 2026-12-16 하루 동안 랜딩 네 장이 Mac에서 60~90분씩 돌았어요. 사용자 결정 370으로 리더가 작업 사본에서 그 줄을 지웠지만 커밋에는 남아 있어, tip을 새로 꺼내는 레인은 로컬 게이트로 되돌아가요. 이 변경은 그 줄을 커밋에서 지워 GitHub 게이트(land-gate.yml, Linux·Windows)가 기본임을 프로필에 새겨요.

## Docs

none: 프로필 키 하나를 지워 제품 동작은 원래 기본(GitHub 게이트)으로 돌아가고, 읽는 사람이 별도로 알릴 동작 변화는 없어요.

## Non-goals

- land-gate.yml 워크플로와 랜딩 명령의 변경.
- `full_set_every`, `card_check`, `flow`, `integration_branch` 등 다른 프로필 키의 변경.

## Requirements

- REQ-1: When the integration tip's `.moai/project.yaml` is read, the profile shall name no `work_flow.land_gate` key. · failure: none — the change removes one line; the landing gate falls back to the product default (the GitHub gate) and the rest of the file stays byte-for-byte.
- REQ-2 (REQ-1): IF the profile keeps `work_flow.card_check: "actions"`, THEN the card check shall keep running through `moai card ci-check`. · failure: none — the key is untouched.

## Acceptance

- AC-1 (REQ-1, REQ-2): 통합 브랜치의 `.moai/project.yaml`에 land_gate 줄이 없고 work_flow는 `card_check: actions`를 담아요 · verify: `moai work-flow-plan --project .`
- AC-2 (REQ-2): 카드 체크 결과 result=PASS예요 · verify: `moai card ci-check <card> --generation <g>`

## Scope

- write: `.moai/project.yaml`, `.moai/specs/SPEC-20261216-land-gate-default/`
- read-only: `src/card/land/` 랜딩 게이트 읽는 경로
- forbidden: `land-gate.yml`, `src/card/land/` 동작 변경, 다른 프로필 키

## Plan

1. tip의 `.moai/project.yaml`에서 `"land_gate": "local"` 줄 하나를 지우고 커밋해요.
2. `moai work-flow-plan --project .`로 게이트 기본 복귀를 확인해요.
3. 카드 검사는 `moai card ci-check`으로 만들어요.

## Risks

- 프로필을 읽는 기존 테스트가 land_gate 줄을 기대하면 빨개요 — 그 테스트는 기본값 기대로 고쳐요(게이트 약화 금지).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `land_gate` 키를 프로필에서 완전히 뺀다(기본값에 맡긴다) | 사용자 결정 370(리더 채팅, 2026-12-16) | 줄을 다시 넣어 커밋 |
