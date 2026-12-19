---
id: SPEC-20261219-merged-branch-gc
title: "워크트리를 지울 때 머지된 그 브랜치도 함께 지워요"
status: approved
revision: 1
created: 2026-12-19
approval: {by: user, at: 2026-12-19, basis: "사용자 승인 2026-12-19 11:55 KST: SPEC-20261219-merged-branch-gc 1판, D-1~D-4 그대로, 리더 채팅 AskUserQuestion '승인'", digest: "sha256:506307e3967d21a54996e29340e863198df469f3d5783160ea77caff413cd42d"}
---

# 워크트리를 지울 때 머지된 그 브랜치도 함께 지워요

## Intent

로컬 브랜치가 계속 쌓여요. 2026-12-19에 이 저장소를 읽은 값은 로컬 브랜치 1028개(`git branch | wc -l`), 그중 639개가 `NeXT`에 머지됨(`git branch --merged NeXT | wc -l`)이고, 연결된 워크트리는 1206개예요. `branch-gc-plan`은 같은 날 `delete` 6개, `keep` 1022개를 답했어요(`moai branch-gc-plan . --integration-ref NeXT`). 남은 브랜치 대부분의 이유는 `checked_out`이에요: 브랜치를 쓰는 워크트리가 아직 있어서 못 지워요.

이미 있는 것은 이래요.

- 카드가 닫힐 때의 정리(`src/card/cleanup.rs`, SPEC-20261123-cleanup-outbox)는 그 카드의 워크트리와 브랜치를 함께 지워요.
- `branch-gc-plan`/`branch-gc-apply`(SPEC-20261123-branch-gc)는 이미 쌓인 머지된 브랜치를 읽기 전용 미리보기와 digest 확인 뒤 `git branch -d`로 지워요. 보존 ref(`main`, `master`, `v4`, `v2026.11.0`, `2026.11.0-rc.1`, `archive/` 아래, 통합 브랜치)는 그대로 둬요.

비어 있는 곳은 하나예요. 사용자가 미리보기로 확인한 워크트리를 지우는 명령 `worktree-remove-apply`(`--line` 형식 포함)는 워크트리만 지우고 브랜치를 남겨요. 그러면 워크트리를 지운 뒤에도 그 브랜치가 쌓이고, 사용자는 `branch-gc` 한 번을 더 돌려야 해요.

이 SPEC은 `worktree-remove-apply`가 워크트리를 지운 뒤 그 워크트리의 브랜치를 `branch-gc`와 같은 규칙으로 함께 지우게 해요. 브랜치 판정은 새로 만들지 않고 `branch_gc::plan`과 `branch_gc::delete_planned`를 그대로 써요(카드 정리가 쓰는 길과 같아요). 워크트리 삭제 확인(digest와 permission reference)은 바뀌지 않아요. 지우는 브랜치의 팁은 이미 통합 브랜치 안에 있어서 `git branch <이름> <팁>`으로 되살릴 수 있어요.

## Docs

`worktree-remove-apply`의 답에 워크트리마다 `branch` 항목이 더해져요(`deleted`, `kept`, `absent`, `failed`와 이름, 팁, 이유). `worktree-remove-plan`의 `remove` 후보에는 `branch_merged`가 더해져서, 미리보기에서 어느 브랜치가 따라 지워질 수 있는지 보여요. 예: 머지된 브랜치를 쓰던 워크트리를 지우면 `branch: {status: deleted}`가 나오고, 머지 안 된 브랜치는 `kept`와 `not_merged`로 남아요. 이미 쌓인 브랜치는 지금처럼 `branch-gc-plan` → `branch-gc-apply`로 정리해요.

## Interview

- Q1: 이 SPEC 1판(REQ-1~9·D-1~D-4)을 승인할까요? → A: 승인 — 리더 채팅 질문 2026-12-19 11:55 KST, C-760의 USER-DECISION 노트(approval_digest sha256:506307e3967d21a54996e29340e863198df469f3d5783160ea77caff413cd42d).

## Non-goals

- `worktree-gc-apply`(캐시 정리와 워크트리 삭제를 함께 하는 쪽)와 카드 정리 실행기. 앞의 것은 이 SPEC 밖이고 뒤의 것은 이미 브랜치를 함께 지워요.
- 원격 브랜치와 원격 추적 ref를 지우거나 읽는 일, fetch.
- 스쿼시나 리베이스로 들어간 브랜치. 팁이 통합 브랜치의 조상이 아니면 `not_merged`로 남겨요.
- 대문자 `-D`나 `--force`로 지우는 일, 보존 ref 목록을 바꾸는 일.
- 워크트리 삭제 확인(`plan_digest`, `line_digest`, permission reference)을 바꾸는 일. 브랜치는 삭제 뒤에 새 `branch_gc` 판정으로 따로 가르고, 확인 코드는 그대로예요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `worktree-remove-apply` has removed a worktree, the command shall delete that worktree's branch with `git branch -d` only when a branch plan read after the removal lists it as `delete`.
- REQ-2 (REQ-1): IF the branch plan cannot be read or lists the branch as `keep`, THEN the command shall keep the branch and report it as `kept` or `failed` with the plan's reasons; the worktree removal stays as it was.
- REQ-3: When `worktree-remove-apply` removed a worktree, the answer shall carry a `branch` entry for it with the branch name, its tip, the status `deleted`, `kept`, `absent` or `failed`, and the reasons. · failure: none — it reports what REQ-1 and REQ-2 did.
- REQ-4: While a branch is `main`, `master`, `v4`, `v2026.11.0`, `2026.11.0-rc.1`, under `archive/` or the integration branch, the command shall keep it with the reason `preserved`.
- REQ-5: While another worktree has the branch checked out or an active card reservation names it, the command shall keep the branch. · failure: none — it restates the `branch_gc` rules the plan applies.
- REQ-6: When `worktree-remove-plan` lists a `remove` candidate, the plan shall carry `branch_merged` for it: true when the branch tip is an ancestor of the integration tip. · failure: none — it only adds a field; the digests do not change.
- REQ-7: While a removed worktree had no branch (a detached head), the command shall report its `branch` entry as `absent` and run no branch command.
- REQ-8: When `worktree-remove-apply` removes no worktree, the command shall run no branch command and delete no branch. · failure: none — it pins the no-removal case.
- REQ-9: The `plan_digest` and every `line_digest` of the removal preview shall equal what the same inputs gave before this change. · failure: none — it pins that the confirmed list does not change.

