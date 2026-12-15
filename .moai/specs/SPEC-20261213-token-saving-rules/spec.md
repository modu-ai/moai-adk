---
id: SPEC-20261213-token-saving-rules
title: "토큰 절약 규칙: 리더 자동 압축 창을 프로필로 정하고, 카드가 끝나면 레인을 비워요"
status: approved
revision: 1
created: 2026-12-13
approval:
  by: user
  at: 2026-12-13
  basis: "리더 결정 노트와 결정 로그 326행(2026-12-13 23:53 KST): 사용자가 리더 채팅에서 승인을 골랐어요. 승인 대상 digest는 리더가 head 5f3232264d에서 moai spec show로 직접 읽은 approval_digest예요. D-5는 사용자가 같은 랜딩에 넣고 즉시 설치를 골랐고, 일반 세션 안내 한 줄은 붙이지 않아요."
  digest: "sha256:65bf8d657ce914c7026068e0dc0d196f2c30e636810eb2f00d02f7607231364c"
---

# 토큰 절약 규칙: 리더 자동 압축 창을 프로필로 정하고, 카드가 끝나면 레인을 비워요

## Interview

- Q1: 무엇이 문제예요? → A: 같은 날 이 Mac의 문맥 읽기가 77억 토큰이었고, 레인 세션이 카드 사이에 비워지지 않아 호출당 평균 문맥이 70~90만에 달했어요. 리더 라운드의 대부분은 "바뀐 것 없음"인데 호출마다 약 50만을 읽었어요(사용자 지시, 결정 315).
- Q2: 리더 문맥 상한을 어떻게 정해요? → A: 손으로 `/compact`하지 않고 Claude Code의 시작 플래그 `--autocompact`로 정해요. `claude --help`(2.1.346)는 `--autocompact <auto|tokens>`를 "자동 압축 창 크기(auto, 또는 100k 토큰 이상)"로 설명해요.
- Q3: 플래그와 환경 변수 중 무엇이 이겨요? → A: 공식 모델 설정 문서(code.claude.com/docs/en/model-config, 2026-12-13 읽음)는 `--autocompact`가 모든 설정 범위(관리 설정 포함)를 이기지만, 환경 변수 `CLAUDE_CODE_AUTO_COMPACT_WINDOW`는 "명령, 플래그, `autoCompactWindow` 설정보다" 우선한다고 적어요. 환경 변수의 값은 `200k` 같은 접미사를 v2.1.304 이상에서만 받고, 접미사 없는 숫자는 그 수의 토큰으로 읽어요(`200`은 200토큰).
- Q4: GLM에서도 같아요? → A: 아니에요. `GLM_ENV`가 `CLAUDE_CODE_AUTO_COMPACT_WINDOW=1000000`을 프로세스 환경과 인라인 `--settings` 양쪽에 넣어서, 플래그만 넘기면 환경 변수가 이겨요. GLM은 플래그가 아니라 이 변수의 값을 바꿔야 해요.
- Q5: 기본값은요? → A: 프로필에 값이 없으면 지금처럼 1M이에요(결정 317). 값이 있으면 그 값이에요. `/moai project`의 추천은 400k이고 선택지는 400k·600k·800k·1M이에요(결정 316). 이 저장소의 프로필에는 리더 400k를 기록해요.
- Q6: 레인은요? → A: 1M으로 두고, 카드가 끝나면 비워요. Orca가 있으면 리더가 `/clear`를 입력하고, 없으면 사용자에게 `/clear`를 안내해요. Orca는 선택적 연동이고 제품은 그것에 기대지 않아요(결정 142, 315).
- Q7: 프로필 키를 새로 만들면 위험이 있어요? → A: 있어요. `WorkFlowSettings`가 알 수 없는 필드를 거절해서(`deny_unknown_fields`), 이 키를 모르는 옛 moai는 키가 든 프로필을 읽지 못해요. 이 저장소에 키를 적는 시점은 설치된 moai가 키를 아는 때예요(D-5).

## Intent

리더 세션의 자동 압축 창을 프로필의 `work_flow.leader_autocompact`로 정하고, `moai cc|glm -l`이 그 값으로 호스트를 시작하게 하세요. 값이 없으면 1M이에요. 레인은 1M이고, 카드가 끝난 레인은 `/clear`로 비워요. 리더 라운드 20분, 라운드 지시문은 짧게, 리뷰마다 새 문맥이라는 나머지 규칙은 스킬 문서에 한 곳으로 적어요.

