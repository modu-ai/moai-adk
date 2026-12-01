# `flow-measure`

operation `flow.measure` · 코드 `src/ops/flow_measure.rs`, `src/flow_measure.rs` · SPEC-20261125-flow-measure, SPEC-20261129-flow-measure-landing-parts, SPEC-20261129-landing-check-times

`flow-measure [C-<번호>...] [--hours <N>] [--project <dir>] [--home <dir>] [--now <unix 초>]` 는 흐름의 구간 시간을 읽기 전용으로 찍어요(`writes: false`). 구간 시간은 원장에서, 랜딩 하나하나의 구간은 원장·git·묶음 랜딩 로그에서, 창의 체크 결과 수는 워크트리의 체크 결과 파일에서 읽어요. 카드 이름도 `--hours` 도 없으면 거절해요. 감사 보고서의 정의를 그대로 써요: 제출은 PASS 판정 앞(같은 시각 포함)의 가장 새 제출 노트(`LANE-READY-INTEGRATION`, `REPAIRED`, `READY `; 리더가 쓴 노트와 `decision` 노트는 제외), 판정은 `verdict` 가 `pass` 인 `card.verdict` 이벤트(행위자가 감사자 세션), done 은 그 판정 뒤 첫 `card.finish` 이벤트, 반납은 예약이 `held` 를 떠난 시각이에요.

- 출력: `ledger`(`present` 또는 `absent`), `now`, `cards`, `pass_to_done`, `window`, `table`(사람이 읽는 줄), `unreadable_verdicts`(읽지 못한 판정 이벤트 수), `writes`. 시간은 초 정수이고 `table` 은 분(소수 한 자리)이에요. 끝이 관찰되지 않은 구간은 `null` 이에요(0 이 아니에요).
- `cards[]`: `card`, `state`, `submit_note`·`submit_at`, `verdict_at`, `done_at`, `submit_to_verdict_sec`, `pass_to_done_sec`, `fail_count`, `auditor`, 40자리 `head`(PASS 판정의 head), `reservation`(`generation`, `status`, `left_held_at`).
- `pass_to_done`: 이름 준 카드들의 `{n, p50_sec, p90_sec, values_sec}`. P50/P90 은 nearest rank(올림한 `p×n/100` 번째 값)이고 표본이 없으면 `null` 이에요.
- `window`(`--hours N`, 끝은 `--now` 또는 원장 시계, 양 끝 포함): `issued`(`card.add`), `landed`(`card.landed`), `finished`(`card.finish`)를 따로 세고, `stages` 의 `take_to_submit`·`submit_to_verdict`·`pass_to_landed`·`pass_to_done` 은 끝 이벤트가 창 안에 있는 구간의 `{n, p50_sec, p90_sec}` 이에요. `first_verdict` 는 첫 판정이 창 안에 있는 카드의 `n`·`fail`·`fail_rate`, `lane_blocked` 는 창 안 `LANE-BLOCKED` 노트의 `total` 과 `kind=` 별 수(`kind` 가 없으면 `unspecified`)예요.
- 원장이 없는 프로젝트는 빈 목록과 `ledger: "absent"` 로 끝나고(종료 0) 아무것도 만들지 않아요. 워크트리의 체크 결과 폴더는 `--hours` 일 때만 읽고(아래 '체크 결과'), 리더 노트 길이는 읽지 않아요.

## 랜딩 구간

`--hours` 는 `window.landings[]`(창 안의 `card.landed` 하나당 한 행)와 `window.parts` 를, 카드 이름은 `cards[].landings[]` 를 더해요. 행은 `card`, `head`, `landed_at`, `pass_to_landed_sec`, `parts` 예요. 구간 값은 `{"sec": N}` 이거나 `{"sec": null, "not_read": "<이유>"}` 이고, 못 읽은 구간을 0으로 채우지 않아요.

| 구간 | 처음 → 끝 | 못 읽는 경우 |
| --- | --- | --- |
| `join` | PASS 판정 → 랜딩한 조인 커밋의 커미터 시각(랜딩 차례를 기다린 시간이 들어 있어요) | 감사한 head 가 그대로 랜딩돼 조인 커밋이 없음 |
| `slot_wait` | 시간 기록의 `slot_wait_sec`: 헤비 슬롯을 달라고 한 때 → 잡은 때(대기열 대기 + CPU 여유 대기, `check` 안에 있어요) | 아래의 시간 기록을 못 쓰는 경우. 슬롯을 물려받았거나 잡지 못한 실행은 null 이에요 |
| `check` | 조인 → 묶음 로그를 쓴 시각(슬롯 대기 + 빌드 + 테스트) | 조인 커밋이나 그 head 를 덮는 PASS 로그가 없음(단일 `card land` 는 로그를 남기지 않아요) |
| `test` | 시간 기록의 `test_step_sec`: `test` 단계의 벽시계 시간(테스트 바이너리 빌드 포함, `check` 안에 있어요) | 아래의 시간 기록을 못 쓰는 경우. `test` 단계가 돌지 않은 실행은 null 이에요 |
| `preflight` | 로그를 쓴 시각 → `card.land_started`(묶음의 둘째 이후 head 는 앞 head 의 랜딩 시간이 들어 있어요) | 로그나 `card.land_started` 가 없음 |
| `ledger_write` | `card.land_started` → `card.landed` | `card.land_started` 가 없음 |
| `push` | `card.landed` → 원격 추적 ref(`refs/remotes/*/<통합 브랜치>`) reflog 에서 랜딩 뒤 head 를 처음 담은 항목. 그 항목이 `update by push` 이고 바로 앞 항목이 head 를 담지 않을 때만 읽어요 | head 가 fetch 로 먼저 들어옴, reflog 가 그 항목부터 시작하거나 만료됨, 그런 항목이 없음. 뒤의 다른 push 는 대신 쓰지 않아요 |

