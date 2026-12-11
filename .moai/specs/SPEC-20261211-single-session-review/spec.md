---
id: SPEC-20261211-single-session-review
title: "단일 세션의 리뷰는 에이전트 팀 팀원이 해요: moai가 중립 지시문을 만들고 팀원이 자기 세션 id로 판정해요"
status: approved
revision: 3
created: 2026-12-11
branch: task/939-single-session-review-20261211
approval: {by: user, at: 2026-12-11, basis: "리더의 USER-DECISION 노트 14532와 결정 로그 224: 사용자가 리더 채팅에서 직접 승인했고 D-1~D-5는 제안대로예요. 승인 digest는 리더가 노트에 적은 값이고 작성 레인이 같은 head 664bb26da1에서 moai spec show로 같은 값을 읽어 확인하고 옮겨 적었어요.", digest: "sha256:6cf042da64a6ba300a26472a6e3bc04f79e60c079fc89a7ca6b31da02daab0fb"}
---

# 단일 세션의 리뷰는 에이전트 팀 팀원이 해요: moai가 중립 지시문을 만들고 팀원이 자기 세션 id로 판정해요

## Intent

리더도 레인도 없는 단일 세션에서는 제출(READY)에서 흐름이 끝나고 독립 리뷰가 비어 있어요(리뷰 방식 연구 C-933, 권고 R5). 사용자가 방향을 정했어요(결정 로그 173, 그리고 221에서 확정): 리더가 없으면 작성 세션이 Claude Code 에이전트 팀의 팀원(별개 세션)을 만들고, 팀원이 중립 지시문으로 리뷰해서 자기 세션 id로 `card verdict`를 기록해요. 작성 세션이 직접 판정하는 것은 지금처럼 거절돼요(예약을 가진 적 있는 세션은 판정 불가).

리뷰어 지시문이 저자의 주장을 싣지 않는 것이 근거가 가장 강해요(arXiv:2603.18740 표 II, C-933 보고서 3절). 그래서 지시문은 moai가 고정 양식으로 만들어요: 카드 기준·SPEC·head·base·diff 명령·검사 결과 폴더·판정 명령 형식만 들어가요. 팀원은 팀을 만든 세션의 대화 이력을 이어받지 않아요(공식 문서, 아래). 이 SPEC의 몫은 두 가지예요: 지시문을 만드는 읽기 명령과, 단일 세션이 그 지시문으로 팀원을 만들게 하는 에이전트 흐름 문서의 한 단락. 읽는 사람은 단일 세션을 쓰는 사용자예요.

## Interview

- Q1: 리더 없는 세션의 리뷰는 어떻게 하나요? → A: 사용자 지시(2026-12-11 13:35 KST) "리더가 없을 경우 자체 리뷰해라. 에이전트 팀 모드로 하기로 하지 않았나?"에 "에이전트 팀 팀원"을 골랐어요. 작성 세션이 팀원을 만들고 팀원이 판정해요(결정 로그 221, 이전 방향인 결정 219의 `claude -p` 세션과 220의 리더 추가는 거둬졌어요).
- Q2: 에이전트 팀을 어떻게 켜고 권한 모드는 어떻게 하나요? → A: 사용자가 승인했고 Decisions D-1~D-5는 제안대로예요(결정 로그 224).

## Docs

