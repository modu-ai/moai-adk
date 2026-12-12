---
id: SPEC-20261210-cleanup-pages
title: "worktree-remove-plan and apply share a page, and the build-folder trim runs by the same page"
status: approved
revision: 1
created: 2026-12-11
approval:
  by: user
  at: 2026-12-11
  basis: "사용자 선택(리더 채팅 — 리더가 사용자에게 직접 물어 승인받음, 사용자 결정 60), 결정 로그 207행, 카드 노트 14381: 전부 기본값대로 승인(명령 수정까지 — 실제 삭제 실행은 랜딩 뒤 리더가 별도 확인), head 86b2e4b4df0c615b89fff89ac0c489daeccf6074"
  digest: sha256:95cf906bf2c140f49d6b1df8b85d09406bdfc2b93bd7ac7223f396a937e396db
---

# worktree-remove-plan and apply share a page, and the build-folder trim runs by the same page

## Intent

`.claude/worktrees`가 420G라 디스크 여유가 10% 문턱(랜딩 검사 실패선) 근처예요(리더 측정, 2026-12-10). 정리 카드(C-856, 사용자 결정 60)의 흐름 — plan을 사용자에게 보여 드리고 확인 → apply — 가 맞아떨어지지 않아요: apply가 plan을 같은 입력으로 **재계산**하는데(ops/worktree_remove_apply.rs의 "recomputes the plan"), plan이 예산(`DEFAULT_BUDGET_MS`)과 검사 수(`max_checked`)로 끊기므로 다음 실행은 다른 대상을 볼 수 있어요. plan이 이미 갖는 커서 정보(`last_checked`·`remaining`·`budget_spent`)를 apply가 같이 보게 해 plan과 apply가 같은 페이지를 봐야 해요. trim(빌드 폴더의 cargo 출력만 지움)도 같은 페이지로요.

## Docs

정리를 돌리는 사람에게: `worktree-remove-plan`이 내놓는 페이지(검사한 곳·남은 곳·trim 대상)를 apply가 그대로 받아 지워요 — 재계산이 다른 답을 내도 확인한 목록이 그대로예요. trim은 워크트리의 `target` 빌드 출력만 지우고 소스·git은 남아요.

## Non-goals

- 열린 카드의 워크트리, 예약이 살아 있는 것, 커밋 안 된 변경이 있는 것은 건드리지 않아요(카드 본문).
- plan·apply의 확인 절차(digest·permission-reference)와 `git worktree remove --force` 금지는 그대로예요.
- branch_gc와 cleanup 큐의 동작은 바뀌지 않아요.

## Requirements

- REQ-1: `worktree-remove-plan` shall name the page it examined — the cursor it stopped at (`last_checked`), the count it left (`remaining`) and whether the budget spent — so an apply can ask for that exact page.
- REQ-2: `worktree-remove-apply` shall take the plan's page (cursor and count) and recompute the plan bounded by that page, so the removal list is the one the user confirmed, not a fresh recomputation's.
- REQ-3: The build-folder trim shall run by the same page: the trim entries of the confirmed page are trimmed by the apply, and the trim entries of later pages wait for their own plan and confirm.
- REQ-4: Every dangerous-path execution (a link at the target, an ordinary folder in its place, an open file under it) shall keep today's fail-closed behavior — the discard-world tests pin it.

## Acceptance

- AC-1 (REQ-1, REQ-2): RED→GREEN — plan이 커서·remaining을 답하고, apply가 같은 페이지로 같은 목록을 지워요(재계산이 달라져도) · verify: 버림 세계 테스트(임시 HOME·가짜 릴리스 없이 worktree_gc의 테스트 관행 따름)
- AC-2 (REQ-3): RED→GREEN — trim이 confirmed 페이지의 trim 항목만 지우고 나머지 페이지는 자기 plan을 기다려요 · verify: 버림 세계 테스트
- AC-3 (REQ-4): 링크·일반 폴더·열린 파일은 오늘처럼 fail-closed · verify: 버림 세계 테스트(worktree_cleanup.rs의 TEMPORARY·reserved_path 관행)
- AC-4 (REQ-3): 정리 뒤 `git worktree list` 수와 디스크 여유를 전후로 적어요 · verify: 카드 노트(실행은 리더·사용자 확인 뒤)

## Scope

- write: `.moai/specs/SPEC-20261210-cleanup-pages/spec.md`, `src/worktree_gc.rs`, `src/ops/worktree_remove_apply.rs`, `src/worktree_cleanup.rs`, `tests/worktree_gc_pages.rs`, `tests/worktree_cleanup_cli.rs`
- read_only: `src/worktree_new.rs`, `src/branch_gc.rs`, `src/worktree_move.rs`
- forbidden: `src/hook*`, `src/program.rs`, `src/card/**`, `src/ledger/**`

## Plan

1. plan 응답에 페이지(커서·remaining·budget_spent)가 이미 담기는지 확인하고 없으면 더하기; apply가 페이지 플래그를 받아 재계산을 그 페이지로 한정.
2. trim도 페이지로(확인된 페이지의 trim 항목만 apply가 지움).
3. 버림 세계 테스트(임시 HOME·가짜 폴더·링크·일반 폴더·열린 파일)로 REQ 전부 고정; 실행은 리더가 사용자 확인 뒤.

## Risks

- apply가 재계산을 페이지로 한정하면 "다른 대상을 지우는" 실수는 줄지만, 페이지가 오래되어 실제 상태와 어긋나면 제거 전 재검사(apply의 re-check)가 거절해요 — 그 거절이 안전 쪽이에요.
- trim은 `target`의 cargo 출력만 지우는 현재 판정(`build_folders`)을 바꾸지 않아요 — 바꾸면 소스·git을 잃을 위험이 있어요.

## Interview

- none: 모든 기본값은 리더 디스패치(C-856, 2026-12-10 24:xx KST)와 사용자 결정 60이 정했어요 — plan→확인→apply의 페이지 일치, trim 첫 슬라이스, 위험 경로 실행은 READY에.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | plan이 검사한 페이지(커서·remaining·budget_spent)를 apply가 받아 재계산을 그 페이지로 한정해요 | 리더 지시(C-856); 재계산이 다른 대상을 보면 확인이 무의미해요 | 재계산 전체로 되돌려요 |
| D-2 | trim도 같은 페이지로 — 확인된 페이지의 trim 항목만 지워요 | 리더 지시; trim도 대상이 달라질 수 있어요 | trim을 plan 전체로 돌려요 |
| D-3 | 위험 경로(링크·일반 폴더·열린 파일)는 오늘의 fail-closed 유지 | 리더 지시(READY 필수); 삭제 카드라 스킵 불가 | 없음 — 절대 완화 금지 |
