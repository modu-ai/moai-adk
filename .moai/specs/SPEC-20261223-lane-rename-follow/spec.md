---
id: SPEC-20261223-lane-rename-follow
title: "/moai agent만 실행해도 바로 레인으로 등록되고, /rename 뒤에는 더 입력하지 않아도 새 이름으로 이어져요"
status: approved
revision: 2
created: 2026-12-23
branch: spec/lane-rename-follow-20261223
approval: {by: user, at: 2026-12-24, basis: "사용자 승인 2026-12-23 16:52 KST: SPEC-20261223-lane-rename-follow, 리더 채팅 AskUserQuestion 승인하고 바로 시작 (Recommended)", digest: "sha256:b6b58084edccef67d8bdb688d229918d60ac5661c2c0fcd8e917716984862a5e"}
---

# /rename 뒤에 한 줄을 더 입력하지 않아도 레인이 등록돼요

## Intent

GitHub #3268의 4번 요청이고 #3255의 후속이에요. 손으로 연 창에서 `/moai agent`를 실행하면 화면이 `/rename agent-<name>`을 안내해요. `/rename`은 모델에게 턴을 주지 않아서, 4.2651.1부터는 "이름을 바꾼 뒤 아무 줄이나 입력하세요"라고 안내해요. 사용자가 그 줄을 입력하지 않으면 레인이 등록되지 않고, 리더에게는 그 레인이 없어요.

이 SPEC은 순서를 이렇게 바꿔요.

| 상황 | 지금 | 이 SPEC 뒤 |
| --- | --- | --- |
| `/moai agent` | `/rename` 안내만 해요. 아직 등록 안 됨 | 지금 창 이름으로 먼저 등록하고 `/rename`을 안내해요 |
| 그 턴의 끝 | 그냥 끝나요 | 이름이 바뀌기를 기다리는 명령을 배경에서 켜고 끝나요 |
| `/rename agent-<name>`만 입력 | 아무 일도 안 일어나요 | 기다리던 명령이 새 이름으로 등록하고, 임시 항목은 지워져요 |
| 이름을 바꾸기 전이나 뒤에 다른 줄이나 메시지가 옴 | 그때의 이름을 읽고 진행해요 | 기다리던 명령을 끝내고, 그때의 이름을 읽어 등록한 뒤 진행해요 |

세션 레지스트리에 쓰고, 기다리는 프로세스를 띄우고, skill의 흐름 규칙을 바꾸므로 tier 2로 봐요.

## Docs

### 지금 순서 (NeXT `6e9e9ddc4b`, 2026-12-23에 읽음)

`skills/moai/workflows/agent.md` 9행(한 문단 한 줄)의 순서예요.

1. `pwd`와 `moai session-register --names`.
2. 이름이 `agent-`로 시작하지 않으면 `/rename agent-<english name>` 한 줄과 "바꾼 뒤 아무 줄이나 입력하세요"를 알려요.
3. `ListAgents` 첫 줄에서 자기 이름을 읽고 나서 진행해요. 원하는 이름이 아니거나 사용자가 이름을 주지 않으면, 지금 이름으로 진행하고 원장 노트 한 줄을 남겨요.
4. 카드를 쥔 레인은 `--continue`, 그 밖에 `--show`가 `free`면 등록해요.

등록이 2번 뒤에 있으므로 **지금도 한 줄이 더 필요해요.** `tests/lane_team_names.rs:164-178`이 그 안내 문장을 고정해요.

### `/rename`이 어디에 언제 보이는가

공식 문서(2026-12-23 12:01 KST에 받음, 사본은 `target/c1185/sources/`):