## Docs

- `moai cc|glm`의 도움말에 `--autocompact <크기>` 옵션을 더해요(역할이 있는 시작에서만 뜻이 있어요).
- 프로젝트 프로필 스키마에 `work_flow.leader_autocompact`(선택, `400k` `600k` `800k` `1M` 같은 값)를 더해요. 값이 없는 프로필은 그대로 읽혀요.
- `/moai project`의 NeXT-Flow 후속 질문에 리더 자동 압축 창 선택(추천 400k)을 더해요.
- `skills/moai/references/internal/loop.md`에 토큰 절약 규칙을 모아서 적고, `workflows/leader.md`·`references/flows/next-flow.md`·`CLAUDE.md`는 그곳을 가리키는 한 줄만 둬요.

## Non-goals

- `/compact`를 손으로 입력하는 규칙은 만들지 않아요. 플래그가 그 일을 해요.
- 일반 사용자 세션(역할 없는 `moai cc|glm`)의 압축 창은 바꾸지 않아요. 사용자가 직접 정한 `/autocompact` 설정이나 환경 변수도 지우지 않아요.
- 카드가 끝난 레인에 `/clear`를 입력하는 일을 Orca 없이도 하게 만드는 새 입력 수단은 만들지 않아요(안내까지만 해요).
- 반복되는 리더 읽기를 `moai` 명령 하나로 묶는 일은 이 SPEC이 아니에요(별도 카드로 쪼개요, 결정 315의 4).
- 모델 선택(리뷰·단순 작업에 작은 모델)은 권고 문장만 둬요. 모델을 강제하는 코드는 이 SPEC이 아니에요.
- 호스트에 `Claude Code`가 이미 정한 `auto`(약 400K) 계산을 바꾸지 않아요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `moai cc` or `moai glm` starts a leader session (`-l`), the launcher shall pass the host the leader window: the value of the launch's `--autocompact` option, else the profile's `work_flow.leader_autocompact`, else 1M. · failure: none — the three sources are read in a fixed order and the last one is a constant.
- REQ-2: When `moai cc` or `moai glm` starts a lane session (`-a`), the launcher shall pass the host the window of the launch's `--autocompact` option, else 1M. · failure: none — the same order as REQ-1 without the profile.
- REQ-3: When a launch has no role, the launcher shall pass no `--autocompact`. · failure: none — it is the behavior of a plain session today.
- REQ-4: When a resumed launch (`-r`, `-c`) has a role, the launcher shall pass the same window as the new launch of that role. · failure: none — the window is composed in the same place as the other launch flags.
- REQ-5: The launcher shall pass the window to `claude` as `--autocompact <n>`, where `<n>` is a plain token count, however the source wrote it. · failure: none — the count is the form every host version reads.
- REQ-6: The launcher and the profile shall accept a window written as a plain count, as `<n>k` or as `<n>M`, with a value from 100000 to 1000000 tokens.
- REQ-7 (REQ-6): IF the option or the profile holds a window outside the accepted forms or range, THEN the launcher shall refuse with a message that names the option or the key and does not print the value read from a secret source.
- REQ-8: When a GLM launch composes the host environment, the launcher shall write the window's token count as `CLAUDE_CODE_AUTO_COMPACT_WINDOW` in the process environment and in the inline settings object, in place of the constant 1000000. · failure: none — both places are built from one value.
- REQ-9: When a `claude` launch starts with `CLAUDE_CODE_AUTO_COMPACT_WINDOW` already set in the environment, the launcher shall note that the host lets the variable win over `--autocompact`. · failure: none — the note is one line added to the launch's notes.
- REQ-10: `project-plan` and `project-apply` shall write the optional key `work_flow.leader_autocompact` and read it back unchanged. · failure: none — it is one more optional field of the same block.
- REQ-11: When `/moai project` runs the NeXT-Flow follow-up questions, the interview shall ask the leader's auto-compact window as one selection, with 400k first and recommended, then 600k, 800k and 1M, and put the pick into `result.profile`'s `work_flow.leader_autocompact`. · failure: none — the pick is a selection from fixed options.
- REQ-12: When the profile already holds a leader window, the interview shall show it in the confirmation table with its source and ask again only for the row the user names. · failure: none — it is the rule every other held value already follows.
- REQ-13: The skill's loop reference shall state that after a card is done or released with nothing open, the leader clears the lane with `/clear` typed through `orca terminal send` only when the `orca` command exists and the lane's terminal handle is confirmed from its screen, and otherwise tells the user in one line to type `/clear`. · failure: none — it is a text rule.
- REQ-14: The skill's loop reference shall state the leader round as every 20 minutes, a lane message handled as it arrives, a short round instruction, and one shell call and one line when nothing changed. · failure: none — it is a text rule.
- REQ-15: The skill's loop reference shall state that each review starts in a fresh context and that review and simple work may use a smaller model. · failure: none — it is a text rule.
- REQ-16: The leader workflow, the NeXT-Flow reference and `CLAUDE.md` shall each carry one line that points to the loop reference for these rules, within the size caps they have today. · failure: none — a test reads the size of each file.
- REQ-17: When the integration is complete, this repository's profile shall hold `work_flow.leader_autocompact: 400k`. · failure: none — the key is one line and `project-plan` refuses an invalid value before it writes.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3, REQ-5): the composed host command of `-l` with a profile value 400k carries `--autocompact 400000`; of `-l` without a value, `--autocompact 1000000`; of `-a`, `--autocompact 1000000`; of a roleless launch, no `--autocompact`. · verify: `cargo nextest run --locked --offline --test launcher_autocompact argv`
- AC-2 (REQ-1, REQ-2): the `--autocompact` option wins over the profile for `-l`, and also changes `-a`; a window the option names reaches the host as its token count. · verify: `cargo nextest run --locked --offline --test launcher_autocompact option_wins`
- AC-3 (REQ-4): a resumed launch with a role composes the same window as a new launch; a roleless resume composes none. · verify: `cargo nextest run --locked --offline --test launcher_autocompact resume`
- AC-4 (REQ-6, REQ-7): `100k`, `400k`, `1M`, `1000000` are accepted; `99k`, `1100k`, `abc`, an empty value and `1.5M` are refused by the option and by the profile with a message that names the option or the key. · verify: `cargo nextest run --locked --offline --test launcher_autocompact value_forms`
- AC-5 (REQ-8): a GLM `-l` launch with a window of 400000 carries `CLAUDE_CODE_AUTO_COMPACT_WINDOW=400000` in its process environment and in the inline settings object, and a GLM `-a` launch carries 1000000. · verify: `cargo nextest run --locked --offline --test launcher_autocompact glm_env`
- AC-6 (REQ-9): a `claude` launch with the variable set in the environment adds the note and does not change the variable. · verify: `cargo nextest run --locked --offline --test launcher_autocompact ambient_variable`
- AC-7 (REQ-10): a profile with the key passes `project-plan`, is written by `project-apply` and is read back with the same value; a profile without the key is read as before. · verify: `cargo nextest run --locked --offline --test launcher_autocompact profile_key`
- AC-8 (REQ-11, REQ-12): the question bank holds one row for the leader window with the four options in that order and 400k recommended, the project workflow names the row in the NeXT-Flow follow-ups, and a held value is shown, not asked. · verify: `cargo nextest run --locked --offline --test token_rules_text interview_row`
- AC-9 (REQ-13, REQ-14, REQ-15, REQ-16): the loop reference states the three rule groups; the leader workflow, the NeXT-Flow reference and `CLAUDE.md` each point to it; no size cap was raised. · verify: `cargo nextest run --locked --offline --test token_rules_text --test next_flow_skill_scan --test leader_route`
- AC-10 (REQ-1, REQ-8): the dangerous path runs in a throwaway: a temporary project and HOME with a profile value, the real `moai` composing a GLM and a Claude `-l` launch in the listing mode, and the result is read back. · verify: `cargo nextest run --locked --offline --test launcher_autocompact throwaway`
- AC-11 (REQ-17): after the integration is installed, `moai profile` of this repository reads `leader_autocompact` 400k. · verify: `moai project-plan` on this repository's profile answers an unchanged plan.
- AC-12: the existing launcher and profile pins stay as they are. · verify: `cargo nextest run --locked --offline --test launcher_role_flags --test launcher_roleless --test launcher_advisor_setting --test product_cli`

