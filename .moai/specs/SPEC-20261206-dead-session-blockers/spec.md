---
id: SPEC-20261206-dead-session-blockers
title: "끝난 세션과 낡은 기록이 모두를 막지 않게: 작업 한도, 리뷰어 지정, 임대, tip 빨간불 진단, 손이 필요한 것과 상태줄"
status: approved
revision: 1
created: 2026-12-06
approval: {by: user, at: 2026-12-06, basis: "리더 USER-DECISION 노트 13154(AskUserQuestion, 14:29 KST, 결정 기록 14:29 KST 줄): 추천대로 승인, D-1~D-5 모두 추천안, SPEC은 나누지 않음. D-6 은 노트 13202와 digest 를 대조한 노트 13204(17:52 KST 결정, 결정 기록 17:52 KST 줄)로 사용자가 A 를 골랐어요. 작성 레인이 노트, 결정 기록, moai spec show 의 digest 를 다시 읽어 같은지 확인하고 옮겨 적음", digest: "sha256:9a6af1c39a35b56b8dda13f5a0a1098a92280fce0637e49d0e21599720b53284"}
---

# 끝난 세션과 낡은 기록이 모두를 막지 않게: 작업 한도, 리뷰어 지정, 임대, tip 빨간불 진단, 손이 필요한 것과 상태줄

## Intent

레인이 끝나거나 재시작해도 그 세션의 예약이 작업 한도를 채우고, 끝난 세션이 리뷰어로 남아 판정이 거절되고, 체크가 긴 동안 임대가 끝나고, tip 의 빨간 테스트가 레인 탓처럼 보이고, 범위 한 줄을 넓히는 데도 리더 왕복이 필요해요. 한편 닫힌(철회·합침) 카드가 상태줄에서 "멈춘 일" 로 보이고, 손이 필요한 것(랜딩 대기, 끝난 세션의 예약, 답 없는 결정)은 어디에도 한꺼번에 나오지 않아요. 이 SPEC 은 가드를 약하게 하지 않고, 이미 있는 증거를 정확하게 읽어서 죽은 것이 산 것을 막지 않게 하고, 오래 머문 카드마다 처리 제안을 하나씩 내서 모든 카드가 끝까지 닫히게 해요.

## Docs

리더와 레인과 사용자가 보는 것이 바뀌어요.

- 작업 한도는 보유 세션이 끝난 것이 증명된 예약을 세지 않아요. 증명이 안 되면 지금처럼 세요.
- `card verdict` 가 지정된 리뷰어 때문에 거절되면, 그 세션이 끝났는지와 리더가 실행할 `card assign` 한 줄이 같이 나와요.
- `card submit` 은 체크를 시작할 때 자기 예약을 한 번 갱신해요.
- `card submit --keep-open <기준 번호>` 로 일부 기준을 열어 둔 슬라이스 카드도 손 단계 없이 제출하고 `review` 로 가요.
- 체크가 FAIL 이면 "이 N개는 base 에서도 실패" 가 따로 나와요. 제출 게이트는 그대로예요.
- 범위 밖 거절에는 정확한 `card scope` 명령과 직접 넓혀도 되는 조건이 나와요.
- `moai card stats` (읽기 전용 JSON) 는 열린 카드 수, 랜딩 대기, 끝난 세션의 예약, 죽은 리뷰어 지정, 답 없는 결정 요청, 오래 머문 카드마다 처리 제안 하나를 보여 줘요. 상태줄과 `card list` 는 같은 열린 카드 정의를 써요.

예: `moai card stats` 가 `{"open": 105, "pass_waiting": {"count": 5, "oldest_age_secs": 61200, ...}, "proposals": [{"card": "<카드 이름>", "action": "land", "command": "moai card land-batch ..."}]}` 처럼 한 번에 답해요.

## Interview

- none: 레인은 사용자에게 직접 묻지 않아요. 열린 선택 5가지는 `## Decisions` 와 카드의 결정 노트에 있고, 사용자가 추천대로 골랐어요.

## Non-goals

