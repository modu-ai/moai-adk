# `worktree-remove-apply`

operation `worktree.remove.apply` · 코드 `src/ops/worktree_remove_apply.rs`, `src/worktree_gc.rs` · SPEC-20261201-worktree-remove-confirm

`worktree-remove-apply PROJECT --integration-ref REF --plan-digest D --permission-reference R` 는 같은 입력으로 계획을 다시 계산해 digest 가 같을 때만 나열된 워크트리를 지운다. 프리뷰의 `apply` 키가 명령줄을 그대로 준다.

예: `moai worktree-remove-apply <project> --integration-ref <local integration ref> --plan-digest <plan_digest> --permission-reference <reference>`

확인 코드 게이트: 권한 참조를 먼저 검증한다. 없거나, 빈 값, `null`, `placeholder`, 128바이트를 넘거나 제어 문자가 들어 있으면 아무것도 쓰기 전에 `permission reference required` 로 거절한다. 그다음 계획을 다시 계산해 `--plan-digest` 와 비교하고, 코드가 다르면(잘못 적었거나 목록을 본 뒤 저장소가 바뀌었으면) `stale or altered plan: the recomputed digest differs; re-preview required, nothing was written` 메시지로 쓰기 전에 거절한다. 계획을 만들 때 준 `--recent-minutes`/`--budget-ms` 를 apply 에도 그대로 줘야 재계산이 같은 계획이 된다.

`--permission-reference` 는 사용자가 그 목록을 확인했다는 기록이다. 리더는 사용자가 목록을 확인한 뒤에만, 사용자의 기계에서 이 명령을 돌린다.

항목별 진행: digest 가 통과하면 각 `remove` 항목을 행동 직전에 다시 검사한다(중첩, 경로와 체크아웃한 브랜치의 예약, 원장 가독성, 프로세스, 열린 파일, 추적 변경, 설치 폴더, ignored 파일 census). 다시 검사에서 어긋난 항목은 `refused`, 명령이 아예 돌지 못한 항목은 `failed` 로 답하고 아무것도 만지지 않으며, 나머지 항목은 계속하고 다시 시도하지는 않는다(답의 `retry` 는 `none`). 지우기는 `git worktree remove` 를 `--force` 없이 돌리고 브랜치는 남는다. git 이 거절하면 그 문구가 그 항목의 `failed` detail 로 답한다. 답의 상태는 `unchanged`·`applied`·`partial` 다.

prune: 하나라도 `removed` 가 나왔으면 저장소에서 `git worktree prune` 을 한 번 돌리고 결과를 답의 `prune` 키(`ran`, `ok`, `detail`)에 보고한다. 지운 것이 없으면 `ran: false` 이고 prune 은 돌지 않는다. prune 이 실패하면 실패만 보고하고 항목별 결과는 그대로다.
