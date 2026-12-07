---
id: SPEC-20261207-launcher-resume
title: "moai cc and moai glm continue an existing conversation with -r/--resume and -c/--continue, with the same launch choices and no new session name"
status: approved
revision: 1
created: 2026-12-07
branch: card/c745-resume-20261204
approval: {by: user, at: 2026-12-07, basis: "카드 노트 13302(리더 대화의 선택 질문, 2026-12-07 07:2x KST)와 결정 기록의 같은 시각 줄: 사용자가 승인을 골랐어요. 승인 대상 digest는 리더가 head d014c717ea의 spec.md로 `moai spec show`를 돌려 읽은 값이고 작성 레인이 같은 값을 다시 확인하고 옮겨 적었어요.", digest: "sha256:312c260333a97863f8a476af25c4ffcb51c3bb8e2a0b040a49606a8b3dfa5c9d"}
---

# moai cc and moai glm continue an existing conversation with -r/--resume and -c/--continue, with the same launch choices and no new session name

## Intent

`moai cc`와 `moai glm`은 새 세션만 열 수 있어요. 레인의 GLM 키를 바꾼 뒤 429가 계속 나서 레인을 다시 띄워야 할 때도 대화를 잇지 못하고 새 대화로 시작해야 해요(사용자 지시, 2026-12-04: "moai 론처는 --resume 기능이 없다. moai glm -a -r id 또는 --resume 하면 이어서지도록 수정해라"). 이 SPEC은 Claude Code의 `--resume`과 `--continue`를 론처가 그대로 넘기게 해요. 이어 붙인 세션도 새 실행과 같은 권한 모드, 모델, effort, 키 helper를 쓰고, 레인 이름은 새로 고르지 않아요.

이 SPEC은 이미 리뷰를 마친 변경(카드 브랜치 `card/c745-resume-20261204`의 head `c85a69ee32`, 리뷰 노트 13125, 판정 PASS tier 2)만 다뤄요. 새 동작을 더하지 않아요. 변경이 권한 모드(bypass)와 HOME 이름 잠금을 결정하는 코드를 건드리기 때문에 리뷰가 tier 2였고, 그래서 승인된 SPEC이 있어야 랜딩할 수 있어요.

## Docs

- 사용법. `moai cc|glm`에 옵션 둘이 더해져요. `-r, --resume [<id>]`는 그 세션(id나 이름)을 이어 가고, 값을 빼면 Claude Code의 세션 고르기 화면을 열어요. `-c, --continue`는 현재 폴더의 가장 최근 대화를 이어 가요. 둘을 함께 주면 거절해요.
- 예: `moai glm -a -r agent-ruth`는 `agent-ruth` 레인의 대화를 이어 붙여요. 레인 이름이 아닌 값(세션 id), 값 없는 `-r`, `-c`는 이름을 알 수 없어서 `moai glm -a -r <값> --name agent-<이름>`으로 다시 치라고 알리며 거절해요. 리더는 `moai cc -l -r <id>`로 이어 붙이고 이름은 `leader-<프로젝트>`예요.
- 이어 붙인 세션은 `/moai agent`·`/moai leader` 첫 입력을 다시 받지 않아요. 대화가 이미 역할 모드를 담고 있다고 보기 때문이에요.
- 역할 없는 `-r`/`-c`는 호스트 자신의 권한 모드로 시작하고 bypass를 받지 않아요.
- `--dry-run`은 `--resume`이나 `--continue`가 붙은 명령줄을 JSON의 `argv`로 보여 줘요. `moai cc|glm --help`의 옵션 표와 도움말 골든 파일이 두 옵션을 적어요.
- 읽은 자료(공식 문서 `code.claude.com/docs/en/cli-reference`, 2026-12-04에 이 변경을 구현한 레인이 읽은 값이에요): `--resume`·`-r`은 ID나 이름으로 세션을 재개하고 인자가 없으면 대화형 고르기 화면을 열며, `--continue`·`-c`는 현재 폴더의 가장 최근 대화를 이어 가요. 이 SPEC을 쓰면서 다시 읽지는 않았고 웹 읽기에는 체크섬이 나오지 않아서 기록하지 않았어요.

## Non-goals

