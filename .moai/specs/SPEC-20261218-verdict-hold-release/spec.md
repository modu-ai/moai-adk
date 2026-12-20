---
id: SPEC-20261218-verdict-hold-release
title: "리뷰어 보류를 리더가 증거로 풀어 카드를 닫는 길"
status: approved
revision: 1
created: 2026-12-18
approval: {by: user, at: 2026-12-18, basis: "사용자 승인 2026-12-18 23:24 KST: SPEC-20261218-verdict-hold-release 1판, D-2 포함(보류 해제마다 사용자 결정 노트), 리더 채팅 AskUserQuestion '승인, D-2 포함'", digest: "sha256:14eacd3626f9408837a4b205c2d1115c8b651776d553bdff424b7ee99d6d58a5"}
---

# 리뷰어 보류를 리더가 증거로 풀어 카드를 닫는 길

## Intent

`card finish`는 리뷰어가 PASS에 `--open <번호>`로 보류한 기준이 남아 있으면 카드를 닫지 않아요(`SPEC-20261213-finish-verdict-holds`). 지금 보류를 푸는 길은 같은 리뷰어가 그 head, 또는 그 head를 품은 head에 다시 PASS를 기록하는 것 하나예요. 그 리뷰어 세션이 끝났거나, 보유자가 이미 `met`으로 채웠거나, 저장소 변경이 없는 검증 카드이면 풀 길이 없어서 카드가 열린 채 쌓여요(2026-12-13의 보류 검사 이후 세 부류가 나왔어요: 끝난 리뷰어, 보유자의 met, 커밋 0 검증 카드. 2026-12-18에는 옛 head 보류가 새 head PASS와 랜딩 뒤에도 남은 카드가 있었어요). 이 SPEC은 보류를 자동으로 풀지 않고, 리더가 사용자 결정 노트와 증거를 대고 한 번의 `card finish`에서 풀게 하는 한 길을 더해요.

## Docs

`moai card finish C-n --by leader --release-hold N=<노트 번호>`는 리더가 기준 N의 보류를 풀면서 카드를 닫아요. 풀려면 아래 셋이 모두 맞아야 해요.

- 사용자 결정: 카드에 `USER-DECISION` 노트가 있고 그 노트가 기준 N을 번호로 이름해요. `<노트 번호>`가 그 노트예요(`--withdraw`의 사유와 같은 규칙이에요).
- 증거, 둘 중 하나:
  - 끝난 리뷰어: N을 보류한 리뷰어 세션이 모두 끝난 것으로 증명되고(런처 종료, 호스트 프로세스 종료, 만료된 임대 중 하나), 다른 리뷰어의 PASS가 N을 `open`에 적지 않고 보류한 head와 같거나 그 head를 품은 head에 있어요. 커밋 0 검증 카드(head = base)는 같은 head의 다른 리뷰어 PASS가 이 증거예요.
  - 보유자의 met: 기준 N이 `met`이고 근거 `evidence_ref`가 있어요. 리뷰어가 살아 있어도 돼요.
- 닫는 호출: 풀기는 카드를 닫는 그 호출에서만 일어나요. 닫지 않는 호출(랜딩만 기록)은 거절돼요.

풀면 `card.hold_released` 이벤트가 N, 보류한 리뷰어와 verdict 번호와 head, 쓴 증거 종류, 결정 노트, `--by`를 남기고, 카드를 닫는 `card.finish` 이벤트와 같은 트랜잭션에 들어가요. 다른 리뷰어의 PASS, FAIL, 다른 갈래 head는 지금처럼 보류를 저절로 풀지 않아요. 옵션 없이는 아무것도 바뀌지 않아요.

예: `moai card finish <카드> --head <40hex> --by leader --release-hold 3=<노트 번호>`

## Non-goals

- 다른 리뷰어의 PASS나 더 새 head의 PASS가 보류를 저절로 푸는 것(기존 보류 테스트가 그대로 초록이어야 해요).
- `card done`, `card land`, `card land-batch`, `card split`이 이 옵션을 받는 것.
- 리뷰어 식별을 인증하는 것, 이미 `done`인 카드를 다시 여는 것.
- `card finish --withdraw`와 같은 호출에서 쓰는 것(두 옵션은 함께 쓰지 않아요).

## Interview

- Q1: `SPEC-20261218-verdict-hold-release` revision 1을 승인할까요? D-2(보류 해제마다 사용자 결정 노트)를 포함해요. 리더 채팅의 질문이에요. -> A: '승인, D-2 포함' (2026-12-18 23:24 KST, 결정 노트 15745)

