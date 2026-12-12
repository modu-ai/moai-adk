---
id: SPEC-20261207-update-output
title: "moai update 출력: 자르지 않는 안내 경로, 충돌로 남은 층 목록, ~/.claude 경로, 빠진 파일 제거"
status: approved
revision: 1
created: 2026-12-07
branch: card/update-output-20261207
approval: {by: user, at: 2026-12-07, basis: "카드 노트 13436(USER-DECISION, 리더 채팅의 선택 질문)과 결정 로그 ㊷: D-1~D-3 승인, D-4 '보관 폴더로 옮기기' 선택. 작성 레인이 digest를 커밋 488f610e27에서 moai spec show로 다시 읽어 노트의 값과 같음을 확인하고 옮겨 적었어요.", digest: "sha256:bacbd15ed0de98ad466c62ac6b3cd34ebd4dc13fa7d874c99c7066a8186d33de"}
---

# moai update 출력: 자르지 않는 안내 경로, 충돌로 남은 층 목록, ~/.claude 경로, 빠진 파일 제거

## Intent

사용자가 붙여 넣은 `moai update` 화면(2026-12-07 07:3x KST, 프로젝트 mo.ai.kr, 빌드 4.2649.96-dev)과 리더 메모(노트 13332, 빌드 4.2649.97-dev)에서 네 가지가 남았어요. ① 충돌 줄의 안내 명령 `diff ~/.moai/versions/…/agents/mo…`가 …로 잘려서 그대로 칠 수 없어요. ② 'y' 뒤 "Partly applied — 0 changed"와 "남은 부분: skills"만 나오고, 충돌로 남은 agents 3개와 routing(rules/moai.md, moai-flow.md)은 목록에 없어요. ③ routing 줄에 `~/Library/Application Support/orca/claude-profiles/…`가 나와요. 그 폴더의 CLAUDE.md, rules, skills는 `~/.claude`로 가는 링크라 사용자가 쓰는 `~/.claude` 경로로 보여야 해요. ④ 새 버전에서 빠진 파일을 update가 지우지 않아요(`skills/moai/references/adapters/aside.md`가 패키지에 없는데 `~/.claude/skills/moai`에 남아 `diff -rq`가 다름을 보였어요).

지금 동작은 이 브랜치 tip 48f6fa6776에서 읽은 사실이에요(2026-12-07): `wrap`(`src/update_tux.rs`)은 한 낱말이 줄보다 길면 마지막에 `cut`으로 …를 붙여요. 끝 화면의 남은 목록 `Out::run_lines`는 런 영수증의 `remaining`만 읽고 `held`는 읽지 않아요. 라우팅 `changes` 줄은 호스트의 `file`을 그대로 `~`로만 접어요. 스킬 계획(`src/update.rs`의 호스트 계획)은 "이전에 적용했고 새 패키지가 뺀 파일"을 `remove_blocked`로 표시하고 지우지 않아요("RC1 never deletes").

## Docs

`moai update`는 안내한 명령을 그대로 칠 수 있게 보여 줘요: 줄이 좁으면 명령의 경로를 자르지 않고 줄을 바꿔요. 끝 화면은 아직 적용 안 된 층(고치고 다시 실행하면 되는 층)과 충돌이나 보관으로 남은 층(다시 실행해도 안 바뀌고 사람이 고르는 층)을 이름으로 나눠 보여 줘요. 링크를 따라가 `~/.claude`가 되는 경로는 `~/.claude` 경로로 보여 줘요. 새 버전이 뺀 파일 중 moai가 설치했고 그 뒤 손대지 않은 파일은 미리보기에 "제거"로 보이고, 적용하면 지우지 않고 HOME의 보관 폴더로 옮겨요.

## Non-goals

