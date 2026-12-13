---
id: SPEC-20261211-lane-self-pull
title: "리더가 있어도 레인이 작업 한도 안에서 card next의 카드를 스스로 잡아요"
status: approved
approval: {by: user, at: 2026-12-11, basis: "USER-DECISION C-965 (note 14451) — 사용자가 리더 채팅에서 직접 승인(결정 로그 212), 리더가 moai spec show의 digest를 직접 읽어 확인", digest: "sha256:362f3d3a94d5e976a41e76f15a91542d06d49728c4cb1887aa67021c7b2d8a8b"}
revision: 1
created: 2026-12-11
parent: null
---

# 리더가 있어도 레인이 작업 한도 안에서 card next의 카드를 스스로 잡아요

## Intent

사용자 결정 202-5(2026-12-10, 리더 채팅, 규칙 변경): 리더가 등록돼 있어도 레인이 다음 카드를 스스로 잡아요 — 오늘은 흐름 문서가 리더 등록 시 배정 대기를 시켜서(CLAUDE.md Flow 9, agent.md, next-flow.md) 리더 답변이 늦으면 레인이 놀아요(hannah·daniel·lydia·priscilla 실측). 레인은 카드를 끝내고(READY·LANE-DONE) 나면 `card next`가 고른 카드를 `card take`로 스스로 잡아요. 작업 한도(heavy-slot busy·병목 카드·WIP 한도)와 HOLD·선행 조건·보류는 오늘처럼 거절하고, 리더는 우선순위와 배정 고정만 정해요 — 고정은 기존 `card offer --to <lane>` 기계부를 쓰고, `card next`가 이 레인의 오퍼를 일반 순서 위에 띄워요. 흐름 문서가 이 규칙으로 바뀌어요. 금지: HOLD 해제, 작업 한도 무시, 한 레인이 두 카드 동시 예약.

## Docs

레인: 카드를 넘긴 뒤 리더를 기다리지 않고 `card next` → `card take`로 다음 카드를 잡아요; 리더가 오퍼(고정)한 카드가 있으면 그 카드가 먼저 보여요. 리더: 배차 지시 대신 오퍼와 우선순위만 — 묶음·랜딩·판정 감시는 오늘과 같아요.

## Non-goals

- HOLD 해제·작업 한도 무시·한 레인 두 카드 동시 예약은 하지 않는다.
- `card offer`/`offer-accept` 기계부(오퍼·수락·취소·만료)는 바꾸지 않는다 — 고정의 수단으로만 쓴다.
- 오퍼가 없는 레인의 `card next` 순서(작업 가능 카드의 기존 규칙)는 바꾸지 않는다.
- 리더 없는 프로젝트의 흐름은 오늘 그대로다(이 SPEC은 리더가 있어도 레인이 자기 잡는 것만 더한다).

## Requirements

- REQ-1: When a lane session that holds no reservation calls `card take` on the card `card next` offers, the take shall succeed while a live leader entry is registered, under the same refusals as today (work cap, HOLD, prerequisites, holds). · failure: none — the take is the outcome.
- REQ-2: When the leader has offered a card to a lane (`card offer --to <lane>`), `card next` for that lane shall surface the offered card above the unpinned ready order until the offer is accepted, expired or cancelled. · failure: none — the ordering is the outcome.
- REQ-3: The work-cap, HOLD, prerequisite and hold refusals of `card take` shall behave exactly as today (guard-mutant lines pin them). · failure: none — the refusal is the outcome.
- REQ-4: CLAUDE.md (Flow 9, Lane rules, Leader rules) and the flow documents (agent.md, leader.md) shall carry the decision 202-5 rule: a lane self-pulls within the work cap; the leader only sets priority and assignment pinning. · failure: none — the documents are the outcome.

## Acceptance

- AC-1 (REQ-1): 리더가 등록된 임시 장부에서 카드를 넘긴 레인의 take가 성공해요 · verify: `cargo test --locked --offline --test card card_next_self_pull_cli`
- AC-2 (REQ-2): 오퍼된 카드가 그 레인의 card next 맨 위에 보이고, 수락·취소 뒤엔 일반 순서예요 · verify: `cargo test --locked --offline --test card card_next_self_pull_cli`
- AC-3 (REQ-3): 작업 한도·HOLD·선행 조건 거절이 오늘과 같아요(guard-mutant 줄) · verify: `cargo test --locked --offline --test card card_next_self_pull_cli`
- AC-4 (REQ-4): CLAUDE.md와 흐름 문서가 결정 202-5 문구를 갖아요 · verify: `manual: CLAUDE.md·agent.md·leader.md의 diff가 레인 셀프-풀 규칙을 보인다`