## Acceptance

- AC-1 (REQ-1, REQ-3): in a temporary repository, removing a worktree whose branch is merged into the integration ref deletes the branch, the answer lists it as `deleted`, and reading the refs back shows it gone · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac1_`
- AC-2 (REQ-2, REQ-4, REQ-5): a branch with a commit the integration ref lacks, a preserved name (`main`, `archive/old`), a branch checked out in another worktree and a branch named by an active card reservation each stay and are listed `kept` with their reasons, and the worktree is removed · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac2_`
- AC-3 (REQ-2): a ledger that cannot be read keeps every branch of the removed worktrees as `kept` with `reservation_check_unavailable`, and the removals stand · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac3_`
- AC-4 (REQ-7, REQ-8): a detached worktree answers `absent`, and a call that removes nothing (stale digest, skipped line) deletes no branch · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac4_`
- AC-5 (REQ-6, REQ-9): the removal preview carries `branch_merged` true for a merged branch and false for an unmerged one, and its `plan_digest` and `line_digest` values equal the values of the base commit on the same fixture · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac5_`
- AC-6 (REQ-1): the `--line` form of `worktree-remove-apply` deletes the branch of a confirmed line only, and leaves the branch of every worktree no line names · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac6_`
- AC-7 (REQ-1): the dangerous path runs once in a throwaway repository: a worktree under `.claude/worktrees/` with a merged branch, a worktree with an unmerged branch, and the preserved names, removed through `worktree-remove-apply`; the READY note quotes the answer · verify: `cargo test --locked --offline --test worktree_remove_branch_cli ac7_`

## Scope

- write: `src/worktree_gc.rs`, `src/branch_gc.rs`, `src/ops/worktree_remove_apply.rs`, `tests/worktree_remove_branch_cli.rs`, `.moai/specs/SPEC-20261219-merged-branch-gc/spec.md`
- read-only: `src/card/cleanup.rs`, `src/ledger/reservation.rs`, `src/ops/branch_gc_apply.rs`, `src/ops/branch_gc_plan.rs`
- forbidden: `src/hook*`, the guard rules, `worktree-gc-apply`, the user's home settings and data folders, and every ref outside a throwaway repository in the tests

## Plan

1. Write the failing tests of AC-1 to AC-6 in `tests/worktree_remove_branch_cli.rs` on a temporary repository with linked worktrees under `.claude/worktrees/`, then AC-7 as the throwaway run.
2. In `src/worktree_gc.rs` add `branch_merged` to the removal candidates and, in the tail both removal appliers share (`finish_remove`), read `branch_gc::plan` after the prune and delete the branch of each removed worktree through `branch_gc::delete_planned`; put the per-worktree `branch` entry in the answer.
3. In `src/branch_gc.rs` expose only what step 2 needs (a lookup of one branch's plan row) without changing the plan or its digest.
4. Update the help summary of `worktree-remove-apply` (`src/ops/worktree_remove_apply.rs`) and run the affected tests and the card check; write the Result.

## Risks

- A deleted branch cannot be seen by `git branch` afterwards. Its tip is inside the integration tip and the answer records it, so `git branch <name> <tip>` restores it. Any other commit is never touched.
- The branch plan reads every local branch, so one removal run pays one plan read, not one per worktree; the apply reads it once after the prune.
- A branch that a card created for a worktree under reservation is kept by the plan's reservation check. When the ledger cannot be read, every branch is kept (REQ-2), never deleted on a guess.
- Dangerous path: this change deletes refs, so the READY carries the run of the real command in a throwaway repository (AC-7), not only green tests.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The branch step lives in the shared removal tail and reuses `branch_gc::plan` and `delete_planned` | The card closing cleanup already deletes branches with the same two functions, so the two callers cannot disagree on what is safe | Remove the call in `finish_remove` |
| D-2 | The removal preview and its digests stay as they are; the branch is judged fresh after the removal | A changed digest would invalidate previews the user already holds; the branch is recoverable from the integration tip | Bind `branch_merged` into the line digest under its own SPEC |
| D-3 | Only `worktree-remove-apply` changes; `worktree-gc-apply` stays | The card names the removal the user confirms; the gc apply is a different confirmation | Add the step to the gc apply under its own SPEC |
| D-4 | The already-piled branches use the existing `branch-gc-plan` and `branch-gc-apply` | They already give the read-only preview, the digest check and the permission reference the card asks for | none needed |