| 문서 | sha256 앞 12자리 | 확인한 것 | 판단 |
| --- | --- | --- | --- |
| `hooks.md` | `f5dee278129a` | `/rename` 뒤 `SessionStart`·`UserPromptSubmit` 입력에 `session_title`이 있어요. 훅 이벤트 목록에 이름 변경 이벤트는 없어요. `FileChanged`는 결정 권한이 없고, `asyncRewake` 훅은 유휴 세션을 깨워요. 두 훅 출력은 `sessionTitle`로 이름을 정할 수 있어요 | 훅은 버려요(D-3) |
| `commands.md` | `6faede42dba2` | `/rename [name]`은 현재 세션 이름을 바꿔요 | 채택 |
| `cross-session-messaging.md` | `215da63c92b4` | 세션은 `/rename`이나 `--name`으로 정한 이름에 응답해요 | 채택 |
| `sessions.md` | `1ec35747015` | 이름을 안 정하면 `폴더명-두 글자`가 기본 표시 이름이고, 생성 제목이 생기면 바뀔 수 있어요 | 임시 이름이 안 맞을 수 있어요(Risks) |
| `tools-reference.md` | `de1a6433e061` | 터미널의 로컬 세션에서는 배경 명령에 시간 제한이 없어요. Monitor는 최대 30분이에요 | 채택 |
| `interactive-mode.md` | `0c41097cc1b5` | `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`로 배경 명령이 꺼질 수 있어요 | REQ-7의 대안 경로 |
| `claude-directory.md` | `1446ea1ec95e` | `sessions/`는 실행 중인 세션마다 작은 파일이 있다고만 해요. **파일 형식은 문서에 없어요** | 문서에 없는 형식에 기대요(Risks) |

이 Mac에서 확인한 것(2026-12-23):

- **`/rename`만 입력해도 세션 파일이 바로 바뀌어요**(리더 확인, 12:07 KST, 호스트 2.1.354, 쉬고 있던 레인 창). `/rename rename-probe`만 입력하니 약 1초 안에 `~/.claude/sessions/<pid>.json`의 `name`이 바뀌었고, `status`는 계속 `idle`, `sessionId`는 그대로였어요. Linux와 Windows는 `not_run`이에요.
- 내 세션 파일에는 `sessionId`, `name`, `nameSource`, `nameSince`가 있어요. `/clear` 뒤에는 `sessionId`가 새 값이고 `name`은 그대로였어요.
- #3268 본문의 Linux 제보에는 `/rename` 뒤 한 줄을 입력한 창의 세션 파일에 새 이름이 있었어요.
- `session-register`는 `~/.moai/session-names`를 쓰지 않아요. 그 폴더에 쓰는 것은 런처뿐이에요(`src/main.rs:1546-1709`의 `machine_names`).
- 임시 저장소와 임시 HOME에서 설치본 `4.2652.0-dev+1`(commit `862a5ac574`)로 잰 것:
  - 한 세션이 `moai-adk-3f`로 등록한 뒤 `agent-heron`으로 등록하면 항목은 1개(`agent-heron`)이고, 옛 이름의 `--lane-check`는 `not_lane`이고, HOME에 `.moai` 폴더가 생기지 않았어요.
  - 같은 세션이 `agent-heron`으로 두 번 더 등록하면 둘 다 `renewed`·`same_instance`이고 `instance`가 그대로이며 항목은 1개예요.
  - NeXT 끝의 코드로는 아직 재지 않았어요(AC-2, AC-8).

### 기다리는 명령이 둘이 되는 경우

같은 창에서 `/moai agent`를 두 번 실행하는 것은 새 턴이라서, REQ-8에 따라 앞의 명령을 먼저 끝내요. 그래서 하나만 남아야 해요. 모델이 끝내지 않아 둘이 남아도 결과는 같아요. `register_with`는 레지스트리 락 안에서 쓰고, 같은 세션이 자기 살아 있는 항목의 이름을 다시 등록하면 갱신으로 처리해 `instance`를 유지해요(`src/lane_registry.rs`의 `own_instance`). 그래서 먼저 끝난 명령이 등록하고 뒤의 명령은 같은 항목을 갱신해요. 순서대로 두 번 등록한 것은 위에서 쟀고, 동시에 두 개를 돌리는 것은 `not_run`이에요(AC-8).

