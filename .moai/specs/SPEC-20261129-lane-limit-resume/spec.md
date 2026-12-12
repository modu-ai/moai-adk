---
id: SPEC-20261129-lane-limit-resume
title: "A lane stopped by a GLM usage limit is handed to the leader once, after the reset instant, and never while its screen asks for a choice"
status: approved
revision: 1
created: 2026-11-29
approval:
  by: user
  at: 2026-11-29
  basis: "사용자가 리더 대화의 질문에서 직접 고른 답(리더의 카드 decision 노트 11376, ref note:191:5c95bf40204b3e91c7e8caa67bbb2a86): \"승인 (추천)\" — \"이 digest의 글대로 구현해요. 테스트는 가짜 orca와 화면 픽스처로만 하고, 실제 세션에는 보내지 않아요.\" 레인 moai-adk-agent-hana 가 리더 요청으로 그 노트를 옮겨 적었어요"
  digest: "sha256:40427d5d472b7b74fcf8dc5da5a6ff6205766af52c17d0311875652f10eee532"
parent: SPEC-20261119-lane-screen-scan
---

# A lane stopped by a GLM usage limit is handed to the leader once, after the reset instant, and never while its screen asks for a choice

## Intent

2026-11-20 세션 병목 리뷰의 P7: glm 레인 네 개가 `Usage limit reached for 5 hour. Your limit will reset at <시각>` 앞에서 35분쯤 멈춰 있었고, 사용자가 말해야 다시 움직였어요. `moai lane-screen --scan` 은 멈춤을 알아보지만, 이 줄에는 시간대가 없어 해제 시각을 `unknown` 으로 두고, 해제 시각이 지난 레인을 알려 주는 것도 없어요.

이 SPEC 은 `moai lane-limit-resume` 을 만들어요. 레인 화면을 읽어 GLM 한도 멈춤의 해제 순간을 UTC 로 구하고, 그 순간이 지났고 화면이 입력을 기다리는 레인만 리더에게 넘겨 줘요. 리더는 이어서 한 줄을 호스트의 메시지 도구로 보내요. 명령은 어떤 터미널에도 글을 넣지 않아요.

## Interview

아래는 카드, 레저 노트, 코드에서 읽은 답과, 2026-11-29 에 사용자가 리더 대화에서 직접 고른 두 답(Q9·Q10, 리더 decision 노트 11371 로 전달)이에요. 그 두 질문은 이 SPEC 의 승인을 묻지 않았어요.

