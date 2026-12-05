---
id: SPEC-20261205-land-no-spec-join
title: "no_spec 드롭 이유가 실제로 막은 검사를 이름으로"
status: approved
revision: 4
created: 2026-12-05
branch: spec/land-no-spec-join-20261205
approval: {by: user, at: 2026-12-05, basis: "리더 ANSWER(2026-12-05): 사용자가 개정 4를 승인 (추천)으로 골랐어요(문구만 고치기 결정의 재확인). 승인 질문이 보여 준 표시값(파일 sha256) sha256:0214daf2f735208585870aae7616c80d1feeddff0a82c8e90c5379fae7545cd4를 리더가 다시 읽어 대조했어요. 아래 digest 는 같은 개정 4 내용의 ledger 기록값인 approval_digest(spec show, approval@2)예요.", digest: "sha256:4db6af31cb6f1d0030f469b8fdd0bec3327f92e3e551491c66bc2c8b85824713"}
---

# no_spec 드롭 이유가 실제로 막은 검사를 이름으로

## Intent

land-batch가 SPEC 없는 카드를 below-tier-2 규칙으로 드롭할 때, 이유가 분기와 무관한 한 문장("no_spec: the card names no SPEC, so its join commit cannot name one")이라 실제 원인과 어긋나요. 전수 조사(노트 12961·12967, 정정 12969)의 결론: 이 드롭은 floor를 만지는 자신의 변경·tier 2 판정·읽기 불가·tip 보유의 네 경우에만 일어나고, 그것은 게이트가 맞게 막은 것이예요(C-741·C-739가 실제 사례 — 둘 다 src/card/land 변경, C-739는 판정도 tier 2). 오늘의 다른 네 장(C-786·C-792·C-751·C-756)은 판정 tier ≤ 1·floor 없음으로 land-batch가 이미 유지(kept)하는 대상이에요(레저 verdict 읽기 + 리더 실측, 실제 랜딩 확인은 리더의 land-batch 실행). 그래서 이 카드가 고치는 것은 문구뿐이예요: 드롭 이유가 실제로 막은 검사를 이름으로 하고, floor를 만진 경우에는 SPEC 승인이 필요하다는 것까지 말해요. 읽는 사람은 드롭된 카드의 작성자와 land-batch를 돌리는 리더예요.

## Docs

카드 본문과 docs/later.md 2026-12-05 줄. src/card/land/batch.rs의 no_spec 거절(156행)·below_tier_two(179-221행). src/card/land/check.rs:549-563의 floor_tier(merge_base_text로 merge-base 범위를 읽음 — 이 판정은 개정 2의 끝점 diff 주장이 빗나간 지점이기도 해요). 레저 verdict 읽기(sqlite3 read-only): C-786 tier 0, C-792·C-751·C-756 tier 1. 리더 실측(2026-12-05): 네 카드의 merge-base diff에 floor 없음. 결정 기록: 개정 1(Moai-Card 조인·가드 면제)의 승인은 제 설명 오류(끝점 diff 주장)를 전제로 받은 것이라 이 개정 4의 결정으로 대체돼요.

## Non-goals

- below-tier-2의 네 거절과 그 게이트 동작은 한 줄도 바뀌지 않아요 — 드롭 여부와 대상은 지금과 같아요.
- Moai-Card 트레일러와 커밋-msg 가드 변경(개정 1)은 빠져요 — 조인 커밋은 오늘과 같이 head만으로 이름돼요.
- SPEC이 있는 카드의 조인(Moai-Spec 트레일러)과 체크의 trailers 단계는 그대로예요.
- `moai trailers` 형식 명령과 kept 카드의 조인 경로는 바꾸지 않아요.

## Requirements

- REQ-1: The `no_spec` drop reason shall name the check that actually refused instead of the one sentence about naming a SPEC — saying the touched tier 2 floor paths and the SPEC approval the join needs for a floor-touching head, the verdict tier for a tier 2 record, the unreadable part for an unreadable change, and the containment for a head the tip already holds. · failure: none — a dropped card's author reads the true blocker and the way out, so the stall ends without a round trip

## Acceptance

- AC-1 (REQ-1): 네 거절 분기의 드롭 이유가 각각 실제 검사를 이름으로 하는 것이 고정돼요 — floor 분기는 만진 경로와 "SPEC 승인 필요"를 말하고, 판정 tier·읽기 불가·tip 보유도 각각 말해요. 기존 드롭 핀 4개는 새 기대 문자열로 갱신돼요 · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli)'`