- 리뷰어 지정을 자동으로 바꾸는 것(리더만 지정해요, 사용자 결정 없음)
- READY 게이트와 랜딩 게이트를 느슨하게 하는 것: 랜딩이 살아 있는 예약을 넘어가게 하는 것, 손으로 쓴 READY 노트가 카드 상태를 바꾸게 하는 것(D-6 의 B)도 하지 않아요
- 원장 스키마의 state 값 변경, `card review` 의 24시간 임대 변경
- base 에서 실패하는 테스트를 레인이 직접 돌려 보는 것(D-4 의 다른 선택)
- 닫힌 카드를 지우거나 상태를 바꾸는 것

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When the work limit counts the cards in work, the work limit shall leave out a card whose current reservation holder has exited and list it apart with the reason `holder ended`.
- REQ-2 (REQ-1): IF any part of the holder-exit proof (the launcher exited, its `.live` lock file exists and is not held, and its registry lease has ended) is missing, unknown or unreadable, THEN the work limit shall count the card as it does today.
- REQ-3: When `card verdict` refuses because another session is the assigned auditor, the refusal shall carry two facts: whether that session's launcher has exited, and the `card assign` line that names this session.
- REQ-4 (REQ-3): IF the liveness of the assigned session cannot be read, THEN the refusal shall say `unknown` and still print the `card assign` line.
- REQ-5: When `card submit` is about to run the check of a card the session holds, the command shall renew that reservation once before the check starts.
- REQ-6 (REQ-5): IF the renewal is refused, THEN `card submit` shall stop before the check, name the refusal and leave the ledger unchanged.
- REQ-7: When `card submit` stops or `card note` refuses a READY note because the check result is FAIL, the message shall list apart the failing tests that the recorded check log of the base commit also lists as failing, with that log folder.
- REQ-8 (REQ-7): IF no check log of the base commit can be read, THEN the message shall say that no record of the base's failures was found.
- REQ-9: While the check result is FAIL, the READY gate shall refuse the note exactly as it does today.
- REQ-10: When `card check` refuses a path outside the reservation, the refusal shall print the exact `card scope` command that widens it and the condition under which the lane widens it itself.
- REQ-11 (REQ-10): IF the path is a shared file of the profile, THEN the refusal shall print the `card line-lease` command as it does today instead of the `card scope` command.
- REQ-12: The `card list`, `card stats` and the status line shall each count open cards with one shared definition: a card whose state is not `done` and that is not withdrawn or folded.
- REQ-13: The status line shall not draw a withdrawn or folded card as paused work or as open work.
- REQ-14: When `card stats` runs, the command shall read the ledger, the session registry and the reservations only and print one JSON object with the open count, the cards waiting to land with the oldest age, the reservations of ended sessions with their release time, the assigned auditors that have ended, the unanswered decision requests and the proposals.
- REQ-15 (REQ-14): IF a part cannot be read, THEN `card stats` shall name that part in `unread` and still print the others.
- REQ-16: When a card has stayed in its state longer than the limit of that state, `card stats` shall print exactly one proposal for it that names the action and the exact command or the question for the user. · failure: none — a card whose age cannot be read gets no proposal and is named in `unread`
- REQ-17: When the status line renders, it shall show the number of cards that need a hand and the first of them, read through the same function as `card stats`. · failure: none — a read that fails leaves the item out as the line does today
- REQ-18: The status line card read shall stay within the render budget the line has today and add no statement to the pinned count of its read.
- REQ-19: When the leader round starts, the leader workflow shall tell the leader to run `card stats` and show its proposals to the user in one message. · failure: none — the text is a workflow instruction
- REQ-20: When `card submit` is given `--keep-open` with the numbers of open criteria, the command shall accept those criteria as open and run every other step exactly as it does today.
- REQ-21 (REQ-20): IF a listed number names no criterion or a criterion that is not open, or an open criterion is left out of the list, THEN `card submit` shall stop before any check, name that criterion and leave the ledger unchanged.
- REQ-22: While `--keep-open` is absent, `card submit` shall refuse an open criterion exactly as it does today.
- REQ-23: When `card submit --keep-open` passes every step, the card shall be in `review` with the kept criteria still `open`, as after a submit without it. · failure: none — a failing step leaves the ledger as it was, as today
- REQ-24: When `card submit --keep-open` writes the READY note, the note shall list each kept criterion as `open (kept)`. · failure: none — a note that cannot be written leaves the ledger as it was, as today
- REQ-25: While `--keep-open` is given, the READY note shall carry exactly one `leftovers:` line.

## Acceptance

