---
spec: SPEC-20261201-cargo-gc-prune
title: "Reclaim worktree build folders through the existing trim and do not adopt cargo-gc"
created: 2026-12-01
sha256: d7ec5b1434cbd32c6258ab726b3436a5e278958dc1c8c12c30a710f2e8dda04c
---

`worktree-gc-plan` 과 `worktree-gc-apply` 에 `--claude-place-only` 가 생겨요. 이 옵션을 주면 primary checkout 의 `.claude/worktrees/` 바로 아래 워크트리만 후보가 되고, 그 자리는 `trim`(cargo 빌드 폴더만 지움)과 `skip` 만 답해요. 예: 리더가 `moai worktree-gc-plan . --integration-ref NeXT --claude-place-only` 로 목록과 `plan_digest` 를 읽고, 사용자가 확인하면 같은 값에 `--plan-digest` 와 `--permission-reference` 를 붙여 `worktree-gc-apply` 를 돌려요. 워크트리, 브랜치, `target/` 폴더, 노트는 남아요.
