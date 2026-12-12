---
id: SPEC-20261204-git-hooks-common-folder
title: "연결된 워크트리의 훅 계획이 git이 읽는 공통 hooks 폴더를 잡고 nothing_to_apply가 남은 훅 설치를 놓치지 않음"
status: approved
revision: 1
created: 2026-12-04
branch: spec/git-hooks-common-folder-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 ANSWER(2026-12-04): 사용자가 리더 창의 선택 질문(AskUserQuestion)에서 \"승인 (추천)\"을 골랐어요. 옵션은 (a) SPEC대로. 대상은 이 SPEC 의 개정 1이고, 리더가 같은 approval digest 를 다시 읽어 확인했어요. 승인 질문에 넣은 digest 는 이 SPEC 이 승인 전에 기록한 값이에요.", digest: "sha256:dc6d7dbb03fc1198aa6dc484b7f0786a7c0766f2c7e503effac0cdebf56bae16"}
---

# 연결된 워크트리의 훅 계획이 git이 읽는 공통 hooks 폴더를 잡고 nothing_to_apply가 남은 훅 설치를 놓치지 않음

## Intent

`moai update`의 git 보호 훅 계획(`git_hooks/mod.rs`의 `hooks_folder`)이 연결된 워크트리 안에서 실행되면 `.git` 파일의 `gitdir:`을 그대로 따라 `.git/worktrees/<name>/hooks`를 이름하지만, git은 연결된 워크트리에서 공통 폴더(`<repo>/.git/hooks`)의 훅을 읽으므로(`git rev-parse --git-path hooks`가 그렇게 답함) 설치된 보호 훅이 아무 동작도 하지 않을 수 있어요(리더 실측 2026-12-04, land-c707 워크트리). 함께 고칠 것: `update.rs`의 `writes` 계산이 `layer.git_hooks.writes()`를 세지 않아 훅 설치가 남아 있어도 미리보기가 `nothing_to_apply: true`를 내고 화면이 '할 일 없음'이라고 해요. 읽는 사람은 연결된 워크트리에서 update를 도는 레인과 NeXT-Flow 보호를 켜는 사용자예요.

## Docs

연결된 워크트리에서 `moai update`가 훅 계획을 보면 이제 git이 실제로 훅을 읽는 폴더를 이름해요. 예: 워크트리 안에서 `git rev-parse --git-path hooks`가 `<repo>/.git/hooks`를 프린트하면 계획의 `hooks_folder`도 그 폴더예요. `core.hooksPath`가 `.git/hooks` 아닌 폴더를 가리키면 아무것도 설치하지 않고 `/moai project` 9단계와 같은 형태의 이유(`git runs hooks from <that folder>`)를 실어요. 훅 설치가 남아 있으면 update 미리보기가 더 이상 `nothing_to_apply: true`를 내지 않아요. 이 변화는 `/moai project` 9단계의 보호 훅 절차 문서와 함께 읽어요.

## Non-goals

- reference-transaction 훅의 동작과 보호 기록(`moai/integration-branch` 읽기)은 그대로예요 — 이 SPEC은 폴더 계산과 보고만 고쳐요.
- `src/hook_engine.rs`·`src/hook_guards.rs`의 훅 런타임은 만지지 않아요.
- 잘못된 폴더(`.git/worktrees/*/hooks`)에 이미 설치된 훅의 자동 삭제는 하지 않아요 — 목록만 보여요(결정 D-2).
- `/moai project` 9단계의 문장은 이미 core.hooksPath를 다루므로 바꾸지 않아요.
- project.md 9단계가 "never a linked worktree"로 이미 금지한 것과 달리, update 쪽은 워크트리에서 돌아가는 현실을 올바른 폴더로 다루는 것이 이 카드의 요지예요.

## Requirements

- REQ-1: When the git hooks plan runs inside a linked worktree, the plan shall name the hooks folder that git actually reads — the folder `git rev-parse --git-path hooks` prints — instead of the worktree's own `.git/worktrees/<name>/hooks`. · failure: none — the wrong-folder install is the failure this REQ removes, and a git that cannot answer keeps today's refusal with its reason
- REQ-2 (REQ-1): IF `git config --get core.hooksPath` names a folder other than the repository's `.git/hooks`, THEN the plan shall install nothing and carry the reason in the same form `/moai project` step 9 prints (`not applied: git runs hooks from <that folder>`)
- REQ-3: The update preview shall count a pending git-hooks write — an install or an older-hooks move — in its `writes`, so a waiting hook install is never reported as `nothing_to_apply`

