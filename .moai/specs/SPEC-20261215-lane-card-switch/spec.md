---
id: SPEC-20261215-lane-card-switch
title: "기다리는 카드는 체크포인트로 두고 레인은 다음 카드를 맡아요. 무거운 일만 부하로 막아요"
status: approved
revision: 1
created: 2026-12-15
branch: spec/lane-status-line-20261215
approval: {by: user, at: 2026-12-15, basis: "사용자 선택(리더 채팅 질문 'SPEC 승인' → '둘 다 승인 (권장)', 2026-12-15 03:39 KST; 리더 USER-DECISION 노트 15324, 결정 로그 668행)", digest: "sha256:ea3385602ae55c35210384405c3878c19abae96fbc31e23c7e555b5c80df7397"}
---

# 적은 레인으로 카드를 번갈아 맡기: 배차 정책과 체크포인트

## Intent

레인 수는 늘리지 않아요. A 카드가 리뷰, CI, 통합을 기다리면 레인의 실행 슬롯만 비우고 B 카드를 맡아요. A 에 수정 요청이 오면 B 의 안전한 경계에서 A 로 돌아가요(노트 15320). 통합은 지금처럼 리더 한 곳이 직렬로 해요.

NeXT `7c91c15ad0` 에서 읽은 지금의 막힘이에요(노트 15319).

- `skills/moai/workflows/leader.md` 21행: 병목 카드가 열려 있거나 `heavy-slot-status` 가 `busy` 면 일의 무게를 가리지 않고 새 배차를 하지 않아요.
- `skills/moai/references/flows/next-flow.md` 22행의 Work cap 과 `CLAUDE.md` 의 Lane rules 도 같아요.
- `src/card/orchestrate.rs` 31행: `HOLDING` 에 `held_for_review` 가 있어서, 리뷰를 기다리기만 하는 레인도 `busy` 예요.

## 상태 전이와 보존 경계

| 순간 | A 카드 | 레인 | 다음 |
| --- | --- | --- | --- |
| 작업 중 | `active`, 예약 `held` | 실행 슬롯 A | 체크포인트 저장, 제출 |
| 제출 | `review`, 예약 `held_for_review` | 슬롯 비움 | B 배차, ACK 는 B 의 새 예약 |
| B 작업 중 A 수정 요청 | `review`, FAIL 판정 | 슬롯 B | A 를 재개 큐에 올려요. B 는 멈추지 않아요 |
| B 의 안전한 경계 | `review` | B 를 커밋하거나 제출 | A 를 `card reopen`, 장부·Git·세대·범위 확인 |
| A PASS 또는 랜딩 | `review` 또는 `done` | 슬롯 B | A 로 돌아가지 않아요 |

바뀌지 않는 것이에요.

- A 의 예약, 리뷰 후보(head), 잠금, 워크트리, 브랜치는 그대로예요. 레인의 실행 슬롯과 카드 소유권은 별개예요.
- `/clear` 는 중지나 소유권 해제가 아니에요.
- 워크트리 삭제, 강제 회수, 작업 중인 B 의 강제 중지는 없어요.

**안전한 경계**는 다음을 모두 만족하는 때예요. 작업 트리에 커밋하지 않은 것이 없고, 저장하지 않은 입력과 살아 있는 실행(검사, `ci-check`, 백그라운드 명령)이 없고, 마지막 체크포인트가 지금 head 와 같아요.

**초기화 상태**: 새 카드로 갈 때도, 이전 카드로 돌아갈 때도 같아요. 입력이 접수된 것과 초기화에 성공한 것은 따로 판정해요.

| 상태 | 들어오는 조건 | 다음 |
| --- | --- | --- |
| 경계 확인 | 체크포인트를 다시 읽고 안전한 경계를 통과 | 자동 또는 수동 |
| 자동 초기화 중 | 호스트가 입력과 세션 전환을 확인할 수 있음 | `/clear` 한 번, 새 세션 ID나 초기화 이벤트와 준비 상태 확인 |
| 수동 초기화 대기 | 지원 안 됨, 확인 불가, 시간 초과 | 안내 한 번, 확인 전에는 전송과 배차 없음 |
| 재연결 | 초기화 확인 | 레인 등록, 카드 세대 재연결, 배차 1회와 ACK |

실행 중인 프로세스, 제출하지 않은 입력, 저장하지 않은 변경, 확인할 수 없는 체크포인트가 있으면 건드리지 않아요.

## Docs