- `moai card review-brief <카드>`는 읽기만 해요. 리더가 등록되지 않은 프로젝트에서, 리뷰 상태(`review`)이고 READY 범위가 tier 0·1인 카드에 대해 팀원에게 줄 중립 지시문(`instruction`)과 팀원을 만들 때 쓸 값(`spawn`: 에이전트 유형 `moai-audit`, 이름, 모델)을 JSON으로 답해요. 이 세션에서 에이전트 팀이 켜져 있는지(`teams.enabled`)와, 꺼져 있으면 켜는 방법도 답해요.
- 단일 세션은 그 지시문을 한 글자도 바꾸지 않고 팀원의 spawn 프롬프트로 써서 팀원을 만들고, 팀원의 완료 메시지를 기다려 결과를 사용자에게 알려요. 판정은 팀원이 자기 세션 id로 `moai card verdict`로 기록해요. 작성 세션은 판정을 쓰지 않아요.
- tier 2나 위험 경로(`bundle check`의 floor 목록)는 이 길로 리뷰하지 않아요. 리더가 등록돼 있어도 거절해요. 거절 답은 리더·에이전트 모드(`moai cc -l`, `moai cc -a`)를 안내해요.
- 예: `moai card review-brief <카드>` → `{"state":"ok","instruction":"…","spawn":{"agent_type":"moai-audit","name":"reviewer-c<n>"},"teams":{"enabled":true}}`.
- 공식 문서에서 읽은 사실(조사 에이전트가 2026-12-11 13:36~13:37 KST에 해당 페이지와 공식 CHANGELOG.md를 직접 읽었어요. 리더 요청 노트 14525의 질문에 대한 답이에요):

| 사실 | 문서의 문장(짧게) | 출처 |
| --- | --- | --- |
| 켜는 법 | "Enable them by setting `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` in your settings.json or environment." / "Agent teams are disabled by default." | code.claude.com/docs/en/agent-teams |
| 켜면 생기는 일 | "while agent teams are enabled, a subagent that Claude names launches as a teammate, so teams can form even when you didn't ask for one." | agent-teams |
| 팀원은 `-p`에서 안 만들어짐 | "In non-interactive mode with the `-p` flag, including Agent SDK sessions, Claude doesn't spawn teammates" | agent-teams |
| 만드는 법 | "Claude launches a teammate when it calls the Agent tool with a `name` while agent teams are enabled" (2.1.178부터 팀 설정 단계 없음) | agent-teams, CHANGELOG.md 2.1.178 |
| 별개 세션, 대화 이력 안 이어받음 | "Each teammate is a full, independent Claude Code session." / "The lead's conversation history does not carry over." | agent-teams |
| 권한 모드는 spawn 때 못 정함 | "You can't set per-teammate permission modes at spawn time. A new teammate starts with the lead's mode" | agent-teams (Permissions) |
| 리뷰어 역할 정의 재사용 | "Spawn a teammate using the security-reviewer agent type to audit the auth module." | agent-teams |
| 한 세션 한 팀, 중첩 없음 | "No nested teams: teammates cannot spawn their own teammates." | agent-teams (Limitations) |
| 비용 | "Agent teams add coordination overhead and use significantly more tokens than a single session." | agent-teams, costs |
| 베타 변수가 하는 일 | "Set to `1` to strip pre-release `anthropic-beta` request headers, the body fields that pair with them, and beta tool-schema fields such as `defer_loading` and `eager_input_streaming` from API requests." | code.claude.com/docs/en/env-vars |
| 변수가 에이전트 팀을 끄는지 | 찾지 못했어요. 문서·CHANGELOG(2.1.81, 2.1.123, 2.1.287, 2.1.319, 2.1.328)는 이 변수를 API 헤더·본문 필드·MCP 도구 검색·자동 모드 서버 확인에서만 말하고 에이전트 팀을 말하지 않아요. 둘을 함께 켰을 때의 동작은 문서에 없어요 | env-vars, llm-gateway-protocol, CHANGELOG.md |

