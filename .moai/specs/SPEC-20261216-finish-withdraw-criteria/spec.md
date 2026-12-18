---
id: SPEC-20261216-finish-withdraw-criteria
title: "card finish가 랜딩된 카드의 기준을 승인된 결정 근거로 거두기"
status: approved
revision: 1
created: 2026-12-16
branch: spec/finish-withdraw-followup-20261218
approval: {by: user, at: 2026-12-16, basis: "승인 (권장), 리더 노트 15485, 결정 로그 372행", digest: "sha256:f9e4f0fcd04ecf2d70ed2de4a6094bd5381d5763b3ca58a865d57e54fb4a9a94"}
---

# card finish가 랜딩된 카드의 기준을 승인된 결정 근거로 거두기

## Intent

랜딩된 카드의 열린 기준 중 승인된 SPEC 결정으로 빠진 것(C-1026 #3·#5, C-960 #8, C-843 #2 등)을 거두려면 지금 `card criterion --withdraw`가 예약 보유자를 요구하는데, 끝난 세션의 review 예약은 리뷰 임대가 끝날 때까지 reclaim도 거절돼요. 결정 296·297에 따라, `card finish`에 `--withdraw N=사유`를 더해 리더가 근거와 함께 기준을 거두고 카드를 닫아요. 게이트는 약해지지 않아요.

## Docs

`moai card finish C-n --head <sha> --withdraw 3=USER-DECISION 노트 15461: 승인된 결정으로 대체 --by leader`처럼 써요. 조건을 만족하면 기준 N이 `withdrawn`으로 거둬지고(사유가 기록됨) 나머지 열린 기준이 `--met`으로 채워지면 카드가 닫혀요. 조건을 만족하지 않으면 지금처럼 거절하고 아무것도 바뀌지 않아요.

## Non-goals

- 예약 보유자의 기존 `card criterion --withdraw`는 그대로예요(게이트 유지).
- 랜딩되지 않은 카드, research·audit 카드는 `--withdraw`를 받지 않아요.
- 결정 로그 파일은 읽지 않아요(사유가 가리키는 근거는 카드의 USER-DECISION 노트로 검증해요).
- `--met`의 증거 요건과 verdict hold 검사(`finish_held`)는 그대로예요.

## Requirements

- REQ-1: When `card finish` carries a `--withdraw N=REASON` option, the command shall accept it only for a card that changes the repository whose head is proven inside the integration tip (the landing proof `finish` already runs).
- REQ-2 (REQ-1): IF the reason does not name, by number, a `USER-DECISION` note of that card, THEN the command shall refuse before any write.
- REQ-3 (REQ-1): IF the card's head is not proven inside the integration tip, THEN the command shall refuse before any write.
- REQ-4: The withdraw path shall be accepted only when `--by leader` is given.
- REQ-5: When the option is accepted, the command shall mark criterion N `withdrawn` with the given reason, keep it out of the close's open-criterion count, and close the card when every other open criterion is met.
- REQ-6: Every refusal of this option shall leave the ledger as it was.
- REQ-7 (REQ-5): IF a criterion this call would withdraw is held open by a verdict (`finish_held`), THEN the command shall refuse before any write, the same hold rule a `--met` close obeys.

## Acceptance

- AC-1 (REQ-2, REQ-3, REQ-4): 근거 노트 없는 `--withdraw`, 랜딩 안 된 카드의 `--withdraw`, `--by leader`가 아닌 호출은 거절돼요 · verify: `cargo test --test card card_finish_withdraw::refusals`
- AC-2 (REQ-1, REQ-5): 근거가 있으면 기준이 거둬지고 카드가 닫혀요 · verify: `cargo test --test card card_finish_withdraw::withdraws_and_closes`
- AC-3 (REQ-6): 거절 뒤 장부가 그대로예요 · verify: `cargo test --test card card_finish_withdraw::refusal_writes_nothing`
- AC-4: card 체크가 result=PASS예요 · verify: `moai check affected --card <base>..<head>`

## Scope

- write: `src/card/finish.rs`
- write: `src/ledger/workflow.rs`
- write: `tests/card/card_finish_withdraw.rs`
- write: `tests/card/main.rs`
- write: `src/ops/card.rs`
- write: `.moai/specs/SPEC-20261216-finish-withdraw-criteria/`

The `src/ops/card.rs` wiring runs under `card line-lease` (a shared file of the profile).

## Plan

1. 이 SPEC을 초안하고 승인을 요청해요(`LANE-BLOCKED kind=decision`).
2. 승인 뒤 카드에 SPEC을 연결하고 `card scope`로 `src/card/finish.rs`와 tests 파일을 더해요. `src/ops/card.rs`는 line-lease로 `--withdraw` 옵션 한 덩어리를 배선해요.
3. 실패하는 픽스처 테스트(`tests/card/card_finish_withdraw.rs`)를 먼저 써요: 거절 세 가지와 거두기·닫기 한 건.
4. `src/card/finish.rs`에 `--withdraw`를 더해요: 착지 증명 재사용, 사유의 USER-DECISION 노트 번호 검증(카드의 노트 표에서 body가 `USER-DECISION `으로 시작하는 노트), `--by leader` 요구, 닫기 집계에서 withdrawn 제외.
5. `cargo fmt --all` 뒤 카드 체크 result=PASS로 READY해요.

## Risks

- 닫기 집계에서 withdrawn 기준을 빼는 것은 `workflow::criteria_count`의 기존 규칙(`status <> 'withdrawn'`)을 따르므로 새 규칙이 아니에요.
- `finish_held`(verdict hold) 검사가 withdrawn 기준도 고정하는지는 구현 뒤 테스트로 확인해요; 고정하면 리더의 거두기도 hold를 풀어야 해요 — 이 경우 hold를 건 리뷰어의 더 새 PASS 규칙(`hold_ancestry`)이 그대로 적용돼요.

## Interview

- Q1: 이 SPEC 1판을 승인할까요? → A: 승인 (권장) (2026-12-16, 사용자. 리더 노트 15485, 결정 로그 372행).

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 근거 검증은 카드의 `USER-DECISION` 노트 번호로 해요. 결정 로그 행만으로는 기계가 검증할 수 없어요. | 카드 본문 "USER-DECISION 노트 id(또는 결정 로그 행)" 중 검증 가능한 쪽 | 로그 행도 받게 완화(검증 불가) |
| D-2 | `--by leader`를 문자 그대로 요구해요. | 카드 본문의 명령형, `card land --by leader` 선례 | 서명자 자유화 |
| D-3 | 거둔 기준은 닫기 집계에서 빠져요. | 기존 `criteria_count` 규칙 재사용, 새 규칙 없음 | 집계에 다시 세기 |

## Result

구현: `card finish --withdraw N=사유`를 리더 전용(`--by leader`)으로 더했어요(src/card/finish.rs). 랜딩이 통합 팁 안임이 증명된 카드에서만 받고, 사유는 카드의 `USER-DECISION` 노트 번호를 이름해야 하며, 거둔 기준은 같은 닫기 트랜잭션에서 `withdrawn`으로 표시되고 닫기 집계에서 빠져요(src/ledger/workflow.rs의 finish_with_ancestry 확장). verdict hold(`finish_held`)는 거두기에도 그대로 적용돼요. `src/ops/card.rs` 배선은 line-lease로 했어요.

확인: 카드 체크 `check affected --card`가 `first=2356tests:pass`, `result=PASS`(head 94da282a15e9, 리뷰 노트 15506이 인용한 결과와 같은 수), `card_finish_withdraw::` 3 passed(후속 슬라이스에서 5 passed: Enforce 검증 단계와 판정 홀드 입력 추가), help 골든 무변경(help_layout 14/14), `git diff --check` 깨끗. 거두기 호출은 닫기를 전제로 해요 — 남은 열린 기준을 `--met`이 다 이름하지 않으면 거절해요(REQ-5의 "같은 닫기 트랜잭션" 해석).

남은 것: 카드 체크는 GitHub 카드 검사(`moai card ci-check`)로 READY에서 만들어요.