## Acceptance

- AC-1 (REQ-1): 임시 저장소에 연결된 워크트리를 만들어 훅 계획이 공통 hooks 폴더(또는 core.hooksPath)를 이름하고, 설치한 reference-transaction 훅이 실제로 실행되는 것을 Rust 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test git_hooks_cli`
- AC-2 (REQ-2): `core.hooksPath`가 다른 폴더를 가리킬 때 설치가 비어 있고 이유가 project 9단계 문구와 같은 형태로 실리는 것을 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test git_hooks_cli`
- AC-3 (REQ-3): 훅 설치가 남아 있을 때 update 미리보기의 `nothing_to_apply`가 `false`인 것을 테스트가 보여 줘요 · verify: `cargo nextest run --locked --offline --test update_git_hooks_cli`

## Scope

- write: `src/git_hooks/mod.rs`, `src/update.rs`, `tests/git_hooks_cli.rs`, `tests/update_git_hooks_cli.rs`, `.moai/specs/SPEC-20261204-git-hooks-common-folder/**`
- read-only: `src/card/guard.rs`(core.hooksPath 문구 선례), `src/hook_guards.rs`, `skills/moai/workflows/project.md`, `skills/moai/references/flows/next-flow.md`
- forbidden: reference-transaction 훅 스크립트 내용과 보호 기록의 변경, `src/hook_engine.rs`·`src/hook_guards.rs`, 잘못된 폴더 훅의 사용자 확인 없는 삭제

## Plan

1. RED: `git_hooks_cli`에 연결 워크트리 회귀 테스트(공통 폴더 이름 + 설치된 훅의 실제 실행)와 core.hooksPath 사유 테스트, `update_git_hooks_cli`에 nothing_to_apply 테스트를 넣고 실패를 기록해요. guard-mutant 줄도 준비해요(tier 2).
2. `hooks_folder`를 `git rev-parse --git-path hooks` 1차로 바꾸고, `core.hooksPath`를 읽어 다른 폴더면 설치 없이 사유를 실어요(project 9단계 문구와 같은 형태).
3. `update.rs`의 `writes`에 `layer.git_hooks.writes()`를 더해요.
4. `moai tdd` 사이클, `moai check affected --card`, SPEC Result.
5. 잘못된 폴더 확인 방법(아래 결정 D-2에 명시)을 카드 노트와 SPEC Result에 남겨요.

## Risks

- `git rev-parse --git-path hooks`는 저장소 안에서만 답해요 — git이 없거나 저장소 밖이면 오늘의 거절 문구가 그대로 나오는지 테스트로 묶어요.
- `nothing_to_apply`에 git_hooks가 들어오면 update 화면·픽스처의 기존 핀 몇 개가 깨질 수 있어요(C-720의 핀 깨짐과 같은 종류) — 깨지는 핀 파일은 같은 세대의 `card scope` 확장 사유로 기록하고 이어 붙여요.
- `core.hooksPath`가 저장소 안의 다른 폴더(예: `.githooks`)를 가리키는 프로젝트는 설치 없이 사유를 실어요 — project 9단계가 이미 그 프로젝트를 '보호 안 됨'으로 보고하므로 같은 판단이에요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 훅 폴더의 1차 출처는 `git rev-parse --git-path hooks`예요 | 카드 본문 할일 1 · git의 연결 워크트리 훅 규칙(commondir) · `git rev-parse --git-path hooks` 실측(리더, 2026-12-04) | 기존 fs 파싱으로 복귀 |
| D-2 | 잘못된 폴더(`.git/worktrees/*/hooks`)의 확인 방법은 읽기 전용 점검(`git rev-parse --git-path Worktrees 목록`으로 각 워크트리 gitdir의 hooks 폴더에 reference-transaction 파일이 있는지 나열)이고, 삭제는 사용자 확인 뒤에만 해요 | 카드 본문 할일 4 | 자동 정리는 별도 승인 카드로 |
| D-3 | `nothing_to_apply` 계산에 `layer.git_hooks.writes()`를 넣어요(별도 '남은 일' 줄이 아니라) | 카드 본문 할일 2의 첫 선택지 | 별도 표시로 전환 |

## Interview

- Q1: 워크트리 안에서 보호 훅이 안 돼요 — update는 어떻게 고쳐요? → A: 리더 실측(2026-12-04)과 카드 C-721의 할일 그대로, git에게 훅 폴더를 묻고 core.hooksPath가 다른 폴더면 설치하지 않아요. 잘못된 폴더의 훅은 목록만 보고 지우지는 않아요.