- 레인은 제출한 뒤 `LANE-CHECKPOINT <card> head=<40hex>` 노트를 남기고, 리더는 그 레인에 다음 카드를 줄 수 있어요.
- 수정 요청이 오면 `moai card status` 가 재개 대기를 보여 줘요. 돌아갈 때 head 나 기준이 바뀌었으면 다시 검증해요.
- 가벼운 일(리뷰, 조인 해소 리뷰, 문서)은 부하와 관계없이 배차하고, 무거운 빌드가 있는 구현은 부하가 150% 아래일 때 배차해요.
- 카드를 바꾸기 전에는 체크포인트를 다시 읽고 안전한 경계를 확인해요. 호스트가 확인해 줄 수 있으면 `/clear` 를 한 번 보내고, 아니면 “해당 레인에서 /clear로 초기화한 뒤 알려주세요”를 한 번 안내하고 기다려요.

## Interview

- none: 노트 15319, 15320, 15322와 사용자 선택 "가벼운 일만 배차"(결정 로그 2026-12-15 03:32 KST). 사용자에게 직접 묻지 않았고 고를 것은 Decisions 에 있어요.

## Non-goals

- 레인 수 늘리기, 통합 병렬화, 자동 승인, 강제 release.
- 고정 시간 대기나 회색 자동 추천만으로 초기화 성공을 판정하는 일. 지금 운영 중인 세션을 초기화하는 일.
- 제품 코드가 Orca 에 의존하는 일. 호스트 입력은 리더 절차와 어댑터 문서에만 둬요(결정 142).
- 리더가 있는 동안 레인이 스스로 다음 카드를 잡는 일.
- `CLAUDE.local.md` 의 유휴 레인 규칙.
- 새 릴리스 4.2651.1 에 끼우는 일.

## Requirements

- REQ-1: When a lane submits a card, it shall record a checkpoint note with card, SPEC, generation, worktree, branch, base, head, what was written, the next action, the passed head with its check log, the running processes and the wait reason.
- REQ-2 (REQ-1): IF a checkpoint cannot be read back with the head of the worktree, THEN the lane shall keep its window and card as they are and say why.
- REQ-3: While a lane holds no `held` reservation of an `active` card and has no live run, `moai card orchestrate plan` shall count it as free even with a `held_for_review` reservation, and offer it no card whose write scope overlaps a card of that lane in `review`. · failure: none — a lane or a scope that cannot be read is not offered
- REQ-4: When the plan lists a dispatch, it shall mark it `light` only for an audit request or a card whose given write scope names no path under `src/`, `tests/`, `build.rs` or `Cargo.*`, and `heavy` otherwise. · failure: none — a card with no scope is heavy
- REQ-5: While the machine load is at or above the line the heavy slots use or a bottleneck card is open, the plan shall list no `heavy` dispatch and keep listing `light` ones, with the WIP limit applying to both. · failure: none — an unreadable load counts as above the line
- REQ-6: When a verdict FAIL or a repair request arrives for a checkpointed card, the plan shall put it in the lane's resume queue before any new dispatch, and drop it once it has a PASS or has landed. · failure: none — a queue that cannot be read offers no new card
- REQ-7: When a lane returns to a checkpointed card at a safe boundary, it shall check the ledger, head, base, generation and write scope before it writes, and verify the change again if the head or the base differs. · failure: none — a check that cannot run stops the return
- REQ-8: When a lane moves to another card at a safe boundary and the host can confirm both the input and the session change, the leader shall send `/clear` to that exact lane once. · failure: none — a host that cannot confirm takes the manual path
- REQ-9: When a new host session id or a reset event and a ready lane are observed after that `/clear`, the leader shall re-register the lane, reconnect the preserved card generation and then dispatch once and wait for one acknowledgement. · failure: none — without both observations nothing is dispatched
- REQ-10: While the reset cannot be done or confirmed automatically, or it times out, the leader shall mark the lane as waiting for a manual reset, ask once, and send no `/clear` and no card until it is confirmed. · failure: none — other lanes and independent work go on
- REQ-11: The `leader` and `agent` workflow texts, `flows/next-flow`, the Work cap sentence of `CLAUDE.md` and the Orca adapter text shall state REQ-3 to REQ-10 and keep that a lane takes no card on its own while a leader is registered.
- REQ-12: The landing batch shall hold no heavy slot while it only waits for the remote gate.

## Acceptance

- AC-1 (REQ-1, REQ-2): 체크포인트 노트에 필수 항목이 모두 있고, head 가 다르면 카드와 창이 그대로예요.
  verify: `cargo test --locked --offline --test card_switch_cli checkpoint`
- AC-2 (REQ-3): 리뷰 중인 카드만 가진 레인은 비어 있고, 겹치는 범위의 카드는 제안되지 않아요.
  verify: `cargo test --locked --offline --test card_switch_cli free_lane`
- AC-3 (REQ-4, REQ-5): 부하가 선 이상이면 `heavy` 배차가 없고 `light` 배차와 감사 요청은 남아요.
  verify: `cargo test --locked --offline --test card_switch_cli load`
