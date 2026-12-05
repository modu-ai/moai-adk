---
id: SPEC-20261205-land-no-spec-join
title: "SPEC 없는 카드의 land-batch 조인이 카드를 이름으로: Moai-Card 트레일러와 정직한 드롭 이유"
status: draft
revision: 3
created: 2026-12-05
branch: spec/land-no-spec-join-20261205
---

# SPEC 없는 카드의 land-batch 조인이 카드를 이름으로: Moai-Card 트레일러와 정직한 드롭 이유

## Intent

land-batch는 SPEC이 없는 카드의 head가 tip을 첫 부모로 갖지 않으면 "no_spec: the card names no SPEC, so its join commit cannot name one"으로 그 카드를 빼요(C-741·C-739). 전수 조사의 정정된 결론(2026-12-05): below-tier-2의 순 변경 검사는 이미 merge base부터 head까지를 읽어요(src/card/land/check.rs:549-563의 merge_base_text) — 끝점 diff 오계산 주장(개정 2)은 철회해요. 네 카드(C-786·C-792·C-751·C-756)의 판정은 레저에서 tier 0·1·1·1로 읽히고 merge-base diff에 floor가 없어(리더 실측) **지금의 land-batch가 유지(kept)하는 대상**이에요 — 실제 랜딩은 리더가 land-batch를 돌려 확인할 예정이에요. 실제로 드롭된 것은 자신의 변경이 floor(src/card/land)를 만진 C-741·C-739뿐이고, 이는 게이트가 맞게 막은 것이예요. 그래서 이 카드의 남은 실제 일은 두 가지예요: (a) SPEC 없는 조인 커밋이 `Moai-Card: C-<n>` 트레일러로 카드를 이름으로 하는 것(개정 1에서 사용자 승인) — git 기록에 카드가 남고, 커밋-msg 가드는 그 트레일러 값을 받아들이되 제목·본문의 카드 번호는 그대로 거절해요. (b) no_spec 드롭 이유가 네 거절 분기를 구분하지 않고 한 문장으로 나와 오해를 부르는 것 — "카드가 SPEC이 없어서"가 아니라 실제로 막은 검사(floor 경로·판정 tier·읽기 불가·tip 보유)를 이유가 말하게 해요. 읽는 사람은 랜딩하는 리더와 land-batch를 돌리는 세션이에요.

## Docs

카드 본문(docs/later.md 2026-12-05 줄). src/card/land/batch.rs의 no_spec 거절(156행)·below_tier_two(179-221행)·join_message(382행). src/card/land/check.rs:549-563의 floor_tier(merge_base_text 사용 — 개정 2의 판정 오류 주장이 빗나간 지점). src/trailers.rs의 card_number_findings·message_file_check(781-908행)·MOAI_KEYS. 레저 verdict 읽기(sqlite3 read-only): C-786 tier 0, C-792·C-751·C-756 tier 1(모두 pass). 리더 실측(2026-12-05): 네 카드의 `git diff tip...head`에 floor 없음, C-739·C-741은 src/card/land 변경.

## Non-goals

- below-tier-2의 네 거절과 그 게이트는 그대로예요 — floor를 만지는 자신의 변경·tier 2 판정·읽기 불가·tip 보유의 SPEC 없는 카드는 계속 드롭돼요(개정 2의 판정 오류 주장은 철회).
- SPEC이 있는 카드의 조인(Moai-Spec 트레일러·제목)은 그대로예요.
- 조인 커밋의 제목은 카드 번호를 담지 않아요 — 카드는 트레일러로 이름돼요.
- `moai trailers` 형식 명령과 이미 깨끗한(kept) 카드의 조인 경로 동작은 바꾸지 않아요.

## Requirements

- REQ-1: land-batch shall keep a card whose card names no SPEC when the below-tier-two rule holds and join it through a commit carrying a `Moai-Card: C-<n>` trailer naming the card beside the session and verification trailers, with the subject unchanged (`merge(next-flow): head <head> into <branch>`). · failure: none — the below-tier-two refusals keep dropping, so nothing unsafe joins
- REQ-2: The commit-message guard shall accept a card number as the value of a `Moai-Card:` trailer line sitting in the message's last trailer paragraph, shaped `C-<digits>`, still refusing a card number anywhere else — subject, body prose, or a `Moai-Card` line split from the last paragraph (the split guard covers the new key). · failure: none — the refusal names the line and stays for prose, so the ledger keeps its rule
- REQ-3: The SPEC-linked path shall stay exact: a card that names a SPEC joins with its `Moai-Spec: <SPEC>` trailer and the trailers step of the checks still refuses its commits without the SPEC, while a no-SPEC join carries no `Moai-Spec` line. · failure: none — the existing refusals keep their words, so no SPEC binding is lost
- REQ-4: The `no_spec` drop reason shall name the check that actually refused — the floor paths the change touches, the verdict tier it states, the part that could not be read, or the tip already holding the head — instead of the one sentence that says the join cannot name a SPEC. · failure: none — a dropped card's author reads the true blocker, not a naming complaint

## Acceptance

- AC-1 (REQ-1): land-batch CLI 테스트가, tip 뒤처진 SPEC 없는 카드가 `Moai-Card: C-<n>` 트레일러를 실은 조인 커밋으로 착지되는 것을 고정해요(제목은 head만) · verify: `cargo nextest run --offline --locked --test card -E 'test(card_land_batch_cli)'`
- AC-2 (REQ-2): 트레일러 가드 테스트가, 마지막 트레일러 문단의 `Moai-Card: C-<n>` 값은 받고 제목·본문의 카드 번호와 앞 문단에 갈라진 `Moai-Card` 줄은 여전히 거절하는 것을 고정해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(trailer_check_cli) or test(trailer_paragraph_guard_cli)'`
- AC-3 (REQ-3): SPEC 있는 카드의 조인은 Moai-Spec을 실고, 체크의 trailers 단계가 그 SPEC 없는 커밋을 여전히 거절하는 것이 고정돼요 · verify: `cargo nextest run --offline --locked --test check_affected_trailers`
- AC-4 (REQ-4): 네 거절 분기의 드롭 이유가 각각 실제 검사를 이름으로 하는 것이 고정돼요(floor 경로·판정 tier·읽기 불가·tip 보유; 기존 드롭 핀 4개의 기대 문자열을 분기별 이유로 갱신) · verify: AC-1의 verify에 함께 들어가요