- AC-1 (REQ-1, REQ-2): a held card of an ended session (launcher exited, lock file present and free, registry lease ended) is listed apart as `holder ended` and does not count; a card whose proof lacks one part, or whose session is alive or unknown, still counts · verify: `cargo nextest run --locked --offline --test card ended_holder_`
- AC-2 (REQ-3, REQ-4): the refusal of a verdict by a session that is not the assigned auditor says whether the assigned session ended, prints `moai card assign <card> --auditor <this session> --by leader`, and writes nothing; an unreadable liveness prints `unknown` and the line · verify: `cargo nextest run --locked --offline --test card dead_auditor_`
- AC-3 (REQ-5, REQ-6): `card submit` renews the held reservation once before the check and stops with the refusal named when the renewal is refused, ledger unchanged · verify: `cargo nextest run --locked --offline --test card submit_renews_`
- AC-4 (REQ-7, REQ-8, REQ-9): a FAIL check of a lane lists the tests that the base's recorded log also lists, names the log folder, says "no record" when there is none, and the READY note is refused as before · verify: `cargo nextest run --locked --offline --test card base_failure_`
- AC-5 (REQ-10, REQ-11): the out-of-scope refusal prints the exact `card scope` command and the widening condition; a shared file prints the `card line-lease` command only · verify: `cargo nextest run --locked --offline --test card scope_refusal_`
- AC-6 (REQ-12, REQ-13): a fixture ledger with open, done, withdrawn and folded cards gives one open count in `card list`, `card stats` and the status line, and the status line shows no paused count · verify: `cargo nextest run --locked --offline --test card --test statusline_flow open_count_`
- AC-7 (REQ-14, REQ-15, REQ-16): `card stats` on a fixture ledger prints every field, names an unreadable part in `unread`, and prints one proposal per card past its limit · verify: `cargo nextest run --locked --offline --test card stats_`
- AC-8 (REQ-17, REQ-18): the status line shows the needs-a-hand count and its first item from a fixture ledger; the card read adds no statement; the render time before and after is quoted in the READY note · verify: `cargo nextest run --locked --offline --test statusline_flow needs_a_hand_`
- AC-9 (REQ-19): the leader workflow names `card stats` and the one-message proposals, and stays within its byte budget · verify: `cargo nextest run --locked --offline --test leader_route end_workflow_`
- AC-10 (REQ-20, REQ-21, REQ-22, REQ-23, REQ-24, REQ-25): `card submit --keep-open 2,3` on a card with criteria 2 and 3 open hands in and moves the card to `review` with both still open and listed `open (kept)`; an unknown, a non-open or a missing number stops before any check with the ledger unchanged; without the option an open criterion is refused as before · verify: `cargo nextest run --locked --offline --test card submit_keep_open_`

## Scope

- write: `.moai/specs/SPEC-20261206-dead-session-blockers/`
- write: `src/card/wip_limit.rs`
- write: `src/card/verdict.rs`
- write: `src/ledger/workflow.rs`
- write: `src/card/submit.rs`
- write: `src/card/work.rs`
- write: `src/card/ready_receipt.rs`
- write: `src/card/stats.rs`
- write: `src/card/base_failures.rs`
- write: `src/card/mod.rs`
- write: `src/card/command.rs`
- write: `src/card/inbox.rs`
- write: `src/ledger/close.rs`
- write: `src/leader_brief.rs`
- write: `src/statusline/`
- write: `skills/moai/workflows/leader.md`
- write: `tests/card/main.rs`
- write: `tests/card/card_stats_cli.rs`
- write: `tests/card/card_wip_limit.rs`
- write: `tests/card/card_verdict_cli.rs`
- write: `tests/card/card_submit_cli.rs`
- write: `tests/card/card_ready_receipt_cli.rs`
- write: `tests/card/card_scope_widen_cli.rs`
- write: `tests/statusline_flow.rs`
- write: `tests/statusline_card_flow_icons.rs`
- write: `tests/statusline_counts_truth.rs`
- write: `tests/leader_route.rs`
- write: `tests/fixtures/home-style/`
- write: `docs-site/src/content/docs/ko/reference/statusline.md`
- line-lease: `src/ops/card.rs`
- line-lease: `src/help.rs`
- line-lease: `tests/fixtures/help/*.txt`
- line-lease: `docs/design-review/appendix/operations/card.md`
- line-lease: `skills/moai/references/source-manifest.json`
- line-lease: `tools/repo_scans.json`
- forbidden: `src/ledger/schema.rs`
- forbidden: `src/ledger/reservation.rs`
- forbidden: `src/card/land.rs`

