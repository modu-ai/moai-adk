# `tidy-apply`

operation `tidy.apply` · 코드 `src/ops/tidy_apply.rs`, `src/tidy/apply.rs`, `src/tidy/archive.rs` · SPEC-20261126-home-tidy-apply (부모 SPEC-20261122-home-tidy)

`tidy-apply HOME --pick PATH… --confirm DIGEST --permission-reference REF` 는 새로 계산한 `tidy-plan` 에서 고른 항목만 실행해요. `--threshold`·`--entry-limit`·`--time-limit-secs` 는 계획을 읽을 때와 같은 값을 줘요.

- 쓰기 전에 거절해요: 선택이 없음, 계획에 없거나 `keep` 인 선택, `--confirm` 이 지금 계획의 `digest` 와 다름, 쓸 수 없는 권한 참조, `.moai` 가 링크, `.moai/archive` 가 링크이거나 폴더가 아님.
- `archive` 항목: `.moai/archive/<UTC>/item-NNN/` 에 `data.tar.gz` 와 `list.json`(경로·종류·크기·sha256·mode·수정 시각)을 새로 만들어요(폴더 0700, 파일 0600). 보관본과 목록을 다시 읽고 원본도 다시 확인한 뒤에만, 목록의 파일을 하나씩 지우고 폴더는 비었을 때만 지워요. 재귀 삭제는 없어요.
- 확인에 실패하면 그 항목의 원본은 하나도 지우지 않고, 이번 실행이 만든 그 항목의 파일만 지워요(`failed`).
- 목록 뒤에 생긴 파일은 남고 `left` 에 이름이 나와요. 지우기 직전에 달라진 파일이나 링크로 바뀐 폴더는 남아요(`partly_removed`). 링크는 따라가지 않아요.
- `delete` 항목은 빈 폴더만 지워요. 그 사이에 파일이 생겼으면 남아요(`kept`, `not_empty`).
- 비밀 모양 이름, 링크, 특수 파일, 읽을 수 없는 부분, 한도를 넘는 항목은 통째로 건너뛰어요(`skipped`). 비밀 이름 파일은 열지 않아요.
- 옛 도구(`retired_tool`) 항목은 Go 세션이 살아 있을 수 있으면 `in_use`, 알 수 없으면 `in_use_unknown` 으로 건너뛰어요. 지우기 직전에 한 번 더 봐요.
- 영수증 `receipt.json` 은 첫 삭제 전에 `pending` 이고, 항목마다 상태를 남기며 `committed` 또는 `partial` 로 끝나요.
- 답: `archive`(보관 이름), `archive_root`, `state`(`committed`·`partial`), `items`, `free_bytes`(앞·뒤, 읽을 수 없으면 `not_checked`).
- 명령을 시작하지 않고 `HOME/.moai` 밖은 바꾸지 않아요. 보관본은 이 연산이 지우지 않아요.

`moai update` 의 `tidy` 단계(SPEC-20261128-home-tidy-update-step, 코드 `src/update_tidy.rs`)도 이 연산을 불러요. 미리 보기는 HOME 이 쓰기를 받고 기본 임계값의 계획에 `archive`·`delete` 항목이 있을 때만 `tidy`(`items`, `digest`, `confirm_with`)를 보여 주고 아무것도 쓰지 않아요. `--confirm-tidy <digest>` 와 `--tidy-pick <path>`(여러 번)를 함께 줘야 고른 항목만 실행하고, `--confirm` 이나 터미널 yes 로는 실행하지 않아요. 계획 시각보다 24시간 안에 바뀐 항목은 `held`(`recent_change`)로 보이고 고를 수 없어요. 고름 없음, digest 없는 고름, 모르는 항목·`keep` 항목·`held` 항목, 달라진 digest, `--confirm-cleanup`·`--confirm-home` 과 함께 쓰기, 쓰기를 받지 않는 HOME 은 어떤 쓰기보다 먼저 거절해요. `--confirm` 을 함께 주면 층을 먼저 적용한 뒤에 실행해요. 답에는 `tidy_result` 가 있고, 보관한 것이 있을 때만 되돌리는 명령 `revert.tidy`(`moai tidy-restore <HOME> --archive <UTC> --permission-reference <reference>`)가 있어요. 터미널 화면(`src/update_tux/tidy.rs`)은 `tidy` 행, 후보 목록과 고름 명령, 실행 결과, 복원 명령(`tidy-restore`)을 보여 줘요.