- 문서에 없는 것(측정으로 확인해야 해요): 팀원의 Bash 도구가 읽는 `CLAUDE_CODE_SESSION_ID`가 팀원 자신의 id인지, 에이전트 팀을 켠 채 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`을 함께 줄 때 팀원이 만들어지는지, 에이전트 유형의 `tools` 제한이 팀원에게 적용되는지.
- 읽은 자료(리포): `src/session.rs`(`HOST_ENV`), `src/settings_write.rs`와 `src/claude_settings_merge.rs`(에이전트 팀 변수는 moai가 설정에 쓰지 않는 키로 관찰돼요), `src/card/verdict.rs`와 `src/ledger/workflow.rs`(`verdict_writer_block`), `src/card/auditor_candidates.rs`(`ready_range`), `src/card/land/check.rs`(`floor_tier`), `src/lane_registry.rs`(`session_entries`), `skills/moai/workflows/agent.md`, 리뷰 방식 연구 `~/.moai/reports/moai-adk/2026-12-10-review-method-research.md`.

## Non-goals

- moai가 `claude -p`나 별도 세션·창을 띄우지 않아요(결정 219·220은 거둬졌어요). 팀원은 작성 세션의 Claude가 에이전트 팀 기능으로 만들어요.
- moai가 에이전트 팀 변수를 설정 파일에 쓰지 않아요(설정 쓰기 검사가 그 키를 보호해요). 켜는 일은 사람이 환경에서 해요(D-1).
- 리더·레인 모드의 리뷰 배정, `card assign`, 자동 배정, `card verdict`, `card land`의 규칙은 바꾸지 않아요.
- 리뷰어 지시문에서 저자 서술을 빼는 일(권고 R1)은 리더의 감사 지시 양식이 하는 일이라 이 SPEC 밖이에요. 이 SPEC은 팀원 지시문에만 그 원칙을 써요.
- 단일 세션의 랜딩과 릴리스, tier 2 리뷰는 이 SPEC 밖이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card review-brief <card>` is called for a card in `review` whose READY range has tier 0 or 1 and no leader is registered, the command shall answer a fixed-form `instruction` and the `spawn` values of one reviewer teammate. · failure: none — the other cases are REQ-2.
- REQ-2: IF a leader is registered, the card is not in `review`, the card has no READY range, or the range's tier is 2 or touches a floor path, THEN the command shall refuse with the reason and the leader or agent mode guidance and answer no instruction.
- REQ-3: The command shall compute the tier from the range's changed paths itself and never read it from a note.
- REQ-4: The instruction shall come from one template that holds only the card's criteria, the linked SPEC path, the head, the base, the diff command, the check receipt folder and the verdict command form.
- REQ-5: The instruction shall hold no text of any READY note, any note written by a session that holds or held the card, or any conversation text.
- REQ-6: The answer shall carry `teams.enabled` read from the session's environment and, when it is off, the sentence that tells the person how to turn agent teams on.
- REQ-7: The command shall read the ledger and the git folder only and start no process.
- REQ-8: The agent workflow text shall tell a single session with no leader to spawn the teammate with the instruction unchanged as the spawn prompt, to write no verdict itself and to report the teammate's result to the user. · failure: none — a session that cannot spawn a teammate reports `no_review` and the card stays in `review`.
- REQ-9: The reviewer teammate shall record its verdict with `moai card verdict` under its own session id.
- REQ-10 (REQ-9): IF the teammate's session is one that holds or held the card, THEN `card verdict` shall refuse as it does today and the single session reports `no_verdict`.
- REQ-11: The help of `card review-brief` shall name the tier limit, the leader refusal, the `teams` field and the guidance.

## Acceptance

- AC-1 (REQ-1, REQ-3, REQ-7): in a fixture project with a tier 0 card in `review` and no leader entry, `card review-brief` answers the instruction and the spawn values, a note claiming tier 0 on a tier 2 range still refuses, and the ledger event count is unchanged · verify: `cargo test --offline --locked --test card card_review_brief_cli`
- AC-2 (REQ-2): a live leader entry, a card not in `review`, a card with no READY range and a tier 2 range each refuse with their own reason and answer no instruction · verify: `cargo test --offline --locked --test card card_review_brief_cli`
- AC-3 (REQ-4, REQ-5): a READY note with a sentinel sentence and a holder's note with another sentinel put neither into the instruction, while the criteria, head, base and diff command appear · verify: `cargo test --offline --locked --test card card_review_brief_cli`
- AC-4 (REQ-6): with the agent teams variable unset the answer says `enabled` false and how to turn it on, with `1` it says true · verify: `cargo test --offline --locked --test card card_review_brief_cli`
- AC-5 (REQ-8): the agent workflow text carries the spawn-verbatim rule and its byte budget test still passes · verify: `cargo test --offline --locked --test agent_delegation_text`
- AC-6 (REQ-10): a verdict written under a session that held the card is refused as today · verify: `cargo test --offline --locked --test card card_roles_cli`
- AC-7 (REQ-9): a throwaway run of one real teammate (agent teams on, the beta variable set as the launcher sets it) writes a verdict whose reviewer session is not the author session, shown in the READY note with the command and its output; if the run shows the teammate reads the lead's session id, the run is reported as a failed measurement and D-2 returns to the user · verify: `manual: throwaway run, evidence in the READY note`
- AC-8 (REQ-11): the help names the tier limit, the refusal, the field and the guidance, and the help fixture matches · verify: `cargo test --offline --locked --test card card_review_brief_cli`