## Requirements

<!--
Rule 1: exactly one `shall` per requirement line; a second behavior goes on its own REQ line (spec check refuses it as req_gears).
Rule 2: every When requirement needs an IF/THEN requirement that names it in parentheses, or its line ends with "· failure: none — reason" (spec check refuses it as req_failure_path).
-->
- REQ-1: When `card finish` is called with `--release-hold N=<note>` for a standing verdict hold on criterion N, the command shall close the card and write one `card.hold_released` event beside the `card.finish` event in the same transaction.
- REQ-2 (REQ-1): IF `--by` is not `leader`, THEN the command shall refuse and leave every ledger table unchanged.
- REQ-3 (REQ-1): IF the named note is not a `USER-DECISION` note of the card that names criterion N by number, THEN the command shall refuse and leave every ledger table unchanged.
- REQ-4 (REQ-1): IF criterion N has no standing hold, THEN the command shall refuse and leave every ledger table unchanged.
- REQ-5: When the holding reviewer sessions are all proven ended, the command shall accept the release only with a PASS of another reviewer that leaves N out of `open` on a head equal to or containing the held head.
- REQ-6 (REQ-5): IF git cannot show that the other reviewer's head equals or contains the held head, THEN the command shall refuse and leave every ledger table unchanged.
- REQ-7: When criterion N is `met` with an `evidence_ref`, the command shall accept the release without proof that the reviewer ended.
- REQ-8 (REQ-5, REQ-7): IF neither the ended-reviewer evidence nor the met evidence holds for N, THEN the command shall refuse and leave every ledger table unchanged.
- REQ-9: While a `card finish` call closes no card, the command shall refuse `--release-hold` before any write. · failure: none — this line is the refusal
- REQ-10: While `--release-hold` and `--withdraw` come in one call, the command shall refuse before any write. · failure: none — this line is the refusal
- REQ-11: While a hold is not named by `--release-hold`, the ledger shall keep it standing under the rules of `SPEC-20261213-finish-verdict-holds`. · failure: none — this line keeps the existing gate
- REQ-12: When a refusal names a held criterion, the message shall say that `--release-hold` is the leader's way to release it. · failure: none — this line only sets the content of the refusal

## Acceptance

- AC-1 (REQ-1, REQ-7): 보유자가 met으로 채운 기준의 보류가 `--release-hold`로 풀리고 카드가 닫히며 `card.hold_released` 이벤트가 있어요 · verify: `cargo test --locked --offline --test card card_finish_release_hold::releases_a_met_criterion_hold_and_closes`
- AC-2 (REQ-1, REQ-5): 끝난 리뷰어의 보류가 다른 리뷰어의 PASS(보류 없음, 품은 head)와 결정 노트로 풀려요 · verify: `cargo test --locked --offline --test card card_finish_release_hold::releases_an_ended_reviewers_hold_with_another_pass`
- AC-3 (REQ-5): 커밋 0 검증 카드(head = base)가 증거 노트와 같은 head의 독립 PASS로 닫혀요 · verify: `cargo test --locked --offline --test card card_finish_release_hold::closes_a_no_commit_verification_card`
- AC-4 (REQ-2, REQ-3, REQ-4, REQ-8): 리더가 아니거나, 결정 노트가 없거나 번호를 이름하지 않거나, 보류가 없거나, 증거가 없으면 거절하고 장부가 그대로예요 · verify: `cargo test --locked --offline --test card card_finish_release_hold::refuses_without_leader_note_hold_or_evidence`
- AC-5 (REQ-6): git이 품는 관계를 보이지 못하면 거절해요 · verify: `cargo test --locked --offline --test card card_finish_release_hold::refuses_when_git_cannot_show_containment`
- AC-6 (REQ-9, REQ-10): 닫지 않는 호출과 `--withdraw`와 함께 쓴 호출이 거절돼요 · verify: `cargo test --locked --offline --test card card_finish_release_hold::refuses_a_call_that_closes_nothing_and_a_withdraw_mix`
- AC-7 (REQ-11, REQ-12): 옵션 없는 `finish`의 보류 거절과 기존 보류 테스트가 고치지 않은 채 통과하고, 거절 메시지가 `--release-hold`를 안내해요 · verify: `cargo test --locked --offline --test card card_land_open_criteria::`

## Scope