### 안내 문구만으로 풀 수 있는가

못 풀어요. 지금 안내 문구가 이미 "한 줄 입력하세요"예요. 그 줄을 없애려면 `/rename`과 다음 입력 사이에 **무엇인가가 이름 변경을 보고 있어야** 해요.

## Non-goals

- 리더 창의 `/rename leader-<project name>` 흐름. 제보는 레인만이에요.
- 리더의 메시지 보내기 규칙(`team-messages.md`, `leader.md`) 변경. `not_lane`에는 지금처럼 보내지 않아요.
- 이름 48개 목록과 `~/.moai/session-names` 기록의 변경.
- `lane_registry.rs`의 등록 규칙 변경(SPEC-20261222-auditor-live-lanes의 범위).
- #3268의 2번(없어진 레인). SPEC-20261222-auditor-live-lanes에서 다뤄요.
- 이슈 댓글과 닫기.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line.
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason".
-->
- REQ-1: The `session-register --await-rename` command shall wait until a host session record of its own host session id carries a registry name starting with `agent-`, then register that name in mode `agent` under the rules of an ordinary registration. · failure: none — REQ-2 and REQ-3 cover a wait or a registration that fails.
- REQ-2: IF the wait time ends, or no record of its own session with a running process can be read, before such a name appears, THEN the command shall answer `no_rename` and write nothing.
- REQ-3: IF the registration of that name is refused, THEN the command shall exit non-zero with that refusal and leave every entry as it was.
- REQ-4: IF the command has no host session id, THEN it shall refuse before it waits.
- REQ-5: The `--await-rename` run shall create nothing under `<HOME>/.moai/session-names`.
- REQ-6: The plain-session step of `skills/moai/workflows/agent.md` shall tell the session to register under its current listed name, or to say in one line that the name is no registry name, before it prints a `/rename` line that asks for no further line.
- REQ-7: The same step shall tell the session to start the waiting command in the background, or under Monitor where background tasks are off, and to end that turn without taking a card or running a lane-run step.
- REQ-8: When any later turn arrives, the step shall tell the session to stop the waiting command, then read its listed name and register under it, before any other work of that turn.
- REQ-9 (REQ-8): IF that turn is not `/moai agent` again and the name read does not start with `agent-`, THEN the step shall tell the session to go on under that name and write the one ledger note the step already asks for.
- REQ-10 (REQ-8): IF that turn is `/moai agent` again, THEN the step shall tell the session to run the plain-session step from its start after it stops the waiting command.
- REQ-11: The registration step shall read as before for a session whose name already starts with `agent-`.

## Acceptance