- AC-4 (REQ-6, REQ-7): A 제출, B 시작, A 반려, A 복귀를 픽스처로 돌려요. 배차가 중복되지 않고, 늦은 알림, 동시 완료, 세션 재시작, 미저장 변경, 범위 충돌, 부하 한도도 확인해요.
  verify: `cargo test --locked --offline --test card_switch_cli resume`
- AC-5 (REQ-8, REQ-9, REQ-10): 대역 호스트로 자동, 수동, 시간 초과, 같은 카드 재시도, 재등록을 돌려요. `/clear` 는 한 번만 가고, 확인 전에는 배차가 없고, 안내는 한 번이에요. 고정 시간 대기만으로는 성공이 되지 않아요.
  verify: `cargo test --locked --offline --test card_switch_cli reset`
- AC-6 (REQ-11): 문서 인용 테스트가 통과해요.
  verify: `cargo test --locked --offline --test skill_text_citations`
- AC-7 (REQ-12): 게이트를 기다리는 동안 힙 슬롯 보유자가 없고, 로컬 폴백 검사는 슬롯 안에서 돌아요.
  verify: `cargo test --locked --offline --test card_switch_cli gate_slot`

## 격리 파일럿 (리더 1, 작업 레인 2)

자동 테스트가 통과한 뒤에 해요. 새 레인은 만들지 않고, 임시 프로젝트와 임시 HOME 에서 돌려요. 설치된 사용자 상태는 쓰지 않아요.

1. 레인 1 이 A 를 제출하고 B 를 시작해요. A 를 반려해서 B 의 안전한 경계에서 한 번만 A 로 돌아오는지 봐요.
2. 동시 완료, 늦게 온 알림, 세션 재시작, 커밋하지 않은 변경, 파일 범위 충돌, 부하 한도를 각각 한 번씩 만들어요.
3. 초기화 분기를 A, B, A 흐름에 넣어요: 자동, 수동, 시간 초과, 같은 카드 재시도, 재등록.
4. 대기 시간(제출부터 다음 카드 ACK 까지)과 사람이 끼어든 횟수를 지금 흐름과 비교해요. 수치는 장부 시각에서 읽어요.

결과는 카드 노트에 적고, 나빠지면 켜지 않아요.

## Scope

- write: `src/card`
- write: `src/heavy_slot.rs`
- write: `tests/card_switch_cli.rs`
- write: `tests/fixtures`
- write: `skills/moai/workflows/leader.md`
- write: `skills/moai/workflows/agent.md`
- write: `skills/moai/references/flows/next-flow.md`
- write: `skills/moai/references/adapters/orca.md`
- write: `src/lane_reset.rs`
- write: `src/lane_registry.rs`
- write: `CLAUDE.md`

## Plan

1. 체크포인트 노트의 형식과 읽기(REQ-1, 2, 7).
2. `orchestrate plan` 의 빈 레인, `light`/`heavy`, 재개 큐(REQ-3~6).
3. 랜딩 게이트 대기 중 슬롯 반납(REQ-12).
4. 초기화 확인과 수동 대기 기록(REQ-8~10). 기존 `lane-safe-to-reset` 판정을 다시 써요.
5. 스킬, 어댑터, `CLAUDE.md` 문구(REQ-11), 그다음 파일럿.

## Decisions

- D-1 `CLAUDE.md`: Work cap 문장을 REQ-5 에 맞춰 고쳐요 (기본값). 안 고치면 상위 규칙이 새 배차를 계속 막아요. `clears the lane only when the card is done or released` 문장도 체크포인트 조건에 맞춰 함께 고칠지 정해요. 기본값은 체크포인트를 남기고 안전한 경계를 통과한 레인도 비울 수 있게 함께 고치는 거예요(노트 15322).
- D-2 가벼운 일의 기준: REQ-4 의 경로 규칙 (기본값). 다른 안은 카드에 무게를 적는 필드인데 장부 스키마가 바뀌어요.
- D-3 체크포인트 저장 위치: 카드 노트 (기본값). 새 테이블을 만들지 않아요.
- D-4 부하 선: 지금 `auto` 슬롯이 쓰는 150% 를 그대로 써요 (기본값). 코드의 값은 구현 첫 단계에서 확인해요. 이 초안에서는 확인하지 않았어요.
- D-5 원격 대기 중 슬롯: 놓아요 (기본값). 다른 안은 잡은 채 `waiting_remote` 표시만.

## Risks

- tier 2 예요(`skills/**`, `src/card/**`, `CLAUDE.md`, 랜딩 게이트).
- 한 레인이 A 수정과 B 를 함께 가지면 늦어질 수 있어요. WIP 상한과 "수정 요청 먼저" 규칙이 막아요.
- `light` 판정은 쓰기 범위가 실제와 다르면 틀려요. 모르면 `heavy` 예요.
- `SPEC-20261215-lane-status-line` 과 `src/card` 를 함께 바꿔요. 상태 표시를 먼저 랜딩해요.

## Result

아직 구현하지 않았어요.