- 계획 JSON의 다른 필드와 상태 값은 그대로예요. 바뀌는 건 `remove_blocked` 한 값이 둘로 갈리는 것(D-4)과 화면 문장이에요.
- agents의 설치 기록 없는 파일(baseline 없음)은 따로 열린 agents 카드가 맡아요. 이 SPEC은 agents를 바꾸지 않아요.
- 사용자가 치운 스킬 폴더를 update가 다시 만드는 문제(⑥)는 따로 열린 카드가 맡아요.
- 설치 기록이 없는 파일, 사용자가 고친 파일은 지우지도 옮기지도 않아요.

## Interview

- Q1: 이 작업의 범위와 방향은? → A: (사용자가 붙인 moai update 화면, 2026-12-07 07:3x KST, 카드 본문) 잘린 안내 경로, 빠진 남은 층 목록, 링크 따라간 프로필 경로를 고치고, 리더 메모(노트 13332)로 새 버전이 뺀 파일의 제거를 더했어요.
- Q2: 남은 선택은 무엇인가? → A: 아래 Decisions D-1~D-4예요. 사용자가 리더 채팅의 선택 질문에서 D-1~D-3은 승인, D-4는 '보관 폴더로 옮기기'를 골랐어요(노트 13436).

## Decisions

- D-1: 안내 명령의 경로는 자르지 않아요. 한 낱말이 줄보다 길면 그 낱말을 자기 줄에 그대로 두어서 줄이 폭을 넘고, 터미널이 접어요. 라벨 같은 짧은 칸의 `cut`은 그대로예요. (대안: 경로를 가운데에서 줄임 — 명령을 칠 수 없어서 버려요.)
- D-2: 끝 화면의 목록은 두 줄이에요. "남은 부분"은 영수증 `remaining`(다시 실행하면 이어서 적용돼요). 새 줄 "충돌로 남은 부분"은 영수증 `held`와 화면이 경고로 그린 모든 층(skills, agents, routing …)을 이름으로, 한 번씩 보여 줘요. 두 줄에 같은 층이 둘 다 있으면 "남은 부분"에만 적어요.
- D-3: 경로를 보여 줄 때 설정 폴더 안의 항목이 링크이고 그 링크의 목적지가 HOME의 `.claude` 안이면 `~/.claude/<나머지>`로 보여 줘요. 화면에서만 바뀌고 JSON 값은 그대로예요. 목적지를 읽지 못하면 지금처럼 `~`로만 접어요.
- D-4: 이전에 적용했고(설치 기록이 소유) 새 패키지가 뺀 파일은 두 가지로 갈라져요. 지금 바이트가 설치 기록의 baseline과 같으면 `remove`(미리보기에 "제거"), 다르면(사용자가 고침) `remove_blocked`로 남아서 아무것도 안 해요. 적용은 `remove` 파일을 HOME의 보관 폴더(`home_root::backup_root`, 충돌 교체와 같은 배치)로 옮기고 설치 기록에서 그 파일을 빼요. 옮기기 전에 파일의 바이트가 계획 때와 같은지 다시 읽고, 다르면 그 파일은 건드리지 않고 `remove_blocked`로 보고해요. 보관 폴더를 못 쓰면 `BackupBlocked`(step `remove-dropped`)로 알리고 아무것도 옮기지 않아요. 지우는 명령은 없어요. (대안: 바로 삭제 — 복구할 수 없어서 버려요.)

## Requirements

- REQ-1: When a printed guidance command holds a path longer than the line, the screen shall keep the path whole on a line of its own instead of cutting it with an ellipsis, in both languages. · failure: none — a cut command is the defect the pin catches
- REQ-2: When a run ends partly applied, the end screen shall name every layer left open or held in conflict, once each, on two lines: the layers a rerun applies and the layers that stay for the person to choose. · failure: none — a layer missing from both lines is the defect the pin catches
- REQ-3: When a path the screen prints goes through a link whose target is inside the HOME's `.claude` folder, the screen shall print the path of the target in the home form and keep the JSON value as it is.
- REQ-7 (REQ-3): IF the target of the link cannot be read, THEN the screen shall print the path in the home form it prints today.
- REQ-4: A file the earlier run installed, that the new package does not carry and whose bytes still equal the install record shall be planned as `remove` and shown as removed in the preview. · failure: a file the person edited, or one with no install record, is never planned as `remove`
- REQ-5: When a confirmed apply meets a `remove` file whose bytes still equal the plan, the apply shall move it into the HOME backup folder and drop it from the install record.
- REQ-8 (REQ-5): IF the file changed after the plan or the backup folder cannot be used, THEN the apply shall leave the file in place and report it.
- REQ-6: The confirmed apply shall delete no file of the person's. · failure: none — a deleted file is the defect the pin catches