## Scope

- write: `.moai/specs/SPEC-20261211-single-session-review/spec.md`
- write: `src/card/review_brief.rs`, `src/card/mod.rs`
- write: `src/ops/card.rs` (shared file, through `card line-lease`)
- write: `tests/card/card_review_brief_cli.rs`, `tests/card/main.rs`, `tests/agent_delegation_text.rs`, `skills/moai/workflows/agent.md`
- write: `skills/moai/references/source-manifest.json` (shared file, through `card line-lease`)
- read-only: `src/card/verdict.rs`, `src/ledger/workflow.rs`, `src/card/auditor_candidates.rs`, `src/card/land/check.rs`, `src/lane_registry.rs`, `src/session.rs`
- forbidden: `src/headless_run.rs`, `src/hook*`, `src/hook_guards*`, `src/settings_write.rs`, user settings under the home folder and any HOME state

## Plan

1. 승인 뒤 RED: AC-1~AC-4를 `tests/card/card_review_brief_cli.rs`(새 모듈, `tests/card/main.rs`에 등록)에 둬요. 버려도 되는 HOME과 `git init`한 임시 저장소를 써요.
2. `src/card/review_brief.rs`: 거절 규칙(REQ-2·3), 고정 지시문 양식(REQ-4·5), `teams` 필드(REQ-6)를 한 모듈에 둬요. 지시문에 넣는 값은 카드 기준 원문·SPEC 경로·head·base·수신증 폴더뿐이고, 범위·후보 읽기는 `auditor_candidates::ready_range`와 `floor_tier`를 그대로 써요.
3. 명령을 배선하고(`ops/card.rs`) 도움말과 픽스처, 문서 한 줄은 `card line-lease`로 짧게 써요.
4. `skills/moai/workflows/agent.md`에 단일 세션 규칙 한 단락을 더하고 글자 수 제한 테스트와 소스 manifest sha256을 맞춰요.
5. throwaway에서 실제 팀원 한 번(AC-7). 오르카는 이 기계의 운영자 대체 수단으로만 쓰고 제품은 의존하지 않아요. 에이전트 팀은 `-p`에서 팀원을 만들지 않으므로 대화형 세션이 필요해요.
6. `moai check affected --card`, guard-mutant 줄(tier 2), READY.

## Risks