- `--fork-session`과의 조합. 문서가 `--resume`·`--continue`와 함께 쓸 수 있다고 하지만 이 변경은 넘기지 않아요.
- 호스트가 대화의 이름을 유지하는지 확인하는 일, 이어 붙인 세션이 역할 모드를 유지하는지 실제 세션으로 재는 일(Risks).
- 공백이 든 세션 이름이나 경로를 `-r` 값으로 넘기는 일. 지금의 입력 검사가 공백을 거절해요.
- `-a`/`-l`과 함께 준 PROMPT를 거절하게 바꾸는 일(Risks).
- 저장된 leader 행을 새 `-l`이 읽게 하는 일. 새 `-l`은 SPEC-20261124-launcher-retire-role-flags REQ-5와 SPEC-20261125-agent-team-session-names AC-5대로 저장된 leader 행을 읽지 않고, 이어 붙이는 `-l`도 그와 같아요.
- Windows·Linux에서의 확인(`not_verified`).

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `-r` 또는 `--resume`이 `moai cc|glm`에 주어지면, the launcher shall 호스트 명령줄에 `--resume <값>`을 넣고 값이 없으면 `--resume`만 넣는다.
- REQ-2: When `-c` 또는 `--continue`가 주어지면, the launcher shall 호스트 명령줄에 `--continue`를 넣는다 · failure: none — 호스트가 현재 폴더의 가장 최근 대화를 찾고, 없으면 호스트가 알려요.
- REQ-3 (REQ-1): IF `--resume`과 `--continue`가 함께 주어지면, THEN the launcher shall 두 플래그를 이름 붙여 거절하고 계획, 잠금, 초기화보다 먼저 아무것도 시작하지 않는다.
- REQ-4 (REQ-1): IF `--resume` 값이 `-`로 시작하거나 입력 검사를 통과하지 못하면, THEN the launcher shall 호스트를 시작하지 않고 값이 플래그가 아니라 세션 이름이어야 한다고 거절한다.
- REQ-5: When `-a` 또는 `-l`이 REQ-1이나 REQ-2와 함께 주어지면, the launcher shall 권한 모드, 모델, effort, advisor, 키 helper를 같은 플래그의 새 실행과 같게 고른다 · failure: none — 같은 선택 코드를 지나요.
- REQ-6: When 역할 플래그 없이 `-r` 또는 `-c`가 주어지면, the launcher shall 호스트 자신의 권한 모드로 시작하고 역할 bypass를 주지 않는다 · failure: none — 역할 플래그만 bypass를 정해요.
- REQ-7: When REQ-1이나 REQ-2가 적용되면, the launcher shall 호스트 명령줄에 첫 입력(`/moai agent`, `/moai leader`)을 넣지 않는다 · failure: none — 대화가 역할 모드를 이미 담고 있다는 전제는 Risks에 적었어요.
- REQ-8: When `-l`이 REQ-1이나 REQ-2와 함께 주어지면, the launcher shall 새 `-l` 실행이 쓰는 이름(`--name`을 줬으면 그 이름, 아니면 `leader-<프로젝트>`)을 쓰고 HOME 이름 잠금을 그 이름으로 잡는다.
- REQ-9: When `-a`가 REQ-1이나 REQ-2와 함께 주어지고 `--name`이 있거나 `--resume` 값이 유효한 `agent-<이름>`이면, the launcher shall 그 이름을 쓰고 HOME 이름 잠금을 그 이름으로 잡는다.
- REQ-10 (REQ-8, REQ-9): IF 그 이름의 HOME 잠금을 다른 세션이 쥐고 있으면, THEN the launcher shall 호스트를 시작하지 않고 이유를 말하며 거절한다.
- REQ-11 (REQ-9): IF `-a`의 재개에 `--name`도 `agent-` 값도 없으면, THEN the launcher shall 새 이름을 고르지 않고 `moai <cc|glm> -a <형태> --name agent-<이름>`을 보여 주며 거절한다.
- REQ-12: When `--dry-run`이 REQ-1이나 REQ-2와 함께 주어지면, the launcher shall 재개 플래그가 든 명령줄을 JSON `argv`로 보여 주고 호스트를 시작하지 않는다 · failure: none — 읽기만 해요.
- REQ-13: The `moai cc|glm` help shall `-r, --resume`과 `-c, --continue`의 뜻, 같은 선택, 첫 입력을 보내지 않는 것, 레인의 이름 규칙을 적는다.

## Acceptance

