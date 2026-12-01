# `worktree-gc-plan`

operation `worktree.gc.plan` · 코드 `src/ops/worktree_gc_plan.rs` · WT-4 #2380

`worktree-gc-plan PROJECT --integration-ref REF` 는 연결된 worktree 마다 `remove`·`trim`(cargo 빌드 출력만)·`skip` 과 이유, digest 를 보여 준다. 지우지 않고, fetch 하지 않는다. `src/main.rs` 에서 그대로 옮김(#2834 R2c).

고정 자리와 상한(SPEC-20261123-worktree-slots 조각 2, 리더가 기록한 결정의 (b)안): 아래 규칙은 건너뛰거나 알려 주기만 하고, 새로 지울 수 있게 되는 경로는 없다.

- `fixed_slot`: 본 체크아웃의 `.claude/worktrees/` 에 있는 고정 자리(`lane-01`…`lane-10`, `audit-1`…`audit-3`, `seed`)는 지우지 않는다.
- `nested_worktree`: 안에 다른 연결 worktree 가 든 worktree 는 건너뛴다. 지우면 안쪽 체크아웃도 함께 사라진다.
- `live_claim`: 활성 카드 예약(`held`, `expired_candidate`, `held_for_review`)이 가리키는 worktree 는 건너뛴다. 임대가 끝난 `held` 예약도 센다. 긴 실행 중에 임대가 끝날 수 있어서다.
- `claim_check_unavailable`: 원장 파일은 있는데 읽지 못하면, 예약이 없다고 단정할 수 없으므로 연결 worktree 를 모두 건너뛴다. 프로필이나 원장이 없는 프로젝트에는 예약이 없다.
- `cap`: `limit`(`--max-worktrees`, 기본 25), `count`(연결 worktree 수), `over`, `oldest_first`(`remove` 후보를 오래된 변경부터), `needed`(상한 아래로 돌아오는 데 필요한 개수), `enough`. 보고용이라 digest 에 묶이지 않는다.

## `.claude/worktrees/` 의 빌드 폴더 trim (SPEC-20261129-worktree-build-trim)

`worktree-gc-plan` 과 `worktree-gc-apply` 에서만 켜진다. 옵션을 넣을 필요는 없다. 랜딩의 자동 정리, `optimize`, `hygiene` 은 지금처럼 `.claude/worktrees/` 를 `preserved_location` 으로 둔다.

- 대상: 본 체크아웃의 `.claude/worktrees/` 바로 아래에 있고 고정 자리가 아닌 연결 worktree. 답은 `trim` 이나 `skip` 뿐이고 `remove` 는 없다. 더 깊은 경로, 다른 폴더의 `.claude/worktrees/`, 고정 자리는 `preserved_location` 그대로다.
- `trim_paths`: cargo 빌드 폴더뿐이다. `target/<name>` 이나 `target/<name>/<name>` 의 실제 폴더이고, 실제 `.cargo-lock` 파일이 있으며, 가는 길에 링크가 없다. `target/tmp`, `target/` 바로 아래 파일, `CACHEDIR.TAG` 만 있는 폴더, 노트와 로그는 남는다.
- `trim` 조건: 통합 ref 에 머지됨, 이 worktree 에서 만든 커밋이 마지막으로 HEAD 를 옮김(HEAD 로그), 추적 변경·잠금·중첩·프로세스·열린 파일 없음, 경로나 체크아웃한 브랜치를 가리키는 살아 있는 예약 없음, 최근 변경 창 밖. 하나라도 어긋나거나 확인할 수 없으면 `skip` 과 이유(`no_own_commit`, `own_commit_unknown`, `file_open_in_use`, `open_file_check_unavailable`, `live_claim` 등)를 답한다. untracked·ignored 파일 개수는 판정에 쓰지 않는다.
- 빌드 폴더가 없으면 `skip no_build_output` 이고 `--max-checked` 를 쓰지 않는다. 이때는 git 검사를 하지 않아서 잠금, 중첩, 예약, 현재 폴더만 함께 알려 준다.
- 보는 순서: 빌드 폴더가 있는 worktree 먼저, 마지막 변경이 오래된 날부터, 같은 날이면 `deps` 항목이 많은 것부터. `--cursor` 는 이 순서에서 그 경로 다음부터 돈다. 모든 worktree 를 판정한 뒤에 `trim_bytes` 를 잰다.
- 예약에 상대 경로로 적힌 worktree 는 본 체크아웃 기준으로 읽는다(모든 호출).

덜 지우는 한계: 커밋을 만든 적 없는 체크아웃, HEAD 를 마지막으로 옮긴 것이 `checkout`·`reset`·`rebase`·`cherry-pick`·fast-forward 인 worktree, HEAD 로그가 없는 worktree 는 후보가 되지 않는다.

## `--claude-place-only` (SPEC-20261201-cargo-gc-prune)

`worktree-gc-plan` 과 `worktree-gc-apply` 가 받는 옵션이다. 주지 않으면 동작은 달라지지 않는다.

- 후보: 본 체크아웃의 `.claude/worktrees/` 바로 아래에 있는 연결 워크트리뿐이다. 본 체크아웃과 그 밖의 워크트리(더 깊은 경로 포함)는 목록에 없고 검사하지도 않는다. `--worktree` 로 그 밖의 워크트리를 골라도 후보가 되지 않는다.
- 답: 위 절의 규칙 그대로 `trim` 이나 `skip` 이다. 그 자리의 고정 자리도 목록에 나오지만 `skip` 이고 이유에 `preserved_location` 과 `fixed_slot` 이 든다.
- `--max-checked`, `remaining`, `totals`, `plan_digest` 는 후보만 대상으로 한다.
- `cap.count` 는 여전히 모든 연결 워크트리를 센다. 후보에는 `remove` 가 없으므로 `cap.oldest_first` 는 비어 있고 `cap.needed` 는 0 이다.
- `nested_worktree` 확인도 여전히 모든 워크트리를 본다.