- AC-1 (REQ-1): 유휴 창에서 `/rename`만 입력해도 그 창의 세션 파일이 새 `name`을 바로 가져요. **macOS에서 확인했어요**(리더, 2026-12-23 12:07 KST, 호스트 2.1.354, 약 1초). Linux·Windows는 `not_run` · verify: `jq '{name,nameSource,nameSince,status}' <config>/sessions/<pid>.json`
- AC-2 (REQ-1): 임시 설정 폴더의 세션 파일에서 이름을 잠시 뒤 바꾸면 명령이 `agent-` 이름으로 등록해요. 새 이름의 `--lane-check`는 `lane`, 임시 이름은 `not_lane`, `--list`는 1개이고, 레지스트리 폴더에 임시 이름의 `.sessions` 파일이 없어요 · `await_rename_registers_the_new_name_and_drops_the_provisional_entry` · 최소 1건 · verify: `cargo nextest run --locked --offline --test session_await_rename_cli`
- AC-3 (REQ-2): 이름이 안 바뀌면 대기 시간이 끝난 뒤 `no_rename`(`reason: timeout`)이고 항목 파일이 바이트 그대로이며 명령이 종료해요 · `await_rename_times_out_and_writes_nothing` · 최소 1건 · verify: 위 명령
- AC-4 (REQ-2): 대기 시간을 길게 두고, 자기 세션 기록을 지운 경우와 기록의 프로세스가 끝난 경우에 각각 30초 안에 `no_rename`(`reason: session_gone`)으로 종료하고 아무것도 쓰지 않아요 · `await_rename_ends_when_its_record_is_gone`, `await_rename_ends_when_its_process_has_exited` · 최소 2건 · verify: 위 명령
- AC-5 (REQ-3): 새 이름을 살아 있는 다른 세션이 쥐고 있으면 0이 아닌 종료이고 두 항목이 그대로예요 · `await_rename_refuses_a_held_name` · 최소 1건 · verify: 위 명령
- AC-6 (REQ-4): 세션 id가 없으면 기다리지 않고 거절해요 · `await_rename_without_a_session_id_refuses` · 최소 1건 · verify: 위 명령
- AC-7 (REQ-5): 임시 HOME에 실행 뒤 `.moai/session-names`가 없어요 · AC-2의 테스트가 함께 확인해요 · verify: 위 명령
- AC-8 (REQ-1, REQ-8): 다시 등록해도 항목이 하나예요. 명령이 등록한 뒤 같은 세션이 같은 이름을 다시 등록하면 `renewed`이고 `instance`가 같고 `--list`가 1개예요. 같은 세션의 명령 두 개를 동시에 돌려도 둘 다 성공하고 `instance`가 같고 항목이 1개예요 · `a_registration_after_the_wait_keeps_one_entry`, `two_waits_of_one_session_end_in_one_entry` · 최소 2건 · verify: 위 명령
- AC-9 (REQ-6, REQ-7, REQ-8, REQ-9, REQ-10): `agent.md`의 문장을 고정해요. 기존 테스트 `a_plain_session_is_told_to_type_a_line_after_the_rename`은 이 SPEC이 없애는 동작을 고정하므로 새 테스트 `a_plain_session_registers_first_and_waits_for_the_rename`으로 바꿔요(게이트를 약하게 하는 삭제가 아니라 교체예요) · 최소 1건 · verify: `cargo nextest run --locked --offline --test lane_team_names`
- AC-10 (REQ-11): `lane_team_names`의 다른 테스트, `agent_delegation_text`, `agent_defs_package`, `skill_structure`, `session_registry_cli`, `session_registry_owner_id`, `session_lane_check_cli`가 기대값 수정 없이 통과해요 · verify: `cargo nextest run --locked --offline --test lane_team_names --test agent_delegation_text --test agent_defs_package --test skill_structure --test session_registry_cli --test session_registry_owner_id --test session_lane_check_cli`
- AC-11 (REQ-1, REQ-7, REQ-8, REQ-10): 실제 창에서 세 가지를 봐요. ① `/moai agent` 뒤 임시 이름이 `lane`이고, `/rename`만 입력하면 새 이름이 `lane`이 되고 세션이 깨어나요. ② 이름을 바꾸기 전에 아무 줄이나 입력하면 그 창의 기다리던 명령 프로세스가 남지 않고 지금 이름으로 진행해요. ③ `/moai agent`를 두 번 실행해도 기다리는 프로세스는 하나예요. 워크트리 빌드와 그 skill 본문이 필요해요 · `not_run` · verify: `pgrep -fl 'session-register.*--await-rename'`과 `moai session-register --lane-check <이름>` 출력을 노트에 남겨요

## Scope

- write: `src/ops/session_register.rs`(플래그와 기다림), `src/host_wake.rs`(자기 세션 기록의 `name`을 읽는 함수), `tests/session_await_rename_cli.rs`(새 파일), `tests/lane_team_names.rs`(테스트 1개 교체), `skills/moai/workflows/agent.md`(9행의 plain 세션 문장만), `docs-site/src/content/docs/setup/sessions.md`와 `ko/`·`ja/`·`zh/`의 같은 파일(명령 한 줄)
- read-only: `src/lane_registry.rs`(`register_with`를 부르기만 해요)
- forbidden: `tests/card/**`, `skills/**`의 다른 파일, `CLAUDE.md`, `.github/**`

