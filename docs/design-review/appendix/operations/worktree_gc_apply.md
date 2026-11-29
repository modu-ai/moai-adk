# `worktree-gc-apply`

operation `worktree.gc.apply` · 코드 `src/ops/worktree_gc_apply.rs` · WT-9 #2498

`worktree-gc-apply PROJECT --integration-ref REF --plan-digest D --permission-reference R` 는 같은 입력으로 계획을 다시 계산해 digest 가 같을 때만 나열된 cargo 출력을 줄이고 worktree 를 지운다(`--force` 없음, 가지는 남김). `src/main.rs` 에서 그대로 옮김(#2834 R2c).

`.claude/worktrees/` 바로 아래 worktree 는 빌드 폴더만 지우고 worktree 와 브랜치는 남긴다(SPEC-20261129-worktree-build-trim, `worktree_gc_plan.md`). 지우기 직전에 경로와 체크아웃한 브랜치의 예약, 프로세스, 열린 파일, 추적 변경을 다시 읽고, 나열된 경로가 지금도 cargo 빌드 폴더일 때만 지운다.