- AC-1 (REQ-1): 값이 있는 `-r`은 `--resume <값>`을, 값 없는 `--resume`은 `--resume` 하나만 명령줄에 넣고, 가짜 claude로 실제 실행해도 같은 명령줄이 기록돼요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_lane_resume_with_an_id a_bare_resume a_real_launch_records`
- AC-2 (REQ-2): `--continue`가 명령줄에 들어가요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_continue_passes`
- AC-3 (REQ-3): `-r`과 `--continue`를 함께 주면 거절하고 두 플래그를 이름으로 말해요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli resume_and_continue_together`
- AC-4 (REQ-4): `--resume=--continue`처럼 플래그 모양의 값은 호스트에 넘기지 않고 거절해요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_resume_id_cannot_start_with_a_dash`
- AC-5 (REQ-5): 같은 임시 HOME의 저장된 행에서 재개한 `-a`와 `-l`의 모델·effort가 새 실행과 같고, 재개한 레인은 "no role" 노트를 받지 않아요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli --test launcher_role_flags a_lane_resume_takes a_leader_resume_takes ac5_`
- AC-6 (REQ-6): 역할 없는 `-r`과 `--continue`는 `--dangerously-skip-permissions`가 없고 `cc` 기본 `auto`예요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_roleless_resume`
- AC-7 (REQ-7): 재개한 레인의 명령줄에 `/moai agent`가 없어요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_lane_resume_with_an_id`
- AC-8 (REQ-8): 재개한 `-l`이 `--name`으로 준 리더 이름과 bypass를 그대로 가져요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_leader_resume_keeps`
- AC-9 (REQ-9, REQ-11): `-a -r agent-<이름>`은 그 이름으로 이어지고, 이름을 알 수 없는 `-r <id>`, `-r`, `-c`는 다시 칠 명령을 보여 주며 거절해요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli a_lane_resume_by_a_lane_name a_lane_resume_without_a_known_name`
- AC-10 (REQ-10): 잠긴 이름의 재개가 호스트를 시작하지 않고 거절해요. 이 경로를 따로 고정하는 테스트는 아직 없어요(Risks) · manual: 리뷰어가 `src/main.rs`의 `plan_fixed` 호출과 `src/session/machine_names.rs`의 `plan_fixed`·`probe` 거절 문장을 읽어요
- AC-11 (REQ-12): 위 dry-run 테스트들이 모두 `--dry-run` 출력의 `argv`를 읽어요 · verify: `cargo nextest run --locked --offline --test launcher_resume_cli`
- AC-12 (REQ-13): 도움말 표와 골든 파일이 두 옵션을 적고 도움말 레이아웃 테스트가 통과해요 · verify: `cargo nextest run --locked --offline --test help_layout`

## Scope

- write: `.moai/specs/SPEC-20261207-launcher-resume/spec.md`
- write: `src/main.rs`, `src/session.rs`, `src/help.rs`
- write: `tests/launcher_resume_cli.rs`, `tests/fixtures/help/all.txt`, `tests/fixtures/help/all-60.txt`, `tests/fixtures/help/all-80.txt`, `tests/fixtures/help/all-dumb.txt`, `tests/fixtures/state_folder_literals/allow.tsv`
- read-only: `tests/launcher_role_flags.rs`, `src/session/machine_names.rs`, `.moai/specs/SPEC-20261125-agent-team-session-names/spec.md`, `.moai/specs/SPEC-20261127-launcher-session-names/spec.md`
- forbidden: `.moai/project.yaml`, `CLAUDE.md`

## Plan

코드는 이미 카드 브랜치 head `c85a69ee32`에 있고 리뷰를 마쳤어요. 이 SPEC은 문서를 더해요.

1. 이 SPEC을 카드 브랜치에 커밋하고 카드에 연결해요(`card spec`). `moai spec check`의 오류는 0이에요.
2. 리더가 `moai spec show`의 `approval_digest`를 읽어 사용자에게 승인을 받으면, 이 레인이 승인 줄을 옮겨 적어요(작성 레인이 digest를 다시 확인하고 옮겨 적어요). 이 레인은 승인을 스스로 정하지 않아요.
3. 승인된 SPEC이 든 head를 리더가 랜딩해요. SPEC 파일만 바뀐 커밋이라 리뷰된 코드 head가 달라지지 않아요.
4. 랜딩 뒤 새 빌드를 설치하면 이어 붙인 세션이 역할 모드를 유지하는지 실제 세션으로 한 번 재요(Risks의 첫 줄). 이 측정은 이 SPEC의 승인 조건이 아니에요.

## Risks

- 첫 입력을 보내지 않는 것(REQ-7)은 "이어 붙인 대화가 이미 역할 모드를 담고 있다"는 판단에 기대요. 실제 호스트로 재 보지 않았어요(`not_run`, 리뷰 노트 13125). 틀렸다면 재개한 레인이 역할 모드 없이 시작해요. 설치 뒤 세션 한 번이면 확인돼요.
- 실제 호스트에서 `--resume`과 `--name`이 함께 쓰일 때의 동작은 확인하지 않았어요. 호스트가 대화의 이름을 유지하는지도 확인하지 않았어요.
- 잠긴 이름의 재개 거절(REQ-10)을 고정하는 테스트가 없어요. 기존 이름 잠금 코드를 그대로 지나고 코드를 읽어 확인했어요(리뷰 노트 13125).
- 가짜 claude로 실제 실행하는 테스트는 `-a -r <id>` 하나예요. 값 없는 `--resume`과 `-l -r`은 `--dry-run`으로만 확인했어요.
- `-a`/`-l`과 함께 준 PROMPT는 재개에서는 거절하지 않고 버려요(새 역할 실행은 거절해요). `--dry-run`의 notes에만 보여요(리뷰 노트 13125의 비차단 항목).
- `--resume` 값에 공백이 있으면 입력 검사가 거절해서 공백이 든 세션 이름이나 경로는 넘길 수 없어요.
- 값 있는 형태를 쓰는 사람이 값을 빼려고 `-r` 뒤에 다른 낱말을 두면 그 낱말이 값으로 읽힐 수 있어요. 이 입력은 테스트로 확인하지 않았어요.
- 리뷰된 변경이 권한 모드와 이름 잠금을 정하는 코드를 건드려서 tier 2예요. 역할 없는 재개가 bypass를 받으면 권한 상승이라서, 역할 플래그만 bypass를 정하게 둔 것이 이 SPEC의 가장 중요한 줄(REQ-6)이에요.

## Interview

- Q1: 이 작업의 범위와 방향은? → A: (사용자 결정, 2026-12-04, 카드 노트 12762·12763) `moai cc`와 `moai glm` 모두 `-r/--resume`을 지원하고, 역할 없는 세션(`--name`)과 `-a`, `-l` 모두에서 써요. `-c/--continue`도 같은 규칙으로 지원하고 둘을 함께 주면 거절해요.
- Q2: 레인(`-a`)을 이어 붙이는데 이름을 알 수 없으면? → A: (사용자 결정, 2026-12-06 11:27 KST, 카드 노트 13121) 거절하고 다시 칠 명령(`--name agent-<이름>`)을 보여 줘요. 새 이름을 만들지 않아요.
- Q3: 이 SPEC의 승인은? → A: (사용자 결정, 2026-12-07 06:4x KST, 카드 노트 13298) 보유 레인이 리뷰된 변경만 다루는 작은 SPEC draft를 쓰고 리더가 digest를 읽어 사용자에게 승인을 받아요. 승인 줄은 그 뒤에만 들어가요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `-r/--resume [<id>]`와 `-c/--continue`를 `moai cc`와 `moai glm` 둘 다에 두고, 둘을 함께 주면 거절한다. | 사용자 결정 2026-12-04(노트 12762, 12763). | 옵션과 거절 한 곳을 지워요. |
| D-2 | 레인 이어 붙이기에서 이름을 알 수 없으면 새 이름을 고르지 않고 거절한다. | 사용자 결정 2026-12-06 11:27 KST(노트 13121). 이름 잠금 보장이 유지되고 변경이 작아요. | 거절을 이름 없이 이어 붙이기로 바꾸면 같은 이름의 세션이 둘 생길 수 있어요. |
| D-3 | 재개에는 첫 입력을 보내지 않는다. | 구현 레인의 판단(노트 12793): 이어 붙인 대화가 이미 역할 모드를 담아요. 실측은 하지 않았어요(Risks). 사용자가 따로 고른 것이 아니에요. | `claude_argv`의 한 조건을 지우면 첫 입력을 다시 보내요. |
| D-4 | 역할 없는 재개는 bypass를 받지 않고 호스트 자신의 모드로 시작한다. | bypass를 재개 옵션으로 얻으면 권한 상승이라서 보안 리뷰 수정(노트 12793의 4aae1bc0e8)과 리뷰 노트 13125가 확인했어요. | 하지 않아요(권한 상승). |
| D-5 | 역할은 `first_input`이 표시하고(역할 플래그가 정하는 모델·effort·notes가 새 실행과 같게), 호스트 명령줄에서만 재개 때 빠진다. | 이전 리뷰 FAIL(노트 12802)의 수리. 요청에 role을 채우던 방식은 새 `-l`이 저장된 leader 행을 읽게 만들어 SPEC-20261124 REQ-5와 어긋났어요. | 다시 role을 채우면 새 `-l`의 동작이 바뀌어요. |
