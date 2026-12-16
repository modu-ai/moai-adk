---
id: SPEC-20261215-lane-status-line
title: "레인마다 한 줄로 단계와 근거를 보여 줘요"
status: approved
revision: 1
created: 2026-12-15
branch: spec/lane-status-line-20261215
approval: {by: user, at: 2026-12-15, basis: "사용자 선택(리더 채팅 질문 'SPEC 승인' → '둘 다 승인 (권장)', 2026-12-15 03:39 KST; 리더 USER-DECISION 노트 15324, 결정 로그 668행)", digest: "sha256:2f1d4a53e547cad435ee38169bceed235628403644061be1a9d3d5f4dc8da1e4"}
---

# 레인마다 한 줄로 단계와 근거를 보여 줘요

## Intent

대기 프롬프트만 보이면 레인이 멈춘 것처럼 보여요. 2026-12-15 03시대 전수조사에서 land-queue 는 46분째 로컬 nextest 를 돌리고 있었는데 `heavy-slot-status` 는 `held_secs` 와 `stalled` 만 보여 줘서 멈춤과 구별되지 않았어요(카드 C-1103, `docs/later.md` 2026-12-15 줄). 이 SPEC 은 읽기 전용 상태 한 줄을 정해요. 배차 정책과 카드 전환은 `SPEC-20261215-lane-card-switch` 가 맡아요. 요구사항이 12개를 넘어서 둘로 나눴어요.

NeXT `7c91c15ad0` 에서 읽은 근거예요. `src/card/orchestrate.rs` 는 호스트 파일이 없으면 예약과 레인 등록부만 읽고, 돌고 있는 프로세스는 보지 않아요. 랜딩 게이트와 `ci-check` 의 실행 링크는 원장에 남지 않아요(`src/card/land/ci_gate.rs`, `src/card/ci_check.rs`).

## Docs

- `moai card status` 가 레인과 열린 카드마다 한 줄을 찍어요. 예: `agent-saul C-1103 실행 · 12분 · 마지막 활동 1분 전 · 다음: 제출`. CI 를 기다리면 실행 링크가 붙어요.
- 단계는 `running`, `local_test`, `ci`, `review_wait`, `merge_wait`, `blocked`, `ended`, `idle`, `not_started`, `done`, `unknown` 이에요. `unknown` 은 증거를 읽지 못했거나 없다는 뜻이고, 멈췄다는 뜻이 아니에요.
- `--watch` 는 단계나 차단 사유가 바뀔 때만 다시 찍어요.
- `moai` CLI 만으로 읽어요. Orca 는 필요 없어요.

## Interview

- none: 카드 C-1103 본문과 수용 기준 4개, 노트 15319가 범위를 정해요. 사용자에게 직접 묻지 않았고 고를 것은 Decisions 에 있어요.

## Non-goals

- 시간 경과만으로 예약을 회수하거나 프로세스를 끝내는 일. `stalled` 는 다시 확인하라는 표시일 뿐이에요.
- 새 카드 상태, 장부의 손 기록, 메시지 전송.
- 배차 정책과 카드 전환(`SPEC-20261215-lane-card-switch`).

## Requirements

- REQ-1: While a lane is registered or a card is in state `active` or `review`, `moai card status` shall print one line with the lane, the card, the stage, the time in that stage, the last measured activity, the wait reason, the next action and the recorded CI run link.
- REQ-2 (REQ-1): IF a source of the line cannot be read, THEN `moai card status` shall give the stage `unknown`, name that source and exit 0.
- REQ-3 (REQ-1): The stage shall be the first that fits of `done`, `blocked`, `ci`, `local_test`, `merge_wait`, `review_wait`, `running`, `ended`, `not_started`, `idle` and `unknown`.
- REQ-4 (REQ-3): While a live process or an open remote run is linked to the card by its run record, heavy-slot record or waiting note, `moai card status` shall show `local_test` or `ci` however long its output has been quiet.
- REQ-5 (REQ-3): The stage `idle` shall be shown only for a registered lane whose reservations and run records were all read, with no `held` reservation of an `active` card and no live run, and `ended` only with the dead-holder proof the WIP limit uses.
- REQ-6 (REQ-4): When `moai card ci-check` or the landing gate starts a remote run, it shall write a run record with card, run id, link, process id, start and last poll in the home state folder and close it when the run ends.
- REQ-7 (REQ-6): IF a run record cannot be written, THEN the check shall print one warning and go on with the same result.
- REQ-8: While `moai card status --watch` runs, it shall print a line only when the stage, the wait reason or the card of a lane changes. · failure: none — a poll that cannot read prints nothing and the next poll reads again
- REQ-9: When the newest `DISPATCH <card>` note of the leader is newer than every reservation of that card, `moai card status` shall show that the dispatch has no acknowledgement. · failure: none — with no such note nothing is added

