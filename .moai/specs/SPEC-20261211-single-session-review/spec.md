---
id: SPEC-20261211-single-session-review
title: "단일 세션의 리뷰는 리더를 추가해서 해요: 제출 답이 리더와 리뷰어 레인을 여는 길을 알려 줘요"
status: draft
revision: 2
created: 2026-12-11
branch: task/939-single-session-review-20261211
---

# 단일 세션의 리뷰는 리더를 추가해서 해요: 제출 답이 리더와 리뷰어 레인을 여는 길을 알려 줘요

## Intent

리더도 레인도 없는 단일 세션에서는 제출(READY)에서 흐름이 끝나고 독립 리뷰가 비어 있어요(리뷰 방식 연구 C-933, 권고 R5). 사용자가 방향을 정했어요(결정 로그 173·174, 그리고 220에서 바꿈): moai가 리뷰용 `claude -p` 세션을 띄우지 않고, "리더 없는 세션은 리더를 추가해서 써요". 리더를 시작하는 길(`moai cc -l`)은 이미 있고, 리더는 리뷰어를 배정하는 길(`card auditor-candidates`, 자동 배정, `card assign`)도 이미 가져요. 판정은 지금처럼 리뷰어가 자기 세션 id로 기록하고 작성 세션은 거절돼요.

없는 것은 "리더가 없다는 사실과 다음에 무엇을 할지"를 단일 세션 사용자에게 알려 주는 일이에요. 지금은 READY 뒤 답에 다음 카드(`next`)만 있고, 리더가 없으면 리뷰가 시작되지 않는다는 말이 없어서 카드는 `review`에서 조용히 서 있어요. 이 SPEC은 제출 답과 에이전트 흐름 문서가 그 사실과 길(리더 한 창, 리뷰어 레인 한 창)을 말하게 하고, 누가 언제 어떻게 리더를 추가하는지는 사용자가 정할 결정 항목(Decisions D-1~D-4)으로 둬요. 근거: 사용자 지시(결정 로그 220)와 카드 기준. 읽는 사람은 단일 세션을 쓰는 사용자예요.

## Interview

- Q1: 리더 없는 세션의 리뷰는 어떻게 하나요? → A: 사용자 지시 "리더없는 세션은 리더가 추가해서 사용"에 따라 moai가 리뷰 세션을 띄우지 않고 리더를 추가해요(결정 로그 220, rev 1의 승인은 거둬졌어요).
- Q2: 리더를 누가 언제 어떻게 추가하나요? → A: 아직 답이 없어요. Decisions D-1~D-4의 기본값(추천)을 사용자가 확인해요.

## Docs

- 리더가 등록돼 있지 않은 프로젝트에서 `moai card submit`을 하면 답에 `review` 항목이 더해져요: `state: "needs_leader"`, 그리고 사람이 다른 터미널에서 칠 두 줄(`moai cc -l`로 리더, `moai cc -a`로 작성자가 아닌 리뷰어 레인)과 한 줄 설명. moai는 창을 열거나 프로세스를 띄우지 않아요. 리더가 등록돼 있으면 `review` 항목이 없고 답은 오늘과 같아요.
- 단일 세션은 그 항목을 사용자의 언어로 옮겨 알려 주고, 한 번만 "리더를 추가할까요?"를 물어요. 사용자가 고른 뒤 리더가 `card auditor-candidates`로 리뷰어를 배정하고, 리뷰어가 자기 세션 id로 `moai card verdict`를 기록해요.
- 예: `moai card submit <카드> --generation 1` → `"review":{"state":"needs_leader","leader":"moai cc -l","reviewer_lane":"moai cc -a"}`.
- 읽은 자료: `src/card/submit.rs`(제출 답), `src/lane_registry.rs`(`session_entries`, 리더 등록), `src/card/auditor_candidates.rs`와 `.moai/specs/SPEC-20261209-auditor-auto-assign/spec.md`(리뷰어 후보 규칙), `skills/moai/workflows/agent.md` 8번(리더 없음 문장), `CLAUDE.md` Flow 9("리더가 없으면 흐름은 제출에서 끝나요"), 리뷰 방식 연구 `~/.moai/reports/moai-adk/2026-12-10-review-method-research.md`.

## Non-goals