- `join`·`check`·`preflight`·`ledger_write` 를 모두 읽으면 합이 `pass_to_landed_sec` 예요. `slot_wait` 와 `test` 는 `check` 안에 있어서 이 합에 더하지 않아요.
- `slot_wait` 와 `test` 는 체크의 끝으로 삼은 묶음 로그(랜딩이 시작되기 전의 가장 새 PASS 로그)와 stem 이 같은 시간 기록 `<stem>.times.json`(`{"slot_wait_sec": 정수|null, "test_step_sec": 정수|null}`)에서만 읽어요. 다른 로그의 기록은 빌려 쓰지 않아요. 못 읽는 이유는 `not_read` 가 나눠 적어요: 고를 로그가 없음, 기록이 없음, 기록을 읽지 못함(보통 파일이 아님, 4096바이트 초과, JSON 이 아님, 값이 0 이상의 정수가 아니거나 키가 없음), 값이 null(재지 않음), 기록의 수정 시각이 로그보다 이름(앞선 실행의 기록). 0 은 잰 값이에요.
- 묶음 로그는 기본 워크트리(`git worktree list` 의 첫 항목)의 `target/land-batch/*.log` 중 `result=PASS` 줄이에요. 그 줄의 `base..head` first-parent 커밋이 덮는 대상이고, 로그 파일의 수정 시각을 체크가 끝난 시각으로 읽어요. `target/` 을 지우면 표본이 줄어요.
- `window.parts.<구간>` 은 `{n, p50_sec, p90_sec}` 예요. 표본이 5개 미만이면 P50·P90 은 `null` 이고 `too_few` 가 그렇게 적어요. `table` 의 구간 값은 초예요.
- git 저장소가 아니거나 git 이 답하지 못하면 원장 수치는 그대로 내고 git 이 필요한 구간만 이유와 함께 못 읽음이에요(종료 0).

## 체크 결과

`--hours` 는 `window.receipts` 도 더해요. "체크 결과가 clippy 에서 얼마나 자주 실패하나"를 이 명령으로 답하기 위한 수예요. `git worktree list --porcelain` 이 적는 모든 워크트리(기본 체크아웃 포함)에서 `target/` 바로 아래의 `check-affected-` 로 시작하는 폴더(남겨 둔 앞선 실행 `...run-<n>` 포함)의 `summary.txt` 를 읽어요. 읽기만 하고, git 말고는 아무것도 실행하지 않아요.

| 필드 | 뜻 |
| --- | --- |
| `worktrees` | git 이 적은 워크트리 수 |
| `read` | 센 체크 결과 수(`pass` + `fail` + `other`) |
| `pass`, `fail` | 마지막 낱말이 `result=PASS`, `result=FAIL` |
| `other` | 마지막 낱말이 그 밖의 것(예: `result=not_run`) |
| `lane_runs` | `selection=lane` 이 있는 줄. 체크 결과가 아니라서 여기에만 세요 |
| `unreadable` | `summary.txt` 가 있는데 아래 규칙으로 읽지 못한 수 |
| `failed_steps` | 단계 이름 → 그 단계의 `<이름>=<0이 아닌 정수>` 낱말이 있는 FAIL 체크 결과 수. 두 단계가 실패하면 각각 하나씩 세요. `base`, `head`, `base_from`, `targets`, `test-threads`, `flaky`, `slot_wait` 는 값이 숫자여도 단계가 아니에요 |

- 창: 파일의 수정 시각(초 단위 정수)이 `since` 이상 `now` 이하(양 끝 포함)인 것만 세요. `lane_runs` 와 `unreadable` 도 같고, 링크는 링크 자체의 시각이에요. 수정 시각을 물을 수 없는 파일(검색 권한이 없는 폴더 안)은 창에 놓을 수 없어서 어느 창에서나 `unreadable` 이에요.
- 읽는 파일: 4096바이트 이하의 보통 파일이고 첫 낱말이 `check-affected` 인 한 줄이에요. 링크, FIFO, 폴더, 더 큰 파일, 두 줄, 다른 첫 낱말, 열 권한이 없는 파일은 `unreadable` 이에요.
- 링크는 따라가지 않아요. `target` 이나 체크 폴더가 심볼릭 링크면 건너뛰고 어느 수에도 넣지 않아요.
- 워크트리 폴더가 없거나 `target/` 이 없거나 `target/` 목록을 읽지 못하면 그 워크트리는 아무것도 보태지 않아요.
- 한계: 지운 워크트리의 체크 결과는 함께 사라져서, 지금 있는 워크트리의 파일만 세요. 같은 폴더에 다시 쓴 실행은 `.run-<n>` 으로 남기지 않은 앞선 결과를 덮어써요. 체크 결과 파일에는 그것을 READY 에 냈는지가 없어서, `--lane` 이 아닌 다른 `check affected` 실행과 구별하지 못해요.
- git 저장소가 아니거나 git 이 워크트리 목록을 못 내면 `window.receipts` 는 `{"not_read": "<이유>"}` 이고 나머지 수는 그대로예요(종료 0). 0으로 채우지 않아요.
- `table` 은 창의 다른 줄 뒤에 `receipts  read <n> · PASS <n> · FAIL <n> · other <n> · lane runs <n> · unreadable <n> (summary files of the worktrees that exist now)` 와 `receipt failed steps  <이름> <n>, <이름> <n>`(이름순, 없으면 `none`) 두 줄을 더해요. 못 읽으면 `receipts not read: <이유>` 한 줄이에요.