## Scope

- `src/card/land/batch.rs`(드롭 이유 문자열), `tests/card/card_land_batch_cli.rs`(기대 문자열 갱신)
- SPEC 폴더 `.moai/specs/SPEC-20261205-land-no-spec-join/**`

## Plan

1. (했어요 — 조사) below_tier_two의 네 거절 분기와 그 위치(contained :181, 판정 tier :193, floor_tier :194, 커밋 전수 :196-221), 드롭 문자열의 현재 값(NO_SPEC 한 문장)과 그것을 핀한 테스트 4개 확인. floor_tier는 merge_base_text로 merge-base를 읽음(check.rs:549-563) — 개정 2의 주장 철회는 D-3으로 기록.
2. 구현: batch.rs — below_tier_two가 거절 분기를 알려 주게 하고(이유 문자열 반환), 드롭 항목의 이유를 분기별 문장으로 만들어요. floor 분기는 만진 경로와 "a SPEC approval is needed for its join"을 말해요.
3. 핀: card_land_batch_cli의 네 드롭 테스트의 기대 이유를 새 문자열로 갱신해요(드롭 여부·대상은 불변).
4. `cargo fmt --all` 뒤 AC-1 verify를 돌리고 결과를 기록해요.
5. READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- 이유 문자열에 카드 번호가 들어가면 커밋-msg 가드의 대상이 늘어나요 — 카드 번호는 넣지 않아요.
- 드롭 이유를 핀한 다른 테스트가 발견되면 같은 커밋에서 갱신해요(git grep으로 확인).

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 이 카드는 문구만 고친다 — Moai-Card 트레일러 조인과 가드 면제(개정 1)는 빠지고, below-tier-2 게이트는 한 줄도 바뀌지 않는다 | 사용자 결정(2026-12-05, "문구만 고치기 (추천)", 리더 ANSWER) | 조인·가드 요구 부활(별도 카드) |
| D-2 | 개정 1의 승인 기록은 잘못된 전제(끝점 diff 주장이라는 제 설명 오류) 위에서 받은 것이라 이 결정으로 대체된다 | 같은 사용자 결정 · 개정 1 digest sha256:8ab28846f8be472ea6029b8bea855386061b792de1469c963717b204a75734fa는 기록으로 남음 | 없음(기록 유지) |
| D-3 | 개정 2의 "끝점 diff 오계산" REQ·AC는 철회한다 — floor_tier는 merge_base_text로 merge-base를 읽는다(check.rs:549-563) | 리더 정정 · 호출부 재확인 | 없음(기록 유지) |

## Interview

- Q1: floor 분기의 이유가 만진 경로를 직접 나열하나요, 성격만 말하나요? → A: 기본 답은 바닥 접두어와 맞은 경로를 짧게 나열하고 "a SPEC approval is needed for its join"까지 말하는 것이에요 — 작성자가 무엇을 고치거나 SPEC을 내야 하는지 한 번에 알게 하려고요. 경로가 많으면 앞 몇 개와 개수로요.

## Result

- AC-1: met — 네 거절 분기의 이유가 실제로 막은 검사를 이름으로 해요(src/card/land/batch.rs의 below_tier_two_reason): floor 분기는 만진 경로와 "a SPEC approval is needed for its join"까지, 판정 분기는 "a verdict of the card states tier N, so its join needs a SPEC-approved head", 판정 기록·경로를 읽지 못한 분기와 tip 보유 분기도 각각 그 사실을 말해요. 게이트의 판정 경로(floor_tier·every_commit_below_tier_two·contained)는 한 줄도 바뀌지 않았어요. verify: `cargo nextest run --offline --locked --no-fail-fast --test card -E 'test(card_land_batch_cli)'` 43/43 통과(heavy slot); RED는 target/red/c794.log(판정 tier·판정 기록·floor 세 핀이 새 기대 문자열로 실패, exit 100).

부수 수리(같은 커밋): tests/card/card_land_batch_cli.rs의 times_a_run_that_stops_early_records_null_for_what_it_did_not_reach 핀은 SPEC-20261204-check-affected-defaults S1(e35e51de2c)이 슬롯 요청을 첫 heavy 단계에서 사전으로 옮긴 뒤 이 tip에서 이미 빨간이었어요(이 카드와 무관한 기존 실패) — 슬롯이 사전에 요청되는 새 동작(slot_wait_sec 기록, test_step_sec는 계속 null)으로 기대를 갱신해 같은 커밋에 넣었어요.