## Acceptance

- AC-1 (REQ-1, REQ-2, REQ-3): 원장, 등록부, 실행 기록 픽스처로 열한 단계를 하나씩 만들면 각각 그 단계의 한 줄이 나오고, 읽지 못하는 소스는 `unknown` 과 소스 이름을 내요.
  verify: `cargo test --locked --offline --test card card_status_cli::stages`
- AC-2 (REQ-4, REQ-5): 출력이 조용한 살아 있는 프로세스는 `local_test` 예요. 죽음 증명이 다 있으면 `ended`, 하나라도 없으면 `unknown` 이고, 장부 바이트는 그대로예요.
  verify: `cargo test --locked --offline --test card card_status_cli::liveness`
- AC-3 (REQ-6, REQ-7): 대역 GitHub 에서 `ci-check` 와 랜딩 게이트가 실행 기록을 쓰고 닫아요. 기록을 못 써도 검사 결과는 같아요.
  verify: `cargo test --locked --offline --test card card_status_cli::run_records`
- AC-4 (REQ-8, REQ-9): 같은 상태를 두 번 읽으면 `--watch` 는 한 번만 찍고, 단계나 차단 사유가 바뀌면 다시 찍어요. 완료, 미착수, CI 대기 전환과 ACK 없는 배차가 줄에 보여요.
  verify: `cargo test --locked --offline --test card card_status_cli::watch`

## Scope

- write: `src/card`
- write: `src/heavy_slot.rs`
- write: `src/lane_registry.rs`
- write: `src/main.rs`
- write: `src/help.rs`
- write: `tests/card/card_status_cli.rs`
- write: `tests/card/main.rs`
- write: `tests/fixtures`
- write: `docs-site/src/content/docs`

## Plan

1. 실행 기록의 형식과 읽기·쓰기를 만들고 `ci-check`, 랜딩 게이트에 연결해요(REQ-6, 7).
2. 평범한 행을 받는 단계 판정 함수와 `card status` 를 만들어요(REQ-1~5, 9).
3. `--watch` 를 붙이고 문서를 써요(REQ-8).

## Decisions

- D-1 명령: 새 하위 명령 `card status` (기본값). 다른 안은 `orchestrate plan` 의 `lanes[]` 에만 넣기인데, `plan` 은 시계에 기대지 않아 같은 상태면 바이트가 같다는 계약이 있어 경과 시간을 넣기 어려워요.
- D-2 호스트 세션 파일(`SPEC-20261214-lane-evict-detect` 의 `host_session`)은 읽을 수 있을 때만 근거에 더해요 (기본값).

## Risks

- tier 2 예요(랜딩 게이트와 `src/card/**`).
- C-1077 이 `.moai/specs` 를 잡고 있어요. 새 폴더라 겹치는 파일은 없어요.

## Result

SYNC(moai-docs)가 2026-12-16에 채웠어요. 감사가 다시 확인해요. 근거는 base `7c91c15ad05d` 위 head `44f63584b684`(브랜치 `spec/lane-status-line-20261215`)이에요.