## Plan

이 SPEC 은 다음 SPEC 의 문장을 바꿔요: `SPEC-20261125-wip-limit-live-leases` REQ-1 (끝난 세션의 예약은 증명되면 세지 않아요), `SPEC-20261124-card-flow-icons` REQ-4 (닫힌 카드를 멈춘 일로 세지 않아요, D-2 선택에 따라), `SPEC-20261124-statusline-counts-truth` REQ-8 (닫힌 카드 읽기를 한 정의로 모아요).

순서: 파일이 겹치는 카드가 먼저 랜딩된 tip 에서 시작해요. 사용자가 D-6 으로 고른 `card submit --keep-open`(REQ-20~25)은 레인의 손 왕복을 바로 없애는 일이라 승인된 슬라이스 중 가장 먼저 해요(`src/card/submit.rs`, `src/card/command.rs`, 한 줄씩 `card line-lease` 로 `src/ops/card.rs`, 도움말과 도움말 fixture).
1. 시작 조건: 이어받기 카드(`SPEC-20261206-lane-restart-takeover`)가 랜딩되어 `early_reclaim` 의 증명 함수와 `lane_registry` 가 바뀐 뒤, 그리고 상태줄을 건드리는 카드(`src/statusline/state.rs`, `tests/*.rs` 를 잡은 것)가 랜딩된 뒤에 시작해요. 시작 전에 `card check` 로 겹침을 다시 읽어요.
2. 작업 한도(REQ-1~2): 실패하는 테스트 → 증명 함수를 `wip_limit` 이 부르도록 → 목록에 `holder ended`.
3. 판정 거절 안내(REQ-3~4), 임대 갱신(REQ-5~6), 범위 거절 안내(REQ-10~11): 각각 실패하는 테스트 → 문구와 한 번의 갱신.
4. tip 빨간불 진단(REQ-7~9): 실패 테스트 이름을 체크 로그에서 읽는 `base_failures` 모듈, 기록된 base 로그 찾기, 거절·제출 메시지에 한 줄 덧붙이기. 게이트 판정 코드는 읽기만 해요.
5. 열린 카드 정의 하나(REQ-12~13): `card list`, 상태줄 읽기, `card stats` 가 부르는 한 곳. 상태줄의 `paused` 처리와 그 테스트·fixture·문서를 D-2 선택대로 바꿔요.
6. `card stats`(REQ-14~16): 필드마다 테스트, 상태별 기준 시간 표(D-1)는 한 상수 표로 두고 제안 문구는 한 곳에서 만들어요. 새 명령은 `src/ops/card.rs`, 도움말, 도움말 fixture, 문서를 `card line-lease` 로 한 줄씩 써요.
7. 상태줄(REQ-17~18)과 `leader.md`(REQ-19): `leader.md` 는 크기 상한이 있어서 새 줄만큼 기존 문장을 줄여요(상한을 올리는 일은 따로 정해요).
8. 위험 경로: 임시 프로젝트에서 끝난 세션의 예약이 있는 원장으로 `card take` 가 한도에서 막히던 것이 풀리는지, 고치기 전과 후에 실행해 READY 에 실어요. 상태줄 그리기 시간은 고치기 전과 후를 같은 fixture 로 재서 READY 에 실어요. 새 가드 테스트마다 `guard-mutant:` 한 줄을 실어요.
9. 랜딩 뒤 리더가 새 빌드를 설치해야 동작해요.

## Risks