- 에이전트 팀은 "켜면 Claude가 이름 붙인 서브에이전트가 팀원으로 시작된다"고 문서가 말해요. moai는 `moai-impl` 같은 기초 에이전트를 서브에이전트로 부르므로, 변수를 켠 세션에서는 그 위임 방식이 바뀔 수 있어요. 그래서 변수를 켜는 방식은 사용자가 정할 항목이고(D-1), 이 SPEC은 켜 주지 않아요.
- 팀원의 권한 모드는 spawn 때 정할 수 없고 만든 세션의 모드를 이어받아요(공식 문서). 작성 세션이 우회 모드이면 팀원도 그래요. 카드 기준 5("작성 세션의 권한 모드를 물려받지 않아요")는 이 방식으로는 지킬 수 없어요. 대신 에이전트 유형 `moai-audit`(쓰기 도구가 없는 정의)와 지시문의 "읽기만, 판정 명령 외에 쓰지 않아요"로 줄이고, 이 한계를 도움말에 적어요(D-3).
- 작성 세션이 spawn 프롬프트에 지시문 밖의 말(저자의 서술)을 덧붙이면 중립성이 깨져요. moai는 이를 막을 수 없어요. 에이전트 흐름 문서가 "지시문 그대로"를 규칙으로 두고, 팀원 지시문이 "READY 노트와 작성 세션의 노트는 읽지 않아요"를 말해요. 강제가 아니라 규칙이에요.
- 팀원의 Bash가 읽는 세션 id가 팀원 자신의 것인지는 문서에 없어요. 같은 id이면 `card verdict`가 거절하고 아무것도 기록되지 않아요(안전한 쪽). AC-7이 측정해요.
- 변수 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`과 에이전트 팀을 함께 켤 때의 동작은 문서에 없어요. 문서가 말하는 이 변수의 효과는 API 헤더·본문 필드 제거예요. 에이전트 팀이 꺼지면 결정 174를 이 용도에 맞게 고치는 일(예: 에이전트 팀만 예외)이 필요하고, 그 결정은 사용자에게 돌아가요(D-2).
- 비용: 팀원 한 명은 완전한 세션이라 토큰을 더 써요(공식 문서). tier 0·1에서만 쓰고 모델은 지시문 `spawn`이 정해요.
- 한 세션은 팀 하나만 가져요. 이미 팀을 쓰는 세션이면 리뷰어 팀원이 같은 팀에 들어가요.

## Decisions

사용자가 정할 항목이에요. 기본값(추천)으로 두었어요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 에이전트 팀을 켜는 방법: 사람이 단일 세션을 시작할 때 환경에 `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1`을 줘요. `review-brief`가 꺼져 있으면 그 방법을 말해요. moai는 설정에 쓰지 않고 런처도 이 변수를 넘기지 않아요. (대안: 런처가 역할 없는 `moai cc\|glm`에만 넘겨요 — 그러면 그 세션의 서브에이전트 위임이 팀원으로 바뀔 수 있어서 측정 뒤에 정해요.) | 켜면 서브에이전트 시작 방식이 바뀐다는 공식 문서, 설정 쓰기 검사가 이 키를 보호해요 | 안내 문장만 지워요 |
| D-2 | 결정 174의 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`은 그대로 둬요. 공식 문서는 이 변수가 API 헤더 등만 지운다고 말하고 에이전트 팀을 끈다는 말이 없어요. 둘을 함께 줄 때의 동작은 AC-7에서 처음 측정하고, 팀원이 안 만들어지면 "에이전트 팀만 예외"로 고치는 결정을 사용자에게 다시 물어요. | 공식 문서 읽기(위 표), 사용자 지시(결정 221) | 변수 결정은 이 SPEC이 바꾸지 않아요 |
| D-3 | 팀원의 권한 모드는 만든 세션의 모드를 이어받는다는 한계를 받아들여요(문서상 spawn 때 못 정함). 쓰기 도구가 없는 에이전트 유형 `moai-audit`와 읽기만 하라는 지시문으로 줄여요. | 공식 문서(Permissions) | 이 방식을 철회하면 모드를 정할 수 있는 다른 길을 찾아야 해요 |
| D-4 | 지시문은 `review-brief`가 만들고, 작성 세션은 그대로 spawn 프롬프트로 써요. 팀원이 별개 세션이라는 사실이 독립의 근거이고, 지시문의 중립이 편향 회피의 근거예요. | 사용자 지시, C-933 보고서 | 양식만 바꿔요 |
| D-5 | 기다리는 방식: 작성 세션은 팀원의 완료 메시지를 기다려 결과를 알려요(상한은 에이전트 흐름 문서가 정해요). 시간 안에 판정이 없으면 `no_verdict`이고 카드는 `review`에 남아요. | 팀원 메시지는 문서가 말하는 기본 전달 방식이에요 | 기다림을 지우면 사용자가 나중에 `card show`로 읽어요 |

## Result

구현은 `src/card/review_brief.rs` 한 곳이에요. `moai card review-brief <카드>`는 아무것도 쓰지 않고(`writes: false`) 지시문과 spawn 값을 답해요.