- write: `src/ledger/workflow.rs`
- write: `src/card/finish.rs`
- write: `src/ops/card.rs`
- write: `tests/card/card_finish_release_hold.rs`
- write: `tests/card/main.rs` (한 줄, 공유 파일이면 `card line-lease`로)
- write: `.moai/specs/SPEC-20261218-verdict-hold-release/spec.md`
- read-only: `src/card/ended_holders.rs`, `src/card/early_reclaim.rs`, `src/card/land.rs`, `src/card/landed.rs`
- forbidden: `tests/areas.toml`, `src/lib.rs`

테스트는 임시 저장소와 임시 HOME만 써요.

## Plan

1. `tests/card/card_finish_release_hold.rs`에 새 테스트를 먼저 쓰고, 옵션이 없어 실패하는 것을 봐요.
2. `src/ledger/workflow.rs`: 카드를 닫는 쓰기 트랜잭션 안에서, 보류 검사 결과 가운데 `--release-hold`로 이름된 기준에 증거 조건을 검사하고 풀어요. 풀린 기준마다 `card.hold_released`를 같은 트랜잭션에 써요. 이름되지 않은 보류는 그대로 거절해요.
3. `src/card/finish.rs`: 옵션을 받아 리더·결정 노트·`--withdraw` 혼용을 검사하고, 리뷰어 종료 증명(`ended_holders`와 같은 증명)과 head 포함 관계(git)를 구해 넘겨요. git이 실패하면 보류가 서요.
4. `src/ops/card.rs`: `card finish`의 `--release-hold N=<노트>` 인자를 받아요.
5. 거절 메시지에 `--release-hold` 안내를 더해요.
6. 새 가드 테스트마다 뮤턴트를 확인하고 카드 체크를 돌려요.

## Risks

- 리더가 사용자 결정 노트를 쓰면 리뷰어의 보류를 넘을 수 있어요. 그래서 사용자 결정 노트, 증거 조건, 이벤트 기록을 모두 요구해요. 이 길은 게이트를 약하게 하므로 사용자 승인이 필요해요(tier 2).
- 끝난 리뷰어 증명은 세션 등록부와 호스트 프로세스 기록을 읽어요. 읽지 못하면 끝났다고 보지 않고 거절해요.
- 증거 종류 `met`은 리뷰어가 살아 있어도 풀어요. 리뷰어가 의도적으로 보류했다면 결정 노트가 그 판단을 대신해요. 결정 노트 없이는 풀리지 않아요.
- 설치된 `moai`는 랜딩 뒤 녹색 팁에서 다시 설치해야 바뀌어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 보류를 자동으로 풀지 않고 리더의 명시적 옵션 한 길만 더해요 | 카드 기준 4(다른 리뷰어·FAIL·다른 갈래는 풀지 않아요) 유지. 레인 추천 | 옵션 제거 |
| D-2 | 두 증거 종류 모두 사용자 결정 노트를 요구해요 | 레인 추천. 카드 기준 2는 증거 노트만 말하지만, 리뷰어 보류를 리더 혼자 넘는 길은 사용자 결정이 있어야 게이트가 약해지지 않아요 | 결정 노트 조건을 증거 노트 조건으로 낮춤 |
| D-3 | 풀기는 카드를 닫는 호출에서만 해요 | 레인 추천. 풀고 닫지 않는 상태를 만들지 않아요 | 별도 해제 명령 추가 |
| D-4 | `card done`·`card land`는 이 SPEC에서 건드리지 않아요 | 레인 추천. 범위를 `card finish`로 좁혀요 | 후속 SPEC |
| D-5 | 끝난 리뷰어 증명은 `ended_holders`와 같은 증명을 써요 | 레인 추천. 같은 증명을 두 곳에 두면 어긋나요 | 증명 방식 교체 |

## Result

구현 커밋은 `173e976ee46632d3e14e891ad09b814cf16f569e`(브랜치 `spec/verdict-hold-release-20261218`)예요. `src/card/finish.rs`, `src/ledger/workflow.rs`, `src/ops/card.rs`, `tests/card/main.rs`, `tests/card/card_finish_release_hold.rs`를 바꿨어요.