- 끝난 세션 증명은 `early_reclaim` 의 첫 증명과 같아야 해요. 이어받기 카드가 증명을 바꾸므로, 시작 전에 그 tip 의 함수를 읽고 이 SPEC 의 문장과 맞는지 다시 확인해요. 맞지 않으면 SPEC 을 새로 써요.
- 상태줄은 읽기 시간 예산이 작아요(카드 읽기 대기 50 ms, 전체 그리기 800 ms). 등록 폴더를 읽는 일이 늘면 예산을 넘길 수 있어서, 끝난 세션 판정은 예약 몇 건에만 하고 시간이 모자라면 그 항목만 빼요. 전후 숫자를 READY 에 실어요.
- base 실패 기록은 base 커밋 이름의 체크 폴더(`target/check-affected-<base12>/`)가 어느 워크트리에든 남아 있을 때만 읽혀요. 기록이 없으면 "기록 없음" 이라고만 해요(D-4). 그래서 이 진단이 모든 빨간 tip 을 설명하지는 못해요.
- `check affected --card` 는 세션 id 를 비워서 돌리는 규칙이라 스스로 임대를 갱신할 수 없어요. REQ-5 는 `card submit` 에만 적용돼요(D-5). 손으로 돌리는 체크 앞의 `card renew` 한 줄은 `work.md` 를 건드리는 다른 카드가 랜딩된 뒤에 따로 해요.
- 상태줄의 `paused` 항목을 없애면(D-2 의 A) fixture 와 문서 몇 곳이 같이 바뀌어요. 아이콘 표 자체는 보드가 같은 기호를 써서 지우지 않아요. 스킬의 출력 스타일 참고 문서에 같은 설명이 있으면 그 파일도 이 카드 범위에 넣어요(범위 넓히기 조건에 맞는지 먼저 확인해요).
- `leader.md` 는 크기 상한까지 남은 바이트가 적어요. 다른 카드의 추가와 겹치면 먼저 랜딩되는 쪽이 남은 바이트를 써요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 처리 제안을 내는 기준 시간(추천): 답 없는 결정 요청 1시간, PASS 랜딩 대기 2시간, 끝난 세션의 예약과 죽은 리뷰어 지정은 발견 즉시, 리뷰 대기 지정 없음 4시간, ready 인데 아무도 안 잡음 24시간, draft 7일, 일부만 랜딩된 카드 24시간 | 사용자 선택 대기. 추천은 "오래 방치" 를 한 라운드(1~2시간)로 보고 보류 계열은 하루·일주일로 길게 | 상수 표 한 곳의 값을 고쳐요 |
| D-2 | 상태줄의 `⏸️` 항목(닫힌 카드 수)을 없애고, 닫힌 카드 수는 `card stats` 의 `closed` 에만 둬요(추천 A). 다른 선택 B: 남겨 두되 흐리게 | 사용자 선택 대기. 추천 이유: 닫힌 카드는 아무도 처리할 일이 없는데 큰 숫자가 일처럼 보여요 | 항목을 되돌리는 한 곳과 fixture |
| D-3 | 상태줄의 "손이 필요한 것" 순서(추천): 답 없는 결정 요청 → PASS 랜딩 대기 → 끝난 세션의 예약 → 죽은 리뷰어 지정 → 오래 머문 카드. 폭이 모자라면 앞의 것부터 남겨요 | 사용자 선택 대기. 추천 이유: 사용자를 기다리는 것이 가장 비싸고, 랜딩 대기가 그다음이에요 | 순서 표 한 곳 |
| D-4 | base 실패의 출처는 이미 남은 체크 로그를 읽기만 해요(추천 A). 다른 선택 B: 로그가 없으면 실패한 테스트만 base 에서 돌려 봐요(정확하지만 빌드가 한 번 더 들어요) | 사용자 선택 대기 | 출처 함수 한 곳 |
| D-5 | 임대 갱신은 `card submit` 에만 둬요(추천). `check affected --card` 는 세션 id 를 비워서 도니 스스로 갱신할 수 없어요. 카드 기준 3 의 문장을 그에 맞게 좁혀요 | 사용자 선택 대기. 카드 기준을 바꾸는 일이라 리더의 결정이 필요해요 | 카드 기준 문장 |
| D-6 | 리뷰 PASS 카드가 active 로 남아 랜딩이 거절되는 왕복은 `card submit --keep-open <기준 번호>` 로 없애요(A): 열어 둘 기준을 이름으로 적으면 슬라이스 카드도 손 단계 없이 제출하고 끝에 review 로 가요. 손으로 쓴 READY 노트가 상태를 바꾸는 B 는 하지 않아요. 랜딩의 소유권 관문과 READY 관문은 그대로예요 | 사용자 선택(2026-12-06 17:52 KST, 리더 USER-DECISION 노트 13202, 결정 기록 17:52 KST 줄): 추천 A. 조사 근거는 카드 노트 13201 | `--keep-open` 옵션과 그 테스트 |

