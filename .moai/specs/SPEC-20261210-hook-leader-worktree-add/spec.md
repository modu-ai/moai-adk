---
id: SPEC-20261210-hook-leader-worktree-add
title: "A registered leader makes a new detached or new-branch landing worktree"
status: approved
revision: 2
created: 2026-12-10
branch: spec/hook-leader-worktree-add-20261211
approval: {by: user, at: 2026-12-13, basis: "사용자 결정(이 SPEC revision 2의 재승인, 2026-12-13 16:28 KST; 리더 USER-DECISION 노트 14949, 결정 로그 302행)", digest: "sha256:f477c98f0c43bf575973fbda36fd774f41aa77ad5dd6c42282c0e1613481642c"}
---

# A registered leader makes a new detached or new-branch landing worktree

## Intent

The landing flow tells the leader to merge a stale head onto the tip "in its own worktree", but a report from another project said the boundary hook refused the command that makes that worktree. This SPEC first measures which command the current hook refuses, then lets the leader make a new detached or new-branch worktree without moving a branch, and keeps every other refusal as it is.

## Docs

The landing section of the flow reference names the exact command a leader uses to make its landing worktree.

## Requirements

- REQ-1: When a session in the primary checkout runs `git worktree add` with `--detach` or with a new branch name under the primary's `.claude/worktrees/` place or a temporary folder, the hook shall allow it.
- REQ-2 (REQ-1): IF the command checks out a protected branch by name, gives a path the shell decides or puts the worktree inside another worktree, THEN the hook shall refuse it as before.
- REQ-3: When a session runs `git worktree remove` on a checkout that is not its own, the hook shall refuse it as before. · failure: none — the hook only refuses, so no step can fail into an unsafe state
- REQ-4: When the leader reads the landing section, the flow reference shall name the command that makes the landing worktree. · failure: none — a document line; a missing line fails the reference scan

## Acceptance

- AC-1 (REQ-1): the primary session makes a detached or new-branch worktree in the two places · verify: `cargo test --locked --test hook_bash_boundary_cli ac1_the_primary_makes`
- AC-2 (REQ-2, REQ-3): the other checks stay · verify: `cargo test --locked --test hook_bash_boundary_cli ac2_the_landing_worktree`
- AC-3 (REQ-4): the flow reference holds the command and stays within its byte cap · verify: `cargo test --locked --test next_flow_skill_scan`

## Scope

- write: `tests/hook_bash_boundary_cli.rs`
- write: `skills/moai/references/flows/next-flow.md`
- write: `tests/next_flow_skill_scan.rs`

## Plan

1. Measure: run the reported commands through the hook in the fixture and record which rule refuses which.
2. Pin the allowed and the refused forms in the boundary test.
3. Change the hook only if step 1 shows a refusal the leader needs lifted; a gate is never weakened.
4. Add the one landing command line to the flow reference.

## Interview

- Q1: revision 1의 이 SPEC(문서·테스트만 바꾸고 훅 코드는 바꾸지 않는 범위)을 승인할까요? → A: 승인(리더 채팅 질문 "이 SPEC 승인" → "승인 (Recommended)", 2026-12-13 16:03 KST, 결정 로그 300행). 이 승인은 revision 2에서 REQ-2 문구가 바뀌어 다시 받아야 해요(리뷰가 REQ-2의 "이름으로 체크아웃한 브랜치 거절"이 실제 동작과 다르다고 짚었어요).
- Q2: revision 2에서 REQ-2를 "보호 브랜치를 이름으로 체크아웃하는 add는 거절"로 바로잡은 SPEC을 다시 승인할까요? → A: 승인(리더 채팅 질문 "재승인" → "승인 (Recommended)", 2026-12-13 16:28 KST, 결정 로그 302행).

## Result

- Measured on the tip `1dda8d2ea8` and read again on `bb44270db2`: the boundary hook already allows `git worktree add --detach <path> <tip>` and `git worktree add -b <new> <path> <tip>` for a session in the primary checkout, under the primary's `.claude/worktrees/` place and under a temporary folder. The earlier report's refusal came from the `git worktree remove --force` on the same line, which the hook refuses by design (a checkout that is not the session's own). So no hook code changed and no gate was weakened.
- The boundary test now pins the allowed forms (`ac1_the_primary_makes_a_detached_or_new_branch_landing_worktree`) and the refusals that stay: a protected branch checked out by name, a path the shell decides, a worktree inside another worktree, and `git worktree remove` of a checkout that is not the session's own (`ac2_the_landing_worktree_does_not_loosen_the_other_checks`).
- An existing branch that is not protected still passes `git worktree add <path> <branch>`, as it did before this change (`git worktree add ../x lane/other` in the same test file); the hook refuses only a protected name there. Revision 1 said "a branch checked out by name"; revision 2 corrects that to the protected case, and no code changed.
- The landing section of `skills/moai/references/flows/next-flow.md` names the command, in 8181 bytes against the cap of 8192.