- Q1: 무엇을 요구하나요? → A: 이 일의 카드 기준: 429 줄이 있는 픽스처 화면에서 해제 순간을 UTC 로 얻고, 이어서 보내기는 그 뒤 한 번만, 프롬프트에는 절대 안 가요. 카드 본문은 리더 라운드 요약에 알리는 것도 요구해요.
- Q2: 앞선 구현이 있나요? → A: 있지만 랜딩되지 않았어요(`origin/spec/SPEC-20261120-lane-limit-resume`, d78e73ca0c, 감사 FAIL 노트 4624). 그 코드를 옮기지 않아요. 이유는 Q3·Q4 예요.
- Q3: 실제 한도 줄은 해제 시각이 UTC 로 바뀌나요? → A: 지금은 아니에요. 2026-11-19 에 본 줄은 `429 [1308] Usage limit reached for 5 hour. Your limit will reset at 2026-11-19 17:30:55` 로 시간대가 없고, `src/lane_screen.rs:797-799` 는 이런 시각을 `unknown` 으로 둬요. 앞선 SPEC 의 AC-1 픽스처는 `(UTC+8)` 을 붙인 줄이라 실제 화면과 달랐어요.
- Q4: `usage_limit` 상태면 보내도 안전한가요? → A: 아니에요. `classify` 는 숫자 Yes/No 확인 창 다음에 곧바로 한도를 판정해요(`src/lane_screen.rs:437-457`). 그래서 한도 글이 있는 화면의 다른 선택 창은 `usage_limit` 으로 읽혀요.
- Q5: 시간대 없는 GLM 시각이 UTC+8 이라는 근거는요? → A: 2026-11-19 의 관측과 사용자 정정(그때 17:30:55 를 한국 시각 18:31 로 바로잡았어요)뿐이에요. Z.ai 공식 오류표는 1308·1310 의 글 꼴만 적고 `next_flush_time` 의 시간대는 적지 않아요(https://docs.z.ai/api-reference/api-code.md, 2026-11-29T08:26:58Z 읽음, sha256 863aaf0d8a7b3309e71056a5ea786a2c889d985fb65a607459a12771291446f5). 공식 문서로는 확인되지 않은 가정이에요.
- Q6: 레인에 글은 누가 어떻게 보내나요? → A: 배포되는 `skills/moai/workflows/leader.md` 3단계는 호스트의 메시지 도구를 먼저 쓰고, `lane-send` 는 그 채널이 없거나 거절될 때만 써요. `moai` 명령은 교차 세션 메시지를 보내지 못해요.
- Q7: 누가 이 명령을 돌리나요? → A: 리더 라운드예요. 한도에 멈춘 레인은 스스로 깨어날 수 없어요.
- Q8: 화면을 읽은 터미널과 메시지를 받을 세션은 어떻게 잇나요? → A: 2026-11-29 에 `orca terminal list --json` 의 필드만 읽었어요(화면은 읽지 않았어요). `branch` 는 레인이 모두 primary checkout 에서 시작해 같은 값이라 쓸 수 없고, 이름 붙은 세션(리더 1개와 레인 6개)은 `title` 이 세션 이름과 같았어요. 이름 없는 세션의 `title` 은 작업 요약이었어요. 제목이 늘 세션 이름인지는 확인하지 않았어요.
- Q9: 레인에 "다시 시작" 글은 누가 보내나요? → A: (사용자 선택) 명령은 알려 주기만 하고 리더가 세션 간 메시지로 보내요. 터미널에 글을 직접 넣지 않아요. 카드 기준의 "한 번 보내기"는 "한 번 알려 주기"로 읽고, 터미널 제목이 세션 이름과 같은 레인만 대상이에요.
- Q10: 시간대 없는 해제 시각을 UTC+8 로 읽는 가정은 어디까지 쓰나요? → A: (사용자 선택) 새 명령에서만 UTC+8 로 읽고 답에 그렇게 읽었다고 적어요. 기존 레인 화면 읽기는 바꾸지 않아요.

## Non-goals

- 터미널에 글이나 키를 넣기, 확인 창에 답하기.
- `lane-screen`, `lane-send` 의 판정이나 출력 바꾸기.
- GLM 이 아닌 한도 멈춤(날짜 없는 `resets 7pm` 같은 줄은 지났는지 알 수 없어요).
- 명령 안에서 잠들며 기다리기(`--wait`). 되풀이는 리더 라운드의 몫이에요.
- 리더 자신이 한도에 멈춘 경우, 메시지 채널이 없는 환경에서의 자동 재시작(알려 주기만 해요).
- 한도 기록 파일 지우기와 정리.

## Requirements

- REQ-1: When `moai lane-limit-resume` runs, the command shall list every terminal whose screen holds a GLM usage-limit row, with its handle, title, branch, status and reset instant in UTC. A GLM usage-limit row is a row with the code `[1308]` or `[1310]` and a `reset at` time with a four-digit year, month and day, within the last 12 non-blank rows of the screen.
- REQ-2 (REQ-1): IF the time of a GLM usage-limit row has no time zone, THEN `moai lane-limit-resume` shall read it as UTC+8 and name that assumption in the answer.
- REQ-3 (REQ-1): The command `moai lane-limit-resume` shall mark a listed terminal `due` only when its reset instant is not later than now and the screen, classified with the word `limit` masked in every row, is `idle`.
- REQ-4 (REQ-3): IF the screen holds a permission prompt, a choice dialog, an unread question or list near the bottom, a running turn, or no input prompt with its footer, THEN `moai lane-limit-resume` shall name the state it read in place of `due`.
- REQ-5 (REQ-3): IF the reset instant is later than now, THEN `moai lane-limit-resume` shall mark the terminal `waiting` with that instant.
- REQ-6: When `--claim` is given with `--terminal` and that terminal is `due`, the command shall record the pair of terminal and reset instant and answer `claimed`.
- REQ-7 (REQ-6): IF the pair of terminal and reset instant is already recorded, THEN `moai lane-limit-resume` shall answer `already_claimed` with the recorded time and not `claimed`, with or without `--claim`.
- REQ-8 (REQ-6): IF `--claim` is given without `--terminal`, THEN `moai lane-limit-resume` shall refuse before any `orca` call and record nothing.
- REQ-9 (REQ-6): The command `moai lane-limit-resume` shall create each record as a new file under the project state folder `local/state/lane-limit-resume/` of the repository's primary checkout, deleting and overwriting no file.
- REQ-10: The command `moai lane-limit-resume` shall call `orca` only as `terminal list` and `terminal read`.
- REQ-11 (REQ-1): IF a terminal cannot be read, or its limit row has no full date or an unknown zone, THEN `moai lane-limit-resume` shall name it as skipped with the reason and go on with the others.
- REQ-12: Where a lane-terminal manager is configured, the leader workflow shall, in each round, run the command, send the resume line with the host's message tool only to a due lane whose terminal title is exactly one listed session name that passes the lane check, claim that terminal before the send, and report due, waiting, claimed and unmatched lanes in the round.

## Acceptance

- AC-1 (REQ-1, REQ-2): 위 Q3 의 시간대 없는 1308 줄이 `2026-11-19T09:30:55Z` 와 가정 `UTC+8` 을 내고, 1310 꼴 줄도 같은 규칙으로 읽혀요. 시간대가 적힌 줄은 그 시간대로 읽어요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli reset_`
- AC-2 (REQ-3, REQ-5, REQ-6, REQ-7): 해제 전에는 `waiting` 이고 기록이 없어요. 해제 뒤 첫 `--claim` 만 `claimed`, 다음 호출들은 `already_claimed` 예요. 새 해제 시각의 줄은 다시 한 번 `claimed` 예요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli once_`
- AC-3 (REQ-3, REQ-4): 한도 글이 있는 화면이라도 Yes/No 확인 창, 커서가 있는 다른 선택 창, `esc to cancel` 바닥글, 아래쪽 질문, 실행 중, 입력줄 없음은 `due` 가 아니고 `--claim` 이 아무것도 기록하지 않아요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli prompt_`
- AC-4 (REQ-10): 가짜 `orca` 가 받은 호출이 모든 픽스처에서 `terminal list` 와 `terminal read` 뿐이에요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli reads_only`
- AC-5 (REQ-1, REQ-11): 읽지 못한 터미널, 날짜 없는 줄, 모르는 시간대, 마지막 12줄보다 위의 줄은 `due` 가 되지 않고, 목록의 다른 터미널은 계속 판정돼요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli skip_`
- AC-6 (REQ-8, REQ-9): `--terminal` 없는 `--claim` 은 `orca` 를 부르지 않고 거절돼요. 링크 워크트리에서 부른 `--claim` 의 기록은 primary checkout 의 상태 폴더에 생기고, 있던 파일은 바이트가 그대로예요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli claim_`
- AC-7 (REQ-12): `leader.md` 의 라운드가 터미널 관리자가 있을 때의 명령, 제목과 세션 이름의 일치, 보내기 전 claim, 라운드 보고를 말해요. 바이트 상한은 올리지 않아요.
  verify: `cargo test --locked --offline --test lane_limit_resume_cli leader_`
- AC-8 (REQ-1): 새 명령이 도움말 표와 예시 규칙을 지켜요.
  verify: `cargo test --locked --offline --bin moai-cli help_table_names_every_command_once`
- AC-9 (REQ-1): 모든 명령이 예시를 가져요.
  verify: `cargo test --locked --offline --bin moai-cli every_command_has_examples`
- AC-10 (REQ-10, REQ-12): `orca` 를 이름 부르는 소스 목록에 새 파일이 올라 있고, 패키지 글(`leader.md` 포함)에는 그 단어가 늘지 않아요.
  verify: `cargo test --locked --offline --test orca_optional_3005`

## Decisions

D-1 과 D-2 는 사용자가 골랐어요(Q9·Q10). SPEC 승인 전에는 구현하지 않아요.

- D-1 보내는 쪽(사용자 선택): 명령은 알려 주기만 하고 리더가 호스트의 메시지 도구로 보내요. 교차 세션 메시지는 터미널 입력이 아니라서 선택 창의 단추를 누를 수 없고, 배포된 3단계 규칙과 같아요. 카드 기준 1의 "이어서 보내기는 그 뒤 한 번"은 "해제 뒤 그 레인을 한 번만 알려 줘요"로 읽어요. 이 SPEC 의 "claim"·"넘겨 주기"가 그 한 번이에요. 채택하지 않은 안: 명령이 `lane-send` 경로로 터미널에 직접 보내기.
- D-2 시간대(사용자 선택): 새 명령만 `[1308]`·`[1310]` 줄의 시간대 없는 시각을 UTC+8 로 읽고 그렇게 읽었다고 답에 적어요. `SPEC-20261119-lane-screen-guard` 의 "시간대 없는 시각은 모름"(AC-2, D-5)은 그대로라서 `lane-screen --scan` 은 같은 화면에 계속 `unknown` 을 답해요. 채택하지 않은 안: 분류기 자체를 UTC+8 로 읽게 고치기.
- D-3 이름은 `lane-limit-resume` 이에요. `lane-resume-check`·`lane-resume-note` 는 `/clear` 뒤 RESUME 노트의 명령이라 헷갈려요.
- D-4 한 번만의 기록은 프로젝트 상태 폴더에 둬요. 터미널 목록에는 다른 저장소의 레인도 있어서, 홈에 두면 다른 프로젝트의 리더가 먼저 가져갈 수 있어요. 그래서 `--claim` 은 터미널 하나를 이름해야 하고, 리더는 자기 레인만 claim 해요.
- D-5 기록은 보내기 전에 해요. 보내기가 실패하면 다시 넘겨지지 않고 `already_claimed` 로 보여요. 두 번 보내는 것보다 안 보내진 것이 보이는 쪽을 골랐어요.
- D-6 터미널과 세션은 터미널 `title` 이 호스트 목록의 세션 이름 하나와 똑같을 때만 이어요. 그렇지 않으면 아무것도 보내지 않고 알려요. 이름 없이 시작한 레인은 자동 재시작 대상이 되지 않아요(사용자 선택에 포함).
- D-7 시각은 `lane-screen` 과 같은 `--now YYYY-MM-DDTHH:MM:SSZ`(기본: 시계)로 받아요. 테스트는 이 옵션으로 해제 전후를 만들어요.
- D-8 기록 위치는 `state_root` 의 쓰기 경로(`local/state/lane-limit-resume/`)예요. `state` 는 이미 있는 local 종류라 `src/state_root.rs` 는 바꾸지 않아요.

## Scope

- write: `.moai/specs/SPEC-20261129-lane-limit-resume/**`
- write: `src/ops/lane_limit_resume.rs`
- write: `tests/lane_limit_resume_cli.rs`
- write: `tests/orca_optional_3005.rs`
- write: `docs/design-review/appendix/operations/lane_limit_resume.md`
- write: `docs/rust-product-path.md`
- write: `skills/moai/workflows/leader.md`
- 라인 리스로 씀(공유 파일): `src/help.rs`, `tests/fixtures/help/*.txt`, `skills/moai/references/source-manifest.json`, 필요하면 `tools/repo_scans.json`
- read-only: `src/lane_screen.rs`, `src/lane_send.rs`

## Plan

1. RED: `tests/lane_limit_resume_cli.rs` 를 가짜 `orca`(`MOAI_ORCA_BIN`, `lane_send_cli.rs` 와 같은 틀)로 쓰고 실패를 확인해요. 실제 세션은 읽지도 쓰지도 않아요.
2. `src/ops/lane_limit_resume.rs`: `lane_status::lane_screen` 의 `classify`·`parse_reset` 와 `lane_status::lane_send` 의 `Orca`·`ProcessOrca`·`read_checked`·`check_handle` 를 부르기만 해요. 상태 폴더 경로는 `state_root` 로 만들어요.
3. 도움말 표·예시·골든(라인 리스), `orca` 파일 목록, 문서 조각, `leader.md` 와 manifest. `leader.md` 는 10228/10240 바이트라 규칙을 빼지 않고 설명 문장을 줄여야 해요.
4. 새 가드 테스트마다 뮤턴트 한 번, `check affected --card`, READY. 명령이 프로세스를 시작하므로 READY 에 임시 HOME·임시 저장소·가짜 `orca` 로 명령을 실제로 돌린 결과(받은 호출 목록과 생긴 파일)를 적어요. 바뀌는 경로는 `references/audit.md` 의 tier-2 목록에 없어서 floor 는 1 이에요(구현 뒤 `bundle check` 로 확인). `leader.md` 에는 `orca` 단어를 쓰지 않아요.

## Risks

- R1: 실제 429 화면을 녹화한 것이 저장소에 없어요. 픽스처는 관측한 한 줄로 만든 합성 화면이에요. 줄 바꿈으로 코드와 시각이 다른 줄에 놓이면 `skipped` 가 돼요(보내지 않는 쪽). `[1310]` 이 대괄호로 찍히는 꼴은 화면에서 본 적이 없고 오류표의 코드에서 미룬 것이에요. 다음 실제 멈춤에서 화면 꼴을 확인해야 해요.
- R2: 한도에 멈춘 세션에 해제 뒤 보낸 교차 세션 메시지가 새 턴을 시작하는지는 확인하지 않았어요.
- R3: 화면에 인용된 429 줄(예: 이 일을 하는 레인의 출력)이 입력 대기 화면 아래쪽에 있으면 `due` 가 될 수 있어요. 영향은 한 터미널·한 해제 시각에 이어서 한 줄 한 번이에요.
- R4: UTC+8 가정이 틀리면 보내는 시각이 어긋나요. 답에 가정을 적어 보이게 해요.
- R5: 입력줄에 치다 만 글이 있어도 `idle` 이에요. 이 명령은 입력줄에 쓰지 않아 영향이 없어요.

## Result

2026-11-29, 코드 head `ac84cacb8d`(base `f95d60fcd1`). AC 의 verify 명령은 적힌 그대로 돌렸고 모두 exit 0 이에요. 그 뒤의 코드 변경은 `src/ops/lane_limit_resume.rs` 의 `rustfmt` 줄바꿈뿐이에요.

- AC-1: met — `reset_` 2 passed. 시간대 없는 1308 줄이 `2026-11-19T09:30:55Z`·`UTC+8`, 1310 줄이 `2026-11-19T16:00:00Z`, `(UTC)` 줄은 가정 없이 `2026-11-19T17:30:55Z`.
- AC-2: met — `once_` 3 passed. 해제 전 `waiting`(기록 0), 첫 claim 만 `claimed`, 뒤에는 `already_claimed`, 새 해제 시각은 다시 `claimed`(기록 2).
- AC-3: met — `prompt_` 1 passed. 여섯 화면(Yes/No, 커서 선택 창, `esc to cancel`, 아래쪽 질문, 실행 중, 입력줄 없음) 모두 상태 이름이고 기록 0.
- AC-4: met — `reads_only` 1 passed. 일곱 화면에서 claim 두 번의 호출이 `terminal list --json`, `terminal read --terminal term_a --screen --json` 의 되풀이 4줄뿐이에요.
- AC-5: met — `skip_` 2 passed. 읽기 실패·날짜 없는 줄·모르는 시간대는 `skipped`, 12줄보다 위의 줄은 목록에 없고, 12번째 줄은 `due`.
- AC-6: met — `claim_` 2 passed. `--terminal` 없는 claim 과 `-x` 는 `orca` 호출 0 으로 거절, 링크 워크트리의 claim 기록은 primary checkout 에 생기고 있던 파일은 그대로예요.
- AC-7: met — `leader_` 1 passed. `leader.md` 10210 바이트(상한 10240 그대로).
- AC-8: met — `help_table_names_every_command_once` 1 passed.
- AC-9: met — `every_command_has_examples` 1 passed.
- AC-10: met — `orca_optional_3005` 4 passed.

실행 확인: 위 CLI 테스트가 실제 바이너리를 임시 HOME·임시 저장소·가짜 `orca`(`MOAI_ORCA_BIN`)로 돌려요. 받은 호출은 AC-4 의 두 가지 형태뿐이고, 생긴 파일은 임시 저장소 상태 폴더의 `lane-limit-resume/` 기록이에요. 실제 터미널과 세션은 읽지도 쓰지도 않았어요.

하지 않은 것과 확인되지 않은 것:

- `docs/rust-product-path.md` 는 고치지 않았어요. 파일·화면 계열 operation 은 조각 문서(`docs/design-review/appendix/operations/`)로 적고, `lane-send`·`lane-screen` 도 그 표에 행이 없어요.
- 위험 R1(실제 429 화면 녹화 없음, `[1310]` 대괄호 꼴 미관측), R2(멈춘 세션이 해제 뒤 메시지로 다시 시작하는지), R4(UTC+8 가정)는 그대로 확인되지 않았어요.
- 같은 터미널을 두 프로세스가 동시에 claim 하는 경우는 테스트하지 않았어요. 기록을 새 파일로만 만드는 코드(`create_new`)에 기대요.