## Result

슬라이스마다 이 SPEC 의 카드 READY 노트에 그때의 head, 체크 결과, 기준별 증거가 있어요. 이 줄은 슬라이스가 무엇을 바꿨는지만 적어요.

- AC-1: met — 슬라이스 3~4 에서 랜딩, `ended_holder_` 테스트(READY 노트의 체크 결과 PASS).
- AC-2: met — 슬라이스 1 에서 랜딩, `dead_auditor_` 테스트.
- AC-3: met — 슬라이스 1 에서 랜딩, `submit_renews_` 테스트.
- AC-4: met — 슬라이스 3~4 에서 랜딩, `base_failure_` 테스트.
- AC-5: met — 슬라이스 1 에서 랜딩, `scope_refusal_` 테스트.
- AC-6: met — `open_count_` 테스트(`--test card`, `--test statusline_flow`)와 상태줄에 paused 항목이 없다는 단언, 마지막 슬라이스의 체크 결과 PASS.
- AC-7: met — `stats_` 테스트 14개 통과, 마지막 슬라이스의 체크 결과 PASS.
- AC-8: partial — `needs_a_hand_` 테스트가 손 개수와 첫 카드를 증명하고 읽기 문장은 4개 그대로예요. 그리기 시간 전후 측정은 하지 못했어요(`HOME` 을 직접 지정하는 명령이 가드에 거절돼서 `not_run`).
- AC-9: met — `leader_route` 20개 통과(`leader.md` 10879 / 상한 10880 바이트), `lane_limit_resume_cli` 12개 통과.
- AC-10: met — 슬라이스 2 에서 랜딩, `submit_keep_open_` 테스트.

- 슬라이스 1 (REQ-3~6, REQ-10~11): 판정 거절 안내가 지정된 세션의 상태와 `card assign` 줄을 말해요. `card submit` 이 체크 전에 자기 임대를 한 번 갱신해요. 범위 밖 거절이 정확한 `card scope` 명령과 넓히는 조건을 출력해요. 랜딩됐어요.
- 슬라이스 2 (REQ-20~25, D-6): `card submit --keep-open <기준 번호>` 가 슬라이스 카드를 손 단계 없이 제출해요. 랜딩됐어요.
- 슬라이스 3~4 (REQ-1~2, REQ-7~9): 작업 한도가 끝난 세션의 예약을 `holder ended` 로 따로 두고, 실패한 체크가 base 의 기록된 체크도 실패한 테스트를 따로 이름 붙여요. 랜딩됐어요.
- 슬라이스 5 (REQ-12~16, D-1, D-3): 열린 카드 정의 한 곳(`ledger::close::OPEN_CARD_WHERE`)과 읽기 전용 `moai card stats`: 열린 카드 수, PASS 랜딩 대기, 끝난 세션의 예약과 죽은 리뷰어 지정, 답 없는 결정 요청, 기준 시간을 넘긴 카드마다 처리 제안 하나, 읽지 못한 부분은 `unread`. 랜딩 제안은 `moai card land-batch C-n=<head> --by leader` 이고, 끝난 세션 판정은 세 부분 증명(`holder_launcher_proof`)을 써요. 리뷰 PASS.
- 슬라이스 6 (REQ-13, REQ-17~19, D-2, D-3): 상태줄이 같은 열린 카드 정의를 쓰고 `⏸️` 항목을 없앴어요. 손이 필요한 카드를 `✋ <개수> (<단계 아이콘> <카드>)` 로 보여 줘요. `card stats` 와 같은 함수(`needs_a_hand`)를 부르고, 읽기에는 문장을 더하지 않아요(`FLOW_STATEMENTS` 는 4개 그대로, 첫 문장이 `updated_at` 을 함께 읽어요). 상태줄의 손은 읽기 문장 4개가 가진 사실(draft, ready, PASS 대기, 결정 요청, 일부만 랜딩)만 쓰고, 끝난 세션의 예약과 죽은 리뷰어는 `card stats` 에만 있어요. `leader.md` 라운드 단계가 `card stats` 의 제안을 한 번에 보여 주라고 적고(크기 상한 안), 소스 매니페스트 해시를 갱신했어요. 그리기 시간 전후와 체크 결과는 READY 노트에 있어요.