- 거절: `not_in_review`, `leader_registered`(살아 있는 리더 항목이 있을 때), `no_ready_range`(READY 노트에 기준이 없을 때도), `tier_2`(범위를 노트가 아니라 `floor_tier`로 계산해요; 안내문이 `moai cc -l`·`moai cc -a`를 말해요).
- 답: `instruction`(고정 영어 틀; 카드 이름, head·base, 읽기 전용 규칙, 번호 붙은 기준, SPEC 경로, diff 명령, 영수증 경로, FAIL 네 가지, `card verdict` 형식), `spawn {agent_type: moai-audit, name: reviewer-c<번호>, model: opus}`, `teams {enabled, how}`. 작성자나 보유자의 노트 글은 지시문에 들어가지 않아요.
- `skills/moai/workflows/agent.md` 8단계: 리더가 없는 세션은 `review-brief`를 돌리고, `teams.enabled`면 지시문을 그대로 spawn 프롬프트로 써 팀원 하나를 만들어요. 꺼져 있으면 `teams.how`를 전하고, 거절은 그대로 전하며, 판정을 쓰지 않은 팀원은 `no_verdict`로 둬요.

검증(제가 이 헤드에서 직접 돌린 것, 무거운 슬롯):

- `cargo test --offline --locked --test card -- card_roles_cli card_review_brief_cli card_verdict_cli` → exit 0, 29개 통과(AC-1~4, AC-6, AC-8 포함).
- `cargo test --offline --locked --test agent_delegation_text` → exit 0, 1개 통과(AC-5).
- 한계: 팀원 권한 모드는 만든 세션의 모드를 이어받아요(D-3). 팀원 Bash가 자기 세션 id를 보는지는 문서에 없어서 AC-7로 재요.

기준별 결과(검증 head `2428dbcca7`, `check affected --card` PASS, 독립 감사 PASS 노트 14568):

- AC-1: met — `card_review_brief_cli::ac1_a_tier_one_review_card_gets_the_instruction_and_the_spawn_values`와 `ac1_a_note_claiming_tier_zero_cannot_open_a_tier_two_range`가 통과하고, 이벤트·노트 수가 그대로예요(가드 뮤턴트: tier 2 거절을 끄면 이 테스트가 exit 101).
- AC-2: met — `ac2_each_refusal_names_its_own_reason`이 `not_in_review`, `no_ready_range`, `leader_registered`를 각각 가르고, 리더 검사를 끄면 exit 101이에요.
- AC-3: met — `ac3_the_instruction_holds_no_text_of_the_author`가 READY 노트와 보유자 노트의 표식 문장이 지시문에 없다는 것을 못박아요.
- AC-4: met — `ac4_the_answer_says_whether_agent_teams_are_on`이 변수 없음, `0`, `1`의 `teams.enabled`와 `how`를 확인해요.
- AC-5: met — `agent_delegation_text::leaderless_session_makes_one_review_teammate_from_the_brief`가 spawn 그대로 규칙, 거절·`teams.how` 전달, `no_verdict`를 못박고 `agent.md` 바이트 한도 테스트도 통과해요.
- AC-6: met — `src/card/verdict.rs`와 `src/ledger/`는 바뀌지 않았고 `card_roles_cli`·`card_verdict_cli`가 이 head에서 통과해요(작성 세션이 판정을 쓰면 거절돼요).
- AC-7: not_run — 버려도 되는 프로젝트에서 실제 세션을 띄웠지만 처음 보는 폴더의 신뢰 확인에서 멈췄고 사람이 답하지 않았어요. 보안 확인이라 대신 넘기지 않았어요. 사람이 신뢰를 답할 수 있을 때 다시 재요(카드 기준 3이 열려 있어요).
- AC-8: met — `ac8_the_help_names_the_limits_the_refusals_and_the_guidance`가 도움말의 tier 한계, `leader_registered`, `teams.enabled`, `moai cc -l`·`moai cc -a`를 확인해요.