## Acceptance

- AC-1 (REQ-1): 좁은 폭(예: 60칸)의 충돌 행 픽스처에서 화면이 담은 `diff` 명령의 경로가 한 글자도 잘리지 않고 …가 없어요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --test update_tux_golden`
- AC-2 (REQ-2): 스킬 충돌과 agents 충돌과 routing 충돌이 함께 남은 끝 화면 픽스처에서 두 줄이 모든 층 이름을 한 번씩 담아요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --test update_tux_golden`
- AC-3 (REQ-3, REQ-7): 임시 HOME에서 `.claude` 폴더로 가는 링크를 가진 설정 폴더 픽스처의 화면이 `.claude` 폴더 안의 경로를 홈 형태로 말하고 링크 폴더의 경로를 말하지 않아요. 끊어진 링크는 지금 형태 그대로 나와요. · verify: `cargo test --offline --locked --test update_tux_golden`
- AC-4 (REQ-4, REQ-5): 임시 HOME에서 옛 패키지를 적용한 뒤 새 패키지가 한 파일을 빼면, 미리보기가 그 파일을 `remove`로 보이고 적용이 그 파일을 보관 폴더로 옮겨요(`diff -rq`가 같아져요). 고친 파일과 기록 없는 파일은 그대로 남아요. 고치기 전에는 실패해요. · verify: `cargo test --offline --locked --test update_remove_dropped_cli`
- AC-5 (REQ-5, REQ-6, REQ-8): 계획 뒤에 파일을 바꾸면 그 파일은 옮기지 않고 보고하며, 보관 폴더가 막히면 아무것도 옮기지 않아요. 어느 경우에도 파일이 지워지지 않아요. · verify: `cargo test --offline --locked --test update_remove_dropped_cli`
- AC-6 (REQ-4): 기존 `remove_blocked`·`preserved` 단정이 통과해요. · verify: `cargo test --offline --locked --test update_user_layer_cli`

## Scope

- write: `src/update_tux.rs`
- write: `src/update.rs`
- write: `src/update/run_receipt.rs`
- write: `tests/update_tux_golden.rs`
- write: `tests/update_remove_dropped_cli.rs`
- write: `.moai/specs/SPEC-20261207-update-output/spec.md`
- read-only: `src/home_root.rs`
- read-only: `src/home_routing.rs`
- read-only: `src/agent_install.rs`

## Plan

- S1: REQ-1 to REQ-3 (화면만, 상태·파일 쓰기 없음). 먼저 실패하는 골든 테스트를 쓰고 `wrap`, 끝 화면의 목록, 경로 접기를 고쳐요.
- S2: REQ-4 to REQ-6 (파일을 옮겨요). 계획의 `remove` 분기, 적용의 옮기기, 설치 기록에서 빼기를 임시 HOME 테스트로 고정하고, READY에 임시 HOME에서 옮기기 경로를 직접 돌린 기록을 실어요.

## Risks

- 옮기기가 사용자의 파일을 잘못 옮길 위험: baseline과 바이트가 같은 파일만 옮기고, 적용 직전에 다시 읽어 확인하고, 지우는 대신 보관 폴더로 옮겨요(되돌릴 수 있어요).
- 계획 JSON의 `remove_blocked` 값이 둘로 갈리는 위험: 값을 읽는 쪽(`update_cleanup`, `ui_summary`, `agent_install`)이 새 `remove` 값을 모르면 센 수가 달라질 수 있어요. S2의 첫 일은 읽는 곳을 모두 찾는 것이에요.
- 링크 목적지를 읽는 화면 코드가 느려지거나 실패하는 위험: 읽기 실패는 지금 형태로 돌아가요(REQ-3의 failure).