바뀐 것: 새 읽기 전용 명령 `moai card status` — 등록된 레인과 `active`·`review` 카드마다 한 줄(카드·단계·경과·마지막 활동·대기 사유·다음 행동·기록된 CI 실행 링크), `--watch`(`--every <초>`, 기본 10초)는 단계·대기 사유·카드가 바뀔 때만 다시 찍어요. 원격 실행 기록(run record)은 `src/card/run_record.rs`가 쓰고 닫고, `ci-check`·`ci-check-os`·랜딩 게이트가 Writer·Tracked로 연결해요. 단계 판정은 heavy-slot 기록을 살아 있는 실행 근거로 사용해요(출력이 조용해도 `local_test`·`ci`). `src/gate.rs`의 card_floor_walk OFF 목록에 두 줄을 더했어요(`run_record.rs`, `status.rs`; 리더 결정 노트 15421). 문서는 docs-site `workflow/cards.md`와 ko·ja·zh 사본에 절 하나씩 더했어요.

- AC-1: met — `cargo test --locked --offline --test card card_status_cli::stages` 4 passed, exit 0(SPEC verify 그대로 실행). 열한 단계 각각의 한 줄과 precedence, 읽지 못한 소스는 `unknown`과 소스 이름, exit 0
- AC-2: met — `card_status_cli::liveness` 2 passed, exit 0(같은 방식). 조용한 살아 있는 슬롯 기록은 `local_test`, 죽음 증명이 다 있어야 `ended`, 하나라도 없으면 `unknown`, 장부 바이트 불변
- AC-3: met — `card_status_cli::run_records` 2 passed, exit 0(같은 방식). 대역 GitHub에서 `ci-check`와 랜딩 게이트가 실행 기록을 쓰고 닫고, 못 쓰면 경고 한 번에 같은 결과
- AC-4: met — `card_status_cli::watch` 3 passed, exit 0(같은 방식). 같은 상태를 두 번 읽으면 한 번만 찍고, 단계·대기 사유·카드가 바뀌면 다시 찍고, ACK 없는 배차를 줄에 보여요

카드 세트 검사: `moai check affected --card 7c91c15ad05d..44f63584b684` result=PASS, 모든 단계 exit 0(diff_check·fmt·ops_rustfmt·ledger·clippy·windows_clippy·site·test, selection=card); 체크 결과 `target/check-affected-44f63584b684/summary.txt`.

랜딩 판정 독립 근거(tier 2 리뷰어용, 리더 결정 노트 15421 요청): run record를 제품 코드에서 읽는 곳은 `src/card/status.rs` 289행이 유일해요. `src/card/ci_check.rs` 1052행·`src/card/ci_check_os.rs` 652행·`src/card/land/ci_gate.rs` 367행은 Writer·Tracked로 기록만 하고, `ci_gate.rs` 726행의 `read_all`은 `#[cfg(test)]`(475행) 안의 테스트예요. 랜딩 판정은 전송 답변에서 나오고 Tracked는 답을 그대로 돌려줘요(`src/card/run_record.rs` 258행에서 `answer` 반환). `status.rs`는 읽기 전용 명령이고 그것을 부르는 게이트는 없어요(`src/ops/card.rs`의 명령 분기만). 보안 리뷰 지점: Tracked가 게이트 전송 경로를 감싸지만 답변은 변경 없이 통과해요. OFF 이유 문구 보강과 `FloorClass::Gates` 선택은 리뷰어 몫이에요.

실행 안 함: 전체 `cargo test`(카드 세트만), 실제 GitHub 원격 실행(테스트는 대역 전송). 환경 기록: check의 site 단계는 이 머신에서 nvm Node v24.22.1을 그 명령의 PATH 앞에 붙여 실행했어요(세션 기본 node는 v22.14.0이라 첫 실행은 site에서 실패 — 환경 문제지 코드 문제가 아니에요).

남은 것: 같은 카드의 두 번째 SPEC `SPEC-20261215-lane-card-switch`(배차 정책·체크포인트·`/clear` 분기)는 승인만 받았고(노트 15324) 미착수예요 — 상태 표시 리뷰 뒤 별도 슬라이스로 진행해요(노트 15335).