### SPEC-20261222-auditor-live-lanes와 겹치는 곳

리더가 정한 순서는 그 SPEC이 먼저 랜딩하고 이 SPEC이 그 위에서 시작하는 것이에요. 그 SPEC은 개정 2의 승인을 기다리는 중이라 아직 구현 전이에요(2026-12-23, 작성 레인의 알림). 아래 줄 번호는 NeXT `6e9e9ddc4b` 기준이에요.

- `agent.md` 9행: 문단 전체가 한 줄이에요. 그 SPEC은 줄 끝의 "an entry that is already `held` is left alone" 문장을 고치고, 이 SPEC은 같은 줄의 `/rename` 문장을 고쳐요. 그래서 랜딩한 팁에서 시작해야 충돌이 없어요. 그 SPEC의 규칙(`held` + `absent`면 `--continue`)은 임시 등록에도 그대로 따라요. 36행(wait 단계)은 이 SPEC이 고치지 않아요.
- `src/lane_registry.rs`: 이 SPEC은 고치지 않아요. 그 SPEC은 `SessionEntry`, `parse_entry`, `release`, `register_with`(`previous_sessions`를 잇는 2066~2087행)를 고쳐요. `release`는 항목을 지우기 전에 `<이름>.sessions` 기록을 남기게 돼요.
- 임시 항목의 교체는 `release`가 아니라 `register_with`의 "한 세션 한 항목" 정리라서 임시 이름의 `<이름>.sessions` 기록이 생기지 않아야 해요. 이름을 바꾸기 전에 레인이 끝나 `--release`하면 임시 이름의 기록이 남아요. 구현 때 랜딩된 코드로 다시 확인해요(AC-2).

## Plan

1. 수정 전 실패 증거: AC-9의 새 테스트가 지금 `agent.md`에서 단언 실패하는 로그를 남겨요.
2. `host_wake.rs`: 자기 `sessionId`의 기록에서 `name`을 읽어요. 프로세스 판정은 이미 있는 `process_state`를 써요. `.key` 파일은 열지 않아요.
3. `session_register.rs`: `--await-rename [--wait-secs N]`(기본 14400, 1~86400). `--name`·`--mode`·`--instance`·`--release`·`--show`·`--continue`와 함께 못 써요.
   - 기록은 1초마다, 프로세스는 5초마다 확인해요.
   - 자기 기록이 없거나 프로세스가 끝난 것이 3번 이어지면 `session_gone`으로 끝내요. 읽기 실패나 판정 불가는 끝난 것으로 보지 않아요.
   - 오래 사는 자식 프로세스를 만들지 않아서, 명령을 끝내면 남는 것이 없어요.
   - 이름이 보이면 `register_with`를 `mode: agent`로 불러요.
4. `agent.md` 9행의 문장을 영어로 바꾸고 테스트를 교체해요.
5. 문서 4개 언어에 명령 한 줄을 더해요.
6. 임시 저장소와 임시 HOME에서 시간 초과와 `session_gone` 경로를 실제로 돌려 READY에 적어요(프로세스를 띄우는 변경).

## Risks