## Result

- 2026-12-07: 개정 1을 사용자가 승인했어요(노트 13436).
- 2026-12-07 22:34 KST: S1(화면, `src/update_tux.rs`)과 S2(`src/update.rs`, 옮기기)를 구현했어요. 안내 명령의 경로는 자르지 않고, 끝 화면은 남은 부분과 충돌로 남은 부분을 두 줄로 나눠 이름으로 보이고, `.claude`로 가는 링크는 `~/.claude` 경로로 보여요. 새 패키지가 뺀 파일 중 설치 기록이 소유하고 바이트가 그대로인 것은 계획에서 `remove`로 보이고, 적용하면 `<stamp>-<host>-remove` 보관 폴더에 복사·읽어 확인한 뒤 원본을 치워요.
- 승인된 문장과 어긋난 점: AC-6은 기존 `remove_blocked` 단정이 그대로 통과한다고 했지만, D-4가 손대지 않은 옛 파일을 `remove`로 바꾸므로 `update_user_layer_cli`, `update_cli`, `update_backup_replace`의 단정을 D-4에 맞게 고쳤어요. 승인 digest를 바꾸지 않으려고 AC-6 문장은 고치지 않았어요.
- AC-1: met · `update_tux_golden::a_narrow_screen_keeps_the_compare_command_paths_whole`가 폭 30·40·59, 두 언어, 두 모양에서 안내 경로를 통째로 확인해요. 가드 뮤턴트(`wrap`이 다시 자름) exit 101.
- AC-2: met · `update_tux_golden::the_end_screen_names_every_layer_left_in_conflict`가 "남은 부분"과 "충돌로 남은 부분" 두 줄에 모든 층 이름이 한 번씩 있는지 확인해요. 가드 뮤턴트(경고로 그린 층을 더하지 않음) exit 101.
- AC-3: met · `update_tux_golden::a_path_through_a_link_into_dot_claude_is_shown_as_the_dot_claude_path`가 임시 HOME의 링크를 `~/.claude` 경로로, 끊어진 링크를 그대로 보이는지 확인해요. 가드 뮤턴트(링크 접기를 끔) exit 101.
- AC-4: met · `update_remove_dropped_cli::a_dropped_file_we_installed_moves_into_the_backup_folder`와 `an_edited_dropped_file_stays`가 임시 HOME에서 실제 바이너리로 옮기기와 고친 파일이 남는 것을 확인해요. 가드 뮤턴트 둘(`fs::remove_file` 건너뜀, `untouched` 검사 끔) exit 101.
- AC-5: met · `update_remove_dropped_cli::a_file_changed_after_the_plan_is_not_moved`와 `a_home_that_cannot_take_a_backup_leaves_the_files_in_place`가 계획 뒤에 바뀐 파일과 백업이 막힌 HOME에서 아무것도 옮기지 않는 것을 확인해요(Go 시대 파일이 남은 HOME은 apply 전체를 거부해서 계획의 `remove_blocked`까지 확인해요). 가드 뮤턴트(백업 조건을 뺌) exit 101, 세 겹 안전장치를 모두 뺀 뮤턴트 exit 101(한 겹이나 두 겹만 빼면 exit 0이에요).
- AC-6: met · 통과해요. 다만 이 문장은 낡았어요: D-4가 손대지 않은 옛 파일 다섯 개를 `remove_blocked`에서 `remove`로 바꾸므로 `update_user_layer_cli`의 그 단정을 `remove`로 고쳤고, 같은 이유로 `update_cli`와 `update_backup_replace`의 단정도 D-4를 따라요. `preserved` 단정은 그대로예요. 승인 digest를 바꾸지 않으려고 AC-6 문장은 고치지 않았어요.
- 전체 증거: 카드 체크 `check affected --card 48f6fa6776..34929f8dc8` result=PASS(173개 대상, 모든 단계 종료 코드 0), 카드 노트 READY 13482.