## Scope

- write: `src/session.rs`, `src/main.rs`, `src/profile.rs` (the `launcher_autocompact` value type and the `work_flow` key)
- write: `src/help.rs` and `tests/fixtures/help/*.txt` (the option's help text; shared files, through a line lease)
- write: `tests/launcher_autocompact.rs`, `tests/token_rules_text.rs`
- write: `skills/moai/references/internal/loop.md`, `skills/moai/references/internal/interview.md`, `skills/moai/workflows/project.md`, `skills/moai/workflows/leader.md`, `skills/moai/workflows/agent.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/source-manifest.json`
- write: `CLAUDE.md`, `.moai/specs/SPEC-20261213-token-saving-rules/spec.md`
- write: `.moai/project.yaml` (in the same submission as the code, by the user pick recorded in Result)
- read-only: `src/launcher_init.rs`, `src/glm_settings.rs`, `tests/launcher_role_flags.rs`, `tests/launcher_roleless.rs`
- forbidden: a raised size cap, a deleted rule of the loop reference, `Cargo.toml`

## Plan

1. RED: the tests of AC-1 to AC-8 in `tests/launcher_autocompact.rs` and AC-8, AC-9 in `tests/token_rules_text.rs`, using the real binary in a temporary project and HOME.
2. In `src/session.rs`, add the window to the request and compose `--autocompact <n>` for a role launch; turn `GLM_ENV` into a function of the window; add the ambient-variable note.
3. In `src/main.rs`, declare `--autocompact`, read the profile's value for `-l`, and pass the window to the request for a new launch and for a resume.
4. In `src/profile.rs`, add the optional key and its check, with the `work_flow` messages the other keys use.
5. Skill text: the rules in `internal/loop.md`, the question row in `internal/interview.md` and `workflows/project.md`, one pointer line in each of `leader.md`, `agent.md`, `next-flow.md` and `CLAUDE.md`; the manifest hashes.
6. GREEN, then the pins of AC-12, then the throwaway of AC-10, then `check affected --card`.
7. After the green install (D-5), the profile line of this repository as the last commit and its own landing.

## Risks

- A profile that holds the key is refused by an installed moai that does not know it (`deny_unknown_fields`), and every `moai` command in this repository would stop. The line is therefore written only once the installed binary knows the key (D-5).
- A user who has `CLAUDE_CODE_AUTO_COMPACT_WINDOW` in their own environment keeps that window on `cc`, because the host lets the variable win. The launcher only says so (REQ-9).
- A 400k window compacts the leader sooner, so a leader that has not written its handoff note loses its working memory at the compaction. The leader's own rules (read the ledger and the handoff note after a compaction) stay in force.
- The size caps of `leader.md` (10880), `next-flow.md` (8192) and `audit.md` (8192) leave a few bytes; the text goes to the loop reference and the three files take one line each, taken out of an existing line.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | The profile keeps the human form (`400k`); the launcher passes the plain token count. | The environment variable reads a bare `200` as 200 tokens and reads suffixes only from v2.1.304; a plain count is read the same by every version and by both the flag and the variable. | Pass the suffix form. |
| D-2 | With no profile value the launcher passes 1M explicitly. | Claude Code's `auto` is tuned per model and is near 400K on current 1M models, so passing nothing could silently move a leader to 400k; decision 317 asks for 1M by default. | Pass nothing, and the host decides. |
| D-3 | The order is option, then profile, then 1M, and the window of a lane is the option or 1M. | Decisions 316 and 317: a value the user gives wins; the lane stays at 1M. | Add a profile key for lanes. |
| D-4 | A launch with no role passes nothing. | The decision names the leader and the lane; a plain session is the user's own. | Pass the profile's value to every session. |
| D-5 | The profile line of this repository lands after the installed moai knows the key. | An older installed binary refuses a profile that holds an unknown key; decision 245 installs only from a green tip. | Write the line in the same landing and install at once, with a stated reason. |
| D-6 | The question sits in the NeXT-Flow follow-ups and is not asked in other flows. | `internal/interview` allows no question outside that section, and only the NeXT-Flow uses leader and lane sessions. | Ask it in every run of `/moai project`. |
| D-7 | The `/clear` rule is text for the leader; no command types it. | The product does not depend on Orca (decision 142); the leader types it where the tool exists and tells the user where it does not. | Add a `moai` command that sends the line. |

## Result

승인 뒤 정해진 점이에요. 구현 결과는 구현이 끝나면 이 자리에 채워요.

- D-5(결정 로그 326행): 사용자가 "같은 랜딩에 넣고 즉시 설치"를 골랐어요. 이 저장소의 프로필 줄 `leader_autocompact: 400k`는 코드와 같은 제출 head에 들어가고, 리더가 랜딩 직후 설치한 뒤 조인 검사를 한 번 돌려요(결정 245의 명시 예외). 위 Decisions 표의 D-5 줄과 Plan 7, Risks 첫 줄은 이 선택으로 읽어요(승인된 본문은 그대로 두었어요).
- 일반(역할 없는) 세션 안내 한 줄은 붙이지 않아요(Non-goals 그대로). 요구사항 17개는 한 카드로 둬요.

### 구현 결과

- 코드: `src/session.rs`에 창 상수, `parse_window`, `glm_env`, `profile_leader_window`와 `--autocompact` 인자, GLM의 `CLAUDE_CODE_AUTO_COMPACT_WINDOW` 쓰기, 환경 변수 안내 한 줄을 넣었어요. `src/main.rs`는 `--autocompact <SIZE>` 옵션과 역할별 창 계산(리더는 옵션, 프로필, 1M 순서, 레인은 옵션, 1M 순서, 역할 없는 실행은 없음)을 맡아요. `src/profile.rs`는 선택 키 `work_flow.leader_autocompact`를 읽고 검증해요. 도움말은 `src/help.rs`와 골든 4개로 갱신했어요.
- 문서: 루프 참조에 리더 라운드 규칙 한 절을 넣고, 리더 워크플로·NeXT-Flow 참조·`CLAUDE.md`가 각각 한 줄로 가리켜요. 질문 은행에 `Leader window` 행을 추가하고 프로젝트 워크플로의 두 번째 후속 호출에 붙였어요. 크기 한도는 올리지 않고 짧은 문장으로 자리를 만들었어요.
- 테스트: `tests/launcher_autocompact.rs` 8개, `tests/token_rules_text.rs` 4개, 프로필 단위 테스트 1개를 새로 두었어요. 기존 핀은 두 곳만 바뀌었어요: 리더 실행의 정확한 인자 목록에 `--autocompact 1000000`이 들어갔고(`launcher_role_flags`), 후속 질문 행 이름 목록에 `Leader window`가 붙었어요(`project_next_flow_setup`). 둘 다 이 SPEC이 정한 동작 변경이고 한도나 검사를 낮춘 것이 아니에요.
- 호스트 조건: `--autocompact`는 Claude Code v2.1.221 이상이 필요해요(공식 CLI 참조, 2026-12-13 읽음). 이 컴퓨터는 2.1.346이에요.
- 확인하지 못한 것: 실제 호스트 세션이 창을 받아 쓰는 모습은 보지 못했고, 호스트를 스텁으로 바꾼 실행으로만 확인했어요. Windows와 Linux는 돌리지 않았어요.
- 설치 순서: 키를 모르는 구버전 moai는 이 프로필을 통째로 거절해요. 그래서 랜딩 직후 리더가 설치해요(D-5).
- 규칙 이름: 루프 참조의 "정리" 규칙은 `orca terminal send`라는 이름을 직접 쓰지 않고 "터미널 앱이 터미널로 글자를 보내는 명령을 갖고 있을 때(그 앱의 어댑터가 이름을 알려요)"로 적었어요. Orca라는 단어는 두 모드와 어댑터 밖에 나오지 않는다는 기존 테스트(Orca는 선택 사항)를 낮추지 않기 위해서예요. 실제 명령은 어댑터 문서가 이미 정한 `orca terminal send`와 화면 확인 규칙을 따라요.
- 레인 워크플로 포인터: Plan 5에 맞춰 `workflows/agent.md`에도 "레인은 스스로 비우지 않고, 리더가 끝난 카드 뒤에 비우며, 리뷰는 새 문맥에서 시작한다"는 한 줄과 루프 참조 포인터를 두었어요. 테스트가 이 포인터도 읽어요.
- 리뷰 뒤 수정: 프로필의 `leader_autocompact`가 숫자·불리언·목록이면 프로필 읽기가 키 이름으로 거절해요(손으로 고친 `400000`이 조용히 1M이 되던 길을 막았어요). `CLAUDE.md`에 리더 문맥 상한 한 줄(400k, 프로필 키, 옵션)을 더했고, `--autocompact` 값 확인을 이름 바꾸기보다 앞으로 옮겨 잘못된 값이 레지스트리를 바꾸지 않게 했어요. `leader.md`의 어색한 문장은 문구를 못 바꾸는 한도(10880바이트)와 고정 테스트 때문에 그대로 두었어요.