## Scope

- `src/card/land/batch.rs`(조인 빌더·필터·드롭 이유), `src/trailers.rs`(가드)
- `tests/card/card_land_batch_cli.rs`, `tests/card/trailer_check_cli.rs`, `tests/card/trailer_paragraph_guard_cli.rs`, `tests/check_affected_trailers.rs`
- SPEC 폴더 `.moai/specs/SPEC-20261205-land-no-spec-join/**`
- 구현 조사에서 위 목록 밖의 핀이 깨지면 그 테스트 파일을 `card scope`으로 같은 라운드에 더해요.

## Plan

1. (했어요 — 조사, 정정 포함) 드롭은 batch.rs:156에서 below_tier_two(:179-221)가 거절할 때만. floor_tier는 merge_base_text를 쓰므로(check.rs:549-563) 끝점 diff 오계산 주장은 철회 — 네 카드는 판정 tier ≤ 1·floor 없음으로 kept 대상(실제 랜딩 확인은 리더의 land-batch 실행). 실제 드롭은 C-741·C-739(floor 자체 변경)뿐. join_message는 SPEC 없는 조인의 트레일러를 session+verified만 쓰고, 가드는 메시지 전 줄의 카드 번호를 거절하며, 드롭 이유는 분기와 무관한 한 문장이에요.
2. 구현: batch.rs — SPEC 없는 조인 트레일러에 `Moai-Card: {card}`를 더하고, 드롭 이유를 below-tier-2의 거절 분기별로 만들어요(floor 경로를 이름으로 하는 이유·판정 tier를 말하는 이유·읽기 불가·tip 보유). trailers.rs — 마지막 트레일러 문단의 `Moai-Card: C-<digits>` 값은 카드 번호 검사에서 빼고, MOAI_KEYS에 CARD_KEY를 더해 갈라진 문단 검사를 적용해요.
3. 핀: card_land_batch_cli의 드롭 핀 4개의 기대 이유를 분기별 문자열로 갱신하고, 조인 핀에 Moai-Card를 더해요. 트레일러 가드 테스트에 받음·본문 거절·갈라짐을 더해요. check_affected_trailers는 그대로 녹색이어야 해요.
4. `cargo fmt --all` 뒤 AC-1..4 verify를 순서대로 돌리고 결과를 기록해요.
5. READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- 가드의 면제가 넓어지면 본문 카드 번호가 새는 통로가 돼요 — 면제는 마지막 트레일러 문단의 `Moai-Card:` 줄의 `C-<digits>` 값에만, 줄 단위로 적용해요(REQ-2).
- land-batch의 조인 커밋도 커밋-msg 가드를 지나므로, 가드와 빌더는 같은 커밋에서 함께 착지해요(순서가 바뀌면 첫 조인이 거절돼요).
- 드롭 이유 문자열을 핀한 테스트가 여럿일 수 있어요 — 문자열 확정 뒤 git grep으로 전부 찾아 같은 커밋에서 갱신해요.

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 카드 이름은 트레일러 값으로만: 조인 제목은 head만으로 유지하고 `Moai-Card: C-<n>` 트레일러를 더한다 | 커밋-msg 가드의 "제목·본문 카드 번호 거절" 규칙을 유지 · 사용자 승인(개정 1 답: 트레일러 줄만) | 제목에 카드 이름(별도 결정) |
| D-2 | no_spec 드롭은 below-tier-2의 네 거절에 그대로 남기고, 이유만 분기별 실제 검사를 이름하게 고친다 | 드롭은 floor·tier-2 변경의 SPEC 없는 카드를 막는 게이트(C-741·C-739가 실제 사례) · 개정 2의 판정 오류 주장은 check.rs:549-563의 merge_base_text와 어긋나 철회 | 한 문장으로 되돌림(별도 결정) |
| D-3 | `Moai-Card`를 MOAI_KEYS에 더해 갈라진 문단 검사를 적용한다 | git과 리뷰 게이트는 마지막 문단의 트레일러만 읽음(SPEC-20261125-trailer-paragraph-guard) | 키 목록에서 뺌 |
| D-4 | 개정 2의 "끝점 diff 오계산" REQ와 AC-5는 철회한다 — merge_base_text가 이미 그 범위를 읽고, 네 카드는 kept 대상(레저 tier·리더 실측) | 노트 12967에 대한 리더 정정 · check.rs:549-563 · sqlite3 read-only verdict 읽기 | 없음(기록 유지) |

## Interview

- Q1: SPEC 없는 조인 커밋의 제목도 카드 이름으로 바꾸나요, 트레일러만으로 충분한가요? → A: 트레일러만으로 충분해요(개정 1에서 사용자 승인) — 제목의 카드 번호는 가드가 거절하는 규칙을 유지해요.
- Q2: agents가 쓰는 일반 커밋에도 Moai-Card 트레일러를 허용하나요? → A: 기본 답은 이 카드 범위는 land-batch 조인 커밋이에요 — 가드는 형식상 받아들이지만, 일반 커밋의 트레일러 추가는 이 카드에서 요구하지 않아요.

## Result

(구현 뒤에 기록해요)