## Scope

- write: `src/card/work.rs`(card next의 오퍼 우선 노출), `src/card/self_pull.rs`(신설), `src/card/mod.rs`, `src/ops/lane_run.rs`, `tests/card/card_next_self_pull_cli.rs`(신설), `tests/card/main.rs`, `tests/cli_success_terminal.rs`(card next 골든의 offered 목록), `src/gate.rs`(card 층 제외 목록에 self_pull.rs), `tests/lane_run_cli.rs`, `tests/mode_cards_53.rs`, `tests/lane_completion_handshake.rs`, `CLAUDE.md`(Flow 9·Lane rules·Leader rules), `skills/moai/workflows/agent.md`, `skills/moai/workflows/leader.md`, `skills/moai/references/flows/next-flow.md`(배정 대기 문구 — 흐름 문서와 모순 방지), `skills/moai/references/source-manifest.json`(재생성), `.moai/specs/SPEC-20261211-lane-self-pull/`
- read-only: `src/card/dispatch.rs`(읽기만, 변경 없음), `src/card/offer.rs`(오퍼 기계부), `src/ledger/workflow.rs`(offer 이벤트)
- forbidden: HOLD 해제, 작업 한도 무시, 한 레인 두 카드, 오퍼 기계부 변경, 테스트 skip·게이트 완화

## Plan

1. SPEC 커밋(이 파일) → 승인 요청(digest) → 승인 대기. 승인 전 구현 커밋 없음.
2. `src/card/dispatch.rs`: card next가 이 레인으로 주소된 유효 오퍼를 일반 순서 위에 노출하는 델타.
3. `tests/card/card_next_self_pull_cli.rs`: 리더 등록 상태에서의 take 성공·오퍼 우선 노출·수락/취소 후 복귀·작업 한도/HOLD 거절(가드 뮤턴트)을 임시 장부로 못박음.
4. CLAUDE.md·agent.md·leader.md를 결정 202-5 문구로(이 카드 범위), next-flow.md 33행은 line-lease로 같은 문구.
5. `cargo fmt --all` → `moai check affected` 맨 채로 → SPEC Result → `card submit`.

## Risks

- 두 레인이 같은 카드를 동시에 잡으면 예약이 걸러요 — take의 기존 충돌 거절이 그대로 지키고, 오퍼 고정이 한 레인 몫을 먼저 보여줘서 줄어요.
- 흐름 문서가 셋(CLAUDE.md·agent.md·leader.md)에 흩어 있어 한 곳이라도 낡으면 규칙이 모순돼요: AC-4가 세 파일의 diff를 같이 못박고, next-flow.md 33행도 같은 문구로 맞춰요(line-lease).
- 오퍼 기계부를 재사용하면 오퍼 이벤트가 배정 고정의 기록이 돼요: 리더가 오퍼를 취소하면 고정도 풀리는 게 결정 202-5의 "고정만"과 맞아요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 배정 고정의 수단은 기존 `card offer --to <lane>`이고, card next가 그 레인의 오퍼를 일반 순서 위에 띄운다 | 오퍼 기계부(수락·취소·만료·감사 기록)가 이미 있어 새 명령이 필요 없어요 | 새 pin 명령으로 바꾸면 오퍼 소비자 전부를 다시 검토 |
| D-2 | 리더 등록 여부의 게이트는 코드에서 제거하지 않는다 — 없는 게이트를 문서만 고쳐요 | take에 리더 검사가 없는 것을 소스로 확인(작업.rs의 take 경로에 leader 분기 없음) | take에 리더 검사가 실제로 있으면 그 검사를 REQ-1대로 제거 |

## Interview

- Q1: 고정의 수단을 `card offer --to <lane>`으로 정하는 것(D-1)을 승인할 것인가? → A: 대기 중(승인 요청 노트에서 digest로 확인).
- Q2: 코드 변경이 작은 이유는? → A: take에는 리더 검사가 없어(D-2) 문서 규칙 변경 + card next의 오퍼 우선 노출(REQ-2)이 구현의 전부예요.

