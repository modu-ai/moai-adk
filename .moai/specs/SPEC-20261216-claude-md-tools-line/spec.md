---
id: SPEC-20261216-claude-md-tools-line
title: "CLAUDE.md 관리 섹션의 tools 줄을 프로필에 맞추기"
status: approved
revision: 1
created: 2026-12-16
approval: {by: user, at: 2026-12-16, basis: "승인, 리더 노트 15461, 결정 로그 368", digest: "sha256:40cff45a2ae4942f9eed995c89a0f7f1d7209501d752bd9b75e5b7d42256aed4"}
---

# CLAUDE.md 관리 섹션의 tools 줄을 프로필에 맞추기

## Intent

C-1050이 `.moai/project.yaml`의 tools를 Rust·TypeScript로 바꿨어요(결정 293). CLAUDE.md 관리 섹션의 한 줄은 `tools: Rust, Python`으로 남아 있어요. 관리 블록이 기준(rev 8) 뒤에 편집돼 `moai agents-plan`이 `conflict`를 내므로 docs/agents-md-maintenance.md 2번 규칙대로 그 한 줄을 손으로 고쳐요.

## Docs

CLAUDE.md 관리 섹션의 프로젝트 줄이 `tools: Rust, TypeScript`로 바뀌어요. 마커 쌍과 나머지 줄은 그대로예요.

## Non-goals

- 관리 섹션의 다른 줄과 그 위아래 어써드 본문은 바꾸지 않아요.
- `.moai/project.yaml`의 tools 값은 바꾸지 않아요(C-1050이 이미 Rust, TypeScript로 맞춰요).
- `moai agents-plan`·`agents-apply` 재생성은 하지 않아요(편집된 블록에 conflict를 내는 게 규칙이에요).

## Requirements

- REQ-1: The managed section of `CLAUDE.md` shall read `tools: Rust, TypeScript` on the project line, matching the profile's `tools`.
- REQ-2: The managed section shall keep exactly one marker pair, with no other managed line changed.
- REQ-3 (REQ-1): IF the managed tools line disagrees with the profile's `tools`, THEN the repo CLAUDE.md test shall fail.

## Acceptance

- AC-1 (REQ-1, REQ-2): 관리 섹션의 tools 줄이 `Rust, TypeScript`이고 마커 쌍이 하나예요 · verify: `cargo test --test repo_claude_md`
- AC-2 (REQ-2): `git diff --check`가 깨끗해요 · verify: `git diff --check`
- AC-3: 카드 체크가 result=PASS예요 · verify: `moai check affected --card <base>..<head>`

## Scope

- write: `CLAUDE.md`
- write: `.moai/specs/SPEC-20261216-claude-md-tools-line/`

## Plan

1. 이 SPEC을 초안하고 승인을 요청해요(`LANE-BLOCKED kind=decision`).
2. 승인 뒤 카드에 SPEC을 연결하고(`moai card spec C-1052 SPEC-20261216-claude-md-tools-line`) `card scope`로 CLAUDE.md를 더해요.
3. CLAUDE.md 관리 섹션의 tools를 `Rust, TypeScript`로 손으로 바꿔요(마커 쌍 유지, 다른 줄 무변경).
4. `cargo fmt --all` 뒤 `cargo test --test repo_claude_md`와 `git diff --check`를 돌려요.
5. 카드 체크 result=PASS로 READY해요.

## Risks

- 관리 섹션 편집은 `moai agents-plan`이 conflict를 내는 자리라 재생성 대신 손 수정이고, `tests/repo_claude_md.rs`가 프로필과의 일치를 검사해요.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인(2026-12-16, 사용자. 리더 노트 15461, 결정 로그 368).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `moai agents-plan` 재생성 대신 관리 줄 한 줄을 손으로 고쳐요. | docs/agents-md-maintenance.md 2번 규칙(2026-11-20 결정): 편집된 블록에 conflict | `agents-apply` 재생성 |
| D-2 | 값은 프로필의 `tools`(Rust, TypeScript)를 그대로 따라요. | 결정 293, C-1050 | 줄 되돌리기 |

## Result

구현: CLAUDE.md 관리 섹션의 tools 줄 한 줄(`Rust, Python` → `Rust, TypeScript`, 커밋 b3893e423f). 마커 쌍과 다른 줄, `.moai/project.yaml`은 무변경이에요.

확인: `cargo test --test repo_claude_md` 25 passed 0 failed(종료 0, heavy slot), `git diff --check` 깨끗. REQ-3는 전달 상태에서 선행조건이 거짓으로 충족돼요 — 관리 줄과 프로필이 일치해 불일치가 없고, tests/repo_claude_md.rs는 tools 줄을 단정하지 않아요(호스트와 마커 수만 검사).

남은 것: 카드 체크(`moai check affected --card`)는 READY에서 돌려요.