- **문서에 없는 형식**: 세션 파일의 `name`·`sessionId`는 공식 문서에 없어요. `host_wake`가 이미 `sessionId`·`pid`·`procStart`에 기대고 있어요. 형식이 바뀌면 명령은 `no_rename`으로 바로 끝나고, 임시 등록은 남아서 지금보다 나빠지지 않아요.
- **유휴 세션이 깨어나는가**: 배경 명령이 끝나면 유휴 세션이 새 턴을 받는 것은 리더 창에서 2026-12-23에 여러 번 관찰했지만, 받은 공식 문서에서는 그 문장을 못 찾았어요. 깨어나지 못해도 **등록은 명령이 직접 하므로** 리더는 레인을 봐요. 깨어남은 AC-11에서 확인해요.
- **임시 이름이 목록의 이름과 다를 수 있음**: 첫 입력 뒤 생성 제목이 기본 표시 이름을 대신하면, 임시 항목의 이름으로는 `lane-check`가 맞지 않아요. 그동안은 지금과 같이 메시지를 받지 못해요. 이름이 공백·한글 제목이면 임시 등록을 건너뛰어요(REQ-6). `/rename` 뒤의 등록에는 영향이 없어요.
- **임시 이름 동안 리더가 보낼 때**: 같은 세션이라 메시지는 그 창에 도착해요. 그 메시지가 턴이 되므로 레인은 기다리던 명령을 끝내고 지금 이름으로 진행해요(REQ-8, REQ-9). 배정(`card offer`, `card assign`)은 세션 id 기준이라 이름과 상관없어요.
- **진행한 뒤에 이름을 바꾸면** 자동으로 이어지지 않아요(지금과 같음). `/moai agent`를 다시 입력하면 새 이름으로 등록하고 옛 항목은 지워져요.
- **`/clear`를 `/rename`보다 먼저 하면** 세션 id가 바뀌어 기다리던 명령은 `session_gone`으로 끝나고, 옛 세션 id의 임시 항목이 리스가 끝날 때까지 남아요. `/moai agent`를 다시 입력하면 돼요.
- **손으로 바꾼 이름은 머신 잠금이 없음**(지금과 같음): 런처가 같은 `agent-` 이름을 다른 창에 줄 수 있고, 그때는 레지스트리가 뒤의 등록을 거절해요. 이 SPEC은 바꾸지 않아요.
- `session-register --help`를 고정하는 테스트가 더 있는지는 확인하지 않았어요(`not_run`). `check affected`가 잡아요.

## Interview

- Q1: 어디까지 진행해도 되는가 → A: 초안까지만이에요. 카드는 아직 잡지 않고, 승인 뒤에 구현해요(리더 지시 2026-12-23).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 작은 명령(`--await-rename`)과 skill 문장으로 풀어요. 열려 있음: skill 문장만 바꿔 모델이 셸 반복문으로 세션 파일을 지켜보기. | 셸 반복문은 레인의 셸 규칙(반복문·변수 금지)과 어긋나고 가드가 거절할 수 있으며 Windows에서 돌지 않아요. 문구만 고정하는 테스트밖에 못 만들어요. | 플래그를 빼고 REQ-7의 명령을 문장으로 바꿔요. |
| D-2 | 지금 창 이름으로 먼저 등록해요. 열려 있음: 임시 등록 없이 기다리기만. | 요청이 "`/rename`을 묻기 전에 등록"이고, 이름을 안 바꾼 레인도 리더가 볼 수 있어요. 지금도 이름을 안 주면 그 이름으로 등록해요. | REQ-6의 먼저 등록하는 부분을 빼요. |
| D-3 | 훅은 쓰지 않아요. 열려 있음: `UserPromptSubmit` 훅이 `sessionTitle`로 이름을 직접 정해 `/rename`을 없애기. | 새 훅 설치와 사용자 설정 변경이 필요하고, 그 제목이 메시지 이름에 반영되는지 확인하지 못했어요. | 별도 SPEC으로 해요. |
| D-4 | `/rename` 자체는 남겨요. 열려 있음: 지금 창 이름을 그대로 레인 이름으로 쓰기. | 기본 표시 이름은 생성 제목으로 바뀔 수 있고 `agent-` 이름 규칙을 잃어요. | REQ-6의 임시 이름을 최종 이름으로 써요. |
| D-5 | 기다리는 동안 턴이 오면 명령을 끝내고 그때의 이름으로 진행해요. 열려 있음: 명령이 답할 때까지 기다리기. | 지금도 아무 줄이나 입력하면 지금 이름으로 진행해요. 기다리게 하면 사용자의 작업과 리더의 배정이 대기 시간만큼 묶여요. | REQ-8~REQ-10을 빼고 REQ-7을 "명령이 답할 때까지"로 바꿔요. |