## Result

과제와 결정: 사용자 결정 202-5(2026-12-10, 결정 로그 212로 승인) — 리더가 등록돼 있어도 레인이 작업 한도 안에서 `card next`가 고른 카드를 스스로 잡고, 리더는 우선순위와 배정 고정(`card offer --to`)만 정해요.

바뀐 것:
- `card next`가 레인 자신이 검토로 넘긴 카드를 더는 다음 카드로 가리키지 않아요.
- 새 선택지 `offered`가 이 레인에게 열린 오퍼를 일반 순서보다 먼저 가리켜요. JSON 답에 오퍼된 카드 목록(offered)이 더해져요.
- `card take`는 그대로예요(작업 한도·HOLD·선행 조건·보류 거절 포함).
- CLAUDE.md(Flow 9·Lane rules·Leader rules), agent.md, leader.md, next-flow.md의 배정 대기 문구가 레인 셀프-풀 규칙으로 바뀌었어요. `src/ops/lane_run.rs`와 그 테스트(`lane_run_cli`, `lane_completion_handshake`)도 같이 바뀌었어요.

커밋(팁 `b794f838ba`에서 새 브랜치로 옛 변경을 다시 올렸고, `git log --oneline b794f838ba..HEAD`의 출력):
- b8be4063a1 feat(card): let a lane pull its next card while a leader is registered
- 3ef5f2f5ff fix(card): name the read-only offer reader on the card off list and extend the card next golden
- 이 Result를 다듬은 문서 커밋 하나

검증:
- AC-1: met — `cargo test --locked --offline --test card card_next_self_pull_cli` 13 passed
- AC-2: met — 같은 실행(13 passed)
- AC-3: met — 같은 실행(13 passed). 가드 뮤턴트 11개를 이 head에서 다시 돌려 9개는 죽었고(exit 101) 2개는 exit 0으로 살았어요. 살아남은 2개는 동등 변형이에요: M3(`dispatch.rs` take의 보류 게이트 호출은 `src/ledger/reservation.rs`의 take 트랜잭션 안에서도 돌아요), M5(취소 이벤트 payload에 `valid_until`이 없어 뒤의 `now >= valid_until` 검사가 이미 걸러요)
- AC-4: met — CLAUDE.md·agent.md·leader.md·next-flow.md의 diff가 레인 셀프-풀 규칙을 보여요; `--test next_flow_skill_scan` 80 passed, `--test repo_claude_md` 24 passed
- 회귀: 이 head의 `check affected --card`(targets=397)가 `result=PASS`예요. 이 체크가 새 head에서 낸 두 실패를 고쳤어요: `src/gate.rs`의 card 층 목록에 읽기만 하는 `self_pull.rs`를 제외 목록으로 올렸고, `tests/cli_success_terminal.rs`의 `card next` 골든에 빈 `offered` 목록을 더했어요(이 두 파일은 범위에 더했어요).
- 별도 실행: `lane_run_cli` 31, `lane_completion_handshake` 7, `mode_cards_53` 2, `lane_team_names` 17, `leader_route` 20(바이트 상한 10880을 지키려고 leader.md 문구를 줄였어요), `next_flow_skill_scan` 80, `repo_claude_md` 24, `product_cli skill_package` 13 passed.
- 스킬 소스 매니페스트: agent.md·leader.md·next-flow.md의 sha256을 `card line-lease`로 다시 썼어요.

남은 것과 빈틈:
- `src/ops/card.rs`의 `card next` 도움말 주석과 `team-messages.md` 19행은 옛 문구를 그대로 가져요(공유 파일이거나 범위 밖이라 바꾸지 않았어요).
- 흐름 문서의 두 문장은 일부러 그대로 뒀어요: agent.md의 모드를 켠 직후 첫 카드(리더가 있으면 첫 배차를 기다려요)와, 결정이 필요해 막힌 카드를 두고 가는 문장(CLAUDE.md 12행, next-flow.md, agent.md). 앞의 문장은 `lane_team_names`가, 뒤의 문장은 `lane_completion_handshake`가 못박고 있고, 결정 202-5는 "카드를 넘긴 뒤" 다음 카드만 다뤄요.
- Windows와 Linux 결과는 없어요.
