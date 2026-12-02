# `worktree-remove-plan`

operation `worktree.remove.plan` · 코드 `src/ops/worktree_remove_plan.rs`, `src/worktree_gc.rs` · SPEC-20261201-worktree-remove-confirm

`worktree-remove-plan PROJECT --integration-ref REF` 는 본 체크아웃의 `.claude/worktrees/` 바로 아래 연결 워크트리만 검사해서, 지울 수 있는 것만 `remove` 항목으로 답한다. 아무것도 쓰지 않고 fetch 하지 않는다(`writes: false`). 답의 `plan_digest` 가 확인 코드이고, `apply` 키에는 그 digest 와 `--permission-reference` 자리 표시가 들어간 `worktree-remove-apply` 명령줄이 그대로 담긴다. digest 는 각 항목의 경로·head·action·reasons·trim 경로에만 달려 있으므로, 목록을 본 뒤 저장소가 바뀌면 apply 의 재계산 digest 가 달라져 거절한다.

예: `moai worktree-remove-plan <project> --integration-ref <local integration ref>`

`remove` 항목은 다음을 모두 통과한 워크트리뿐이다.

- 통합 ref 에 머지됐다. fetch 는 하지 않는다.
- 경로나 체크아웃한 브랜치를 가리키는 살아 있는 카드 예약이 없다.
- 추적 변경도 untracked 파일도 없고, cargo 빌드 출력 밖의 ignored 파일도 없다.
- 최근 변경 창 안의 변경이 없다(기본 120분, `--recent-minutes`).
- 잠겨 있지 않고 prune 대상도 아니다.
- 안에서 도는 프로세스가 없고, 안의 파일을 열어 둔 프로세스도 없다.
- 다른 워크트리를 담지 않았고(중첩), 현재 폴더도 아니다.
- keep 창 안의 빈 워크트리가 아니다. 빌드 폴더 없이 텅 빈 워크트리는 만들어진 지 24시간이 지나기 전에는 `empty_worktree` 로 남는다.
- 설치 폴더가 없다. 파일이 모두 안전한 규칙에 걸려도 설치 폴더가 있으면 `install_folder` 로 남는다.

고정 자리(`lane-01`…`lane-10`, `audit-1`…`audit-3`, `seed`)는 목록에 `skip fixed_slot` 으로 남아 보이고, 더 깊은 경로는 `preserved_location` 으로 답하며 그 파일은 더 읽지 않는다. 본 체크아웃과 그 밖의 워크트리는 목록에도 없고 검사하지도 않는다. `--max-worktrees`(기본 25)는 `cap` 블록의 보고 기준이다.

닫힘: 판정에 필요한 사실(git 상태, 프로세스 표, 열린 파일 표, 카드 원장, ignored 파일 census, 시간 예산 `--budget-ms`)을 하나라도 읽을 수 없으면 그 워크트리는 절대 `remove` 로 들어가지 않고, `*_unknown`·`*_unavailable`·`budget_spent` 사유의 `skip` 으로 답한다.

이 명령 쌍만 워크트리 전체를 `remove` 로 답한다. `worktree-gc-plan`/`worktree-gc-apply`, 랜딩의 자동 정리, `optimize`, `hygiene` 의 답은 하나도 바뀌지 않는다.