- 코드를 쓰기 전에 새 테스트 6개가 실패하는 것을 확인했어요(exit 101, 6 failed, `unexpected argument --release-hold`). 구현 뒤에는 6개가 모두 통과했고(6 passed) AC-1부터 AC-6의 verify 명령이 각각 exit 0이에요.
- `cargo test --test card card_land_open_criteria::`는 18 passed예요(AC-7의 verify 명령).
- 회귀로 `card_finish_`, `card_help_cli`, `card_split_cli`, `card_done`, `card_verdict_cli`를 돌려 114 passed, `card_work_cli`, `card_next_skip_reason`, `card_criterion_add_cli`, `card_finish_withdraw`를 돌려 62 passed예요.
- `cargo clippy -D warnings`와 `cargo fmt`가 exit 0이에요.
- 손으로 만든 뮤턴트 5개(끝난 리뷰어 요구, 포함 관계 검사, 노트가 기준을 이름하는지 검사, 아무것도 닫지 않는 호출 거절, 리더 검사)가 각각 테스트 하나를 실패시켰어요.
- READY 카드 체크 영수증과 guard-mutant 줄은 카드의 READY 노트에 있고 여기에는 적지 않아요.

- AC-1: met — `card_finish_release_hold::releases_a_met_criterion_hold_and_closes`가 통과했어요(exit 0).
- AC-2: met — `card_finish_release_hold::releases_an_ended_reviewers_hold_with_another_pass`가 통과했어요(exit 0).
- AC-3: met — `card_finish_release_hold::closes_a_no_commit_verification_card`가 통과했어요(exit 0).
- AC-4: met — `card_finish_release_hold::refuses_without_leader_note_hold_or_evidence`가 통과했어요(exit 0).
- AC-5: met — `card_finish_release_hold::refuses_when_git_cannot_show_containment`가 통과했어요(exit 0).
- AC-6: met — `card_finish_release_hold::refuses_a_call_that_closes_nothing_and_a_withdraw_mix`가 통과했어요(exit 0).
- AC-7: met — `card_land_open_criteria::` 18개가 고치지 않은 채 통과했고(exit 0), 보류 거절 메시지가 `--release-hold`를 안내해요.

계획과 다르거나 더해진 점이에요.

- 증거를 대고 푼 보류마다가 아니라 보류를 건 PASS마다 `card.hold_released` 이벤트를 하나씩 써요. 한 호출이 한 기준의 보류를 풀 때 PASS가 여럿이면 이벤트도 여럿이에요.
- 끝난 리뷰어 증명(`reviewer_ended`)은 세 경우 중 하나면 받아들여요. 살아 있다는 흔적이 없고 런처가 끝났거나, 기록된 호스트 프로세스가 모두 끝났거나, 세션 등록부의 임대가 끝난 경우예요. 런처 종료 경로만 픽스처 테스트가 있고, 호스트 프로세스 종료와 임대 만료 경로는 테스트하지 않았어요.
- "노트가 기준 N을 이름한다"는 노트 본문에 N과 같은 숫자열이 있다는 뜻이고 `--withdraw`와 같은 규칙이에요. 그래서 노트에 든 날짜 같은 숫자도 일치할 수 있어요.
- 답 JSON에 `released_holds` 필드가 더해졌어요.
- 이름하지 않은 보류의 거절 메시지 끝에 `--release-hold`를 안내하는 힌트가 붙어요(REQ-12).

### C-1156 follow-up: the same call's `--met` is the Met proof (REQ-7)

- Fixed `release_holds` (`src/ledger/workflow.rs`): it read only criteria already `met` in the ledger, so a review card whose reservation had ended (no `card criterion`) could not use the Met route. It now also takes the same call's `--met N=REF` with a non-empty evidence. The order is ledger-met, then the ended-reviewer proof, then the call's `--met`, so the route a release names does not change for the earlier cases. REQ-2, REQ-3, REQ-8, REQ-9 and REQ-10 are unchanged.
- Tests (`tests/card/card_finish_release_hold.rs`): new `closes_a_review_card_without_a_reservation_on_the_same_calls_met` (reservation `released`, one call closes the card; no `--met` for the held criterion is refused; a note that is no USER-DECISION is refused; the ledger is unchanged after each refusal).
- Changed existing tests, none removed: `refuses_without_leader_note_hold_or_evidence` and `refuses_when_git_cannot_show_containment` used to give `--met 2` together with a hold whose reviewer is alive or whose ended proof fails, and expected "no release evidence". With this fix that `--met` is a Met proof, so those cases now release by design; the tests give no `--met 2` and expect the "closes the card" refusal. The ended-reviewer proof is therefore only reached when the call gives no evidence for the criterion, which a close never does for an open criterion; its negative coverage (containment, no other PASS) now shows as the "closes nothing" refusal.
- Check: `cargo test --test card card_finish_release_hold` is 7 passed (exit 0).