## Result

2026-12-24, agent-elisha, macOS에서 구현했어요. 카드 검사와 뮤턴트 결과는 READY 노트에 적어요.

- 바꾼 곳: `src/ops/session_register.rs`(`--await-rename`, `--wait-secs`), `src/host_wake.rs`(`named_records_of`, `record_state`), `skills/moai/workflows/agent.md`의 plain 세션 문장, `setup/sessions.md` 4개 언어의 명령 한 줄, `tests/session_await_rename_cli.rs`(새 파일, 9개), `tests/lane_team_names.rs`(테스트 1개 교체).
- 구현하며 정한 것: 끝난 프로세스가 남긴 기록의 이름은 읽지 않아요(`await_rename_ignores_the_name_of_an_exited_record`).
- 수정 전: 27개 중 17개 통과, 새 테스트 10개 실패.
- 수정 후: `cargo nextest run`의 8개 타깃(`session_await_rename_cli`, `lane_team_names`, `agent_delegation_text`, `agent_defs_package`, `skill_structure`, `session_registry_cli`, `session_registry_owner_id`, `session_lane_check_cli`)에서 162개 모두 통과했어요.
- 일회용 저장소와 일회용 HOME에서 직접 실행: `no_rename`(`reason: timeout`)은 `--wait-secs 3`으로 약 3초, `no_rename`(`reason: session_gone`)은 약 2초 뒤에 끝났어요. 레지스트리 폴더와 HOME에 쓴 것이 없고 남은 프로세스가 없었어요.
- 카드 검사: GitHub Actions run 51520712309, head `e11b26c85a`, `result=PASS`, `windows_clippy=not_run`. 아래의 "CI"는 이 run이에요.
- AC-11 ①은 2026-12-24 16:11 KST에 일회용 저장소에서 확인했어요. ②③과 HOME 상태 폴더 전체 검색은 `not_run`이고, Linux와 Windows의 실제 창도 `not_run`이에요.

- AC-1: met (macOS, 2026-12-23 12:07 KST 리더 관찰. Linux·Windows 실제 창은 not_run)
- AC-2: met (CI: `await_rename_registers_the_new_name_and_drops_the_provisional_entry` PASS)
- AC-3: met (CI: `await_rename_times_out_and_writes_nothing` PASS)
- AC-4: met (CI: `await_rename_ends_when_its_record_is_gone`, `await_rename_ends_when_its_process_has_exited` PASS)
- AC-5: met (CI: `await_rename_refuses_a_held_name` PASS)
- AC-6: met (CI: `await_rename_without_a_session_id_refuses` PASS)
- AC-7: met (CI: AC-2의 테스트가 실행 뒤 임시 HOME이 비어 있음을 확인해 PASS)
- AC-8: met (CI: `a_registration_after_the_wait_keeps_one_entry`, `two_waits_of_one_session_end_in_one_entry` PASS)
- AC-9: met (CI: `a_plain_session_registers_first_and_waits_for_the_rename` PASS)
- AC-10: met (CI: `lane_team_names`, `agent_delegation_text`, `agent_defs_package`, `skill_structure`, `session_registry_cli`, `session_registry_owner_id`, `session_lane_check_cli` PASS, 다른 기대값 수정 없음)
- AC-11: not_run (①만 일회용 저장소에서 확인: `/rename`만 입력해 `agent-` 이름이 `lane`이 되고 세션이 깨어났어요. ②③ not_run: 설치된 skill 본문이 옛 문장이에요. HOME 전체 검색 not_run)