- moai가 `claude -p`나 다른 세션을 띄우는 일은 하지 않아요(rev 1의 설계는 철회됐어요, 결정 로그 220).
- 창·탭을 여는 일(터미널 앱, tmux, Orca 등 호스트별 방식)은 하지 않아요. 제품은 어떤 터미널 앱에도 의존하지 않아요.
- 리더·레인 모드의 리뷰 배정, `card assign`, 자동 배정, `card verdict`, `card land`의 규칙은 바꾸지 않아요.
- 리뷰어 지시문에서 저자의 서술을 빼는 일(권고 R1)은 리더의 감사 지시 양식이 하는 일이라 이 SPEC 밖이에요.
- 단일 세션의 랜딩과 릴리스는 이 SPEC 밖이에요.

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card submit` records a READY head and no leader is registered for the project, the answer shall carry a `review` object with `state` `needs_leader`. · failure: none — a registry that cannot be read is treated as no leader and the object carries `registry` with the reason.
- REQ-2: The `review` object shall name the command that starts a leader and the command that starts a reviewer lane, each as one line the person types in another terminal.
- REQ-3: When a leader is registered, the `card submit` answer shall carry no `review` object. · failure: none — the answer is the one of today.
- REQ-4: The command shall start no process, open no window and write nothing beyond what `card submit` writes today.
- REQ-5: The agent workflow text shall tell a session that gets `needs_leader` to relay it in the user's language and ask once whether to add a leader, and to take the next card as before.
- REQ-6: The `review` object shall state that the reviewer must be a session that never held the card and that the leader assigns it.
- REQ-7: The help of `card submit` shall describe the `review` object and its two lines.

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-4): in a fixture project with no leader entry, `card submit` answers `review.state` `needs_leader` with both command lines, and the process list and the ledger event count show nothing started or written beyond today's writes · verify: `cargo test --offline --locked --test card card_submit_cli`
- AC-2 (REQ-3): with a live leader entry in the registry, the same submit answers without a `review` object and the rest of the answer equals today's · verify: `cargo test --offline --locked --test card card_submit_cli`
- AC-3 (REQ-1): an unreadable registry gives `needs_leader` with `registry` naming the reason, and the submit still succeeds · verify: `cargo test --offline --locked --test card card_submit_cli`
- AC-4 (REQ-5): the agent workflow text carries the relay-and-ask-once rule and its byte budget test still passes · verify: `cargo test --offline --locked --test lane_limit_resume_cli`
- AC-5 (REQ-6, REQ-7): the help names the object, the two lines and the never-held rule, and the help fixture matches · verify: `cargo test --offline --locked --test help_golden`

## Scope

- write: `.moai/specs/SPEC-20261211-single-session-review/spec.md`
- write: `src/card/submit.rs`, `src/card/review_hint.rs`, `src/card/mod.rs`
- write: `src/help.rs`, `tests/fixtures/help/*.txt` (shared files, through `card line-lease`)
- write: `tests/card/card_submit_cli.rs`, `skills/moai/workflows/agent.md`
- write: `skills/moai/references/source-manifest.json` (shared file, through `card line-lease`)
- read-only: `src/lane_registry.rs`, `src/card/auditor_candidates.rs`
- forbidden: `src/headless_run.rs`, `src/hook*`, `src/hook_guards*`, user settings under the home folder and any HOME state

## Plan

1. 승인 뒤 RED: AC-1~AC-3을 `tests/card/card_submit_cli.rs`에 둬요(리더 항목 없음, 있음, 레지스트리 읽기 실패).
2. `src/card/review_hint.rs`: 리더 등록 판정(레지스트리의 `mode` `leader`이고 임대가 살아 있음, `session-register --show`와 같은 규칙)과 `review` 객체를 만드는 함수 하나를 둬요. `submit.rs`가 답을 만들 때 그 함수를 불러요.
3. `skills/moai/workflows/agent.md`에 단일 세션 규칙 한 줄을 더하고 글자 수 제한 테스트와 소스 manifest sha256을 맞춰요.
4. 도움말과 도움말 픽스처를 `card line-lease`로 짧게 써요.
5. `moai check affected --card`, READY.

## Risks

- 레지스트리에서 리더 항목이 임대 만료로 "없음"으로 읽히면 리더가 실제로 살아 있어도 안내가 나와요(이번 세션에서도 `session-register --show`가 `free`를 답했어요). 안내는 한 줄이고 아무것도 시작하지 않아서 해가 없고, 문구가 "이미 리더가 있으면 그 창에 알려요"를 함께 말해요.
- 사용자가 안내를 받고도 리더를 추가하지 않으면 카드는 `review`에 서 있어요. 오늘과 같은 상태이고, `card list --state review`가 그 카드를 보여 줘요.
- `skills/moai/workflows/agent.md`는 글자 수 제한이 있어서 한 줄만 더할 수 있어요. 넘으면 기존 문장을 줄여요.
- 리뷰어 레인이 하나도 없으면 리더의 자동 배정이 후보 없음(`audit_unassigned`)을 답해요. 안내가 "작성자가 아닌 레인이 하나 더 필요하다"고 말하는 이유예요.

## Decisions

사용자가 정할 항목이에요. 기본값(추천)으로 두었어요.

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 누가 리더를 띄우나: 사람이 다른 터미널에서 `moai cc -l`을 쳐요. moai는 명령 줄만 알려 주고 아무것도 띄우지 않아요. (대안: moai가 터미널 창을 열어 줘요 — 터미널 앱마다 달라서 제품이 가정할 수 없고 권한·프로세스를 다뤄요.) | 기존 리더 시작 경로를 그대로 쓰라는 사용자 지시, 제품은 터미널 앱에 의존하지 않는다는 규칙 | 답의 `review` 항목을 지워요 |
| D-2 | 언제 알리나: 리더 없이 처음 READY를 낼 때 제출 답에 넣고, 같은 세션의 다음 READY에는 한 줄(`state`)만 반복해요. (대안: 세션 시작 때, 또는 매번 전체 안내.) | 리뷰가 필요해지는 시점이 제출이에요. 시작 때는 아직 리뷰할 것이 없어요 | 반복 규칙만 바꿔요 |
| D-3 | 사용자에게 묻나: 세션이 한 번 물어요("리더를 추가할까요?"). 답 없이 시작하는 일은 없어요. 묻는 주체는 moai가 아니라 세션이에요. | 새 창은 사용자의 자리와 비용을 쓰는 일이에요 | 질문 문장을 지워요 |
| D-4 | 리뷰어: 리더 외에 작성자가 아닌 레인 하나가 더 필요해요(`moai cc -a`). 작성자·리뷰어·랜딩 세션이 서로 다르다는 규칙 그대로예요. (대안: 리더가 직접 리뷰 — 리더는 판정을 쓰지 않는다는 규칙에 어긋나요.) | CLAUDE.md Flow 6, 리더 규칙 | 안내에서 두 번째 줄을 빼요 |
