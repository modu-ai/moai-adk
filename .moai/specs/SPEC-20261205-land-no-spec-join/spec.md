---
id: SPEC-20261205-land-no-spec-join
title: "SPEC 없는 카드의 land-batch 조인이 카드를 이름으로: Moai-Card 트레일러"
status: draft
revision: 2
created: 2026-12-05
branch: spec/land-no-spec-join-20261205
---

# SPEC 없는 카드의 land-batch 조인이 카드를 이름으로: Moai-Card 트레일러

## Intent

land-batch는 SPEC이 없는 카드의 head가 tip을 첫 부모로 갖지 않으면 "no_spec: the card names no SPEC, so its join commit cannot name one"으로 그 카드를 빼요(C-741, C-739에서 두 번, 오늘은 C-786·C-792·C-751·C-739·C-756 다섯 장이 리더 수동 조인 중). 원인은 두 가지였어요. 첫째, 조인 커밋이 SPEC으로만 이름 지어지는 규칙과 카드 번호를 전부 거절하는 커밋-msg 가드. 둘째, below-tier-2의 순 변경 검사가 **tip과 head의 끝점 트리 diff**를 쓰는 것 — 오래된 base의 가지는 이 diff에 tip이 가져온 남의 변경이 뒤집힌 형태로 섞여요. 실증(C-786, 2026-12-05): 가지의 커밋은 docs 하나뿐인데 `git diff <tip>..<head>`가 100여 파일을 보여 주고, 그중 src/home_style.rs·src/update_tux.rs는 다른 카드가 tip에 올린 floor 경로라 below-tier-2가 tier 2로 판정해 드롭했어요. 재설계: 조인 커밋은 `Moai-Card: C-<n>` 트레일러로 카드를 이름으로 하고, 가드는 트레일러 값의 카드 번호를 받아들이되 본문·제목은 그대로 거절하며, 순 변경 검사는 tip과 head의 **merge base부터 head까지**(가지 자신의 변경)를 판정해요. 읽는 사람은 랜딩하는 리더와 land-batch를 돌리는 세션, 커밋-msg 가드가 잡는 모든 커밋이에요.

## Docs

카드 본문(docs/later.md 2026-12-05 줄의 원인 기록). src/card/land/batch.rs의 no_spec 거절(156행 부근)과 join_message·trailers(361-397행), src/trailers.rs의 card_number_findings·message_file_check(781-908행)와 MOAI_KEYS(871행 부근), src/card/land/check.rs의 is_clean_join. 오늘의 grep 계수(2026-12-05). 개정 1은 승인됐어요(2026-12-05, Moai-Card 트레일러 조인·트레일러 줄만; approval_digest sha256:8ab28846f8be472ea6029b8bea855386061b792de1469c963717b204a75734fa, 표시값 sha256:795b795a46848a5c21d3b4fd7ec7c08c5e20bf1966edfeee078e4709dd6f1882). 개정 2는 그 위에 전수 조사(노트 12961)의 판정 오류 정정을 더한 초안이에요.

## Non-goals

- SPEC이 있는 카드의 조인은 그대로예요: `Moai-Spec: <SPEC>` 트레일러와 "merge(next-flow): <SPEC> into <branch>, head <head>" 제목은 바꾸지 않아요.
- no_spec 거절 자체는 남아요 — below-tier-2 규칙이 거절하는 카드(tier 2 판정·floor 경로)는 SPEC 없이는 조인할 수 없어요.
- 조인 커밋의 제목은 카드 번호를 담지 않아요(오늘과 같이 head만) — 카드는 트레일러로 이름돼요.
- `moai trailers` 형식 명령은 바꾸지 않아요(조인 빌더가 문자열을 직접 만들어요).
- already-clean 조인(tip이 head를 담는 경우)의 경로는 바꾸지 않아요.

## Requirements

- REQ-1: land-batch shall keep a card whose card names no SPEC when the below-tier-two rule holds and join it through a commit carrying a `Moai-Card: C-<n>` trailer naming the card beside the session and verification trailers, with the subject unchanged (`merge(next-flow): head <head> into <branch>`) — the `no_spec` drop staying only for a card the below-tier-two rule refuses. · failure: none — a card the rule refuses is dropped with its reason, so nothing unsafe joins
- REQ-2: The below-tier-two net change check shall read the changed paths from the merge base of the tip and the head to the head — the change the join actually brings beyond the tip — never the endpoint tree difference of the tip and the head, which folds the tip's own movement in reverse; every commit the head brings in is still read by its own diff. · failure: none — the per-commit read keeps the take-back case covered, so the correction removes only the miscounted range
- REQ-3: The commit-message guard shall accept a card number as the value of a `Moai-Card:` trailer line sitting in the message's last trailer paragraph, shaped `C-<digits>`, still refusing a card number anywhere else — subject, body prose, or a `Moai-Card` line split from the last paragraph (the split guard covers the new key). · failure: none — the refusal names the line and stays for prose, so the ledger keeps its rule
- REQ-4: The SPEC-linked path shall stay exact: a card that names a SPEC joins with its `Moai-Spec: <SPEC>` trailer and the trailers step of the checks still refuses its commits without the SPEC, while a no-SPEC join carries no `Moai-Spec` line. · failure: none — the existing refusals keep their words, so no SPEC binding is lost

## Acceptance

- AC-1 (REQ-1): land-batch CLI 테스트가, tip 뒤처진 SPEC 없는 카드가 `Moai-Card: C-<n>` 트레일러를 실은 조인 커밋으로 착지되는 것을 고정해요(제목은 head만, 드롭 사라짐) · verify: `cargo nextest run --offline --locked --test card -- -E 'test(card_land_batch_cli)'`
- AC-2 (REQ-3): 트레일러 가드 테스트가, 마지막 트레일러 문단의 `Moai-Card: C-<n>` 값은 받고 제목·본문의 카드 번호와 앞 문단에 갈라진 `Moai-Card` 줄은 여전히 거절하는 것을 고정해요 · verify: `cargo nextest run --offline --locked --test card -E 'test(trailer_check_cli) or test(trailer_paragraph_guard_cli)'`
- AC-3 (REQ-4): SPEC 있는 카드의 조인은 Moai-Spec을 실고, 체크의 trailers 단계가 그 SPEC 없는 커밋을 여전히 거절하는 것이 고정돼요 · verify: `cargo nextest run --offline --locked --test check_affected_trailers`
- AC-4 (REQ-1, REQ-2): floor를 만지는 자신의 변경·tier 2 판정·읽기 불가·tip 보유의 네 드롭은 오늘의 이유 그대로 유지돼요(기존 핀 4개가 그대로 녹색) · verify: AC-1의 verify에 함께 들어가요
- AC-5 (REQ-2): 오래된 base에서 갈라진 SPEC 없는 카드 하나의 깨끗한 커밋 뒤에 tip이 floor 경로를 움직였을 때, land-batch가 그 카드를 드롭하지 않고 Moai-Card 조인으로 착지하는 것(C-786의 모양)을 고정해요 · verify: AC-1의 verify에 함께 들어가요

## Scope

- `src/card/land/batch.rs`(조인 빌더·필터), `src/trailers.rs`(가드)
- `tests/card/card_land_batch_cli.rs`, `tests/trailer_check_cli.rs`, `tests/trailer_paragraph_guard_cli.rs`, `tests/check_affected_trailers.rs`
- SPEC 폴더 `.moai/specs/SPEC-20261205-land-no-spec-join/**`
- 구현 조사에서 위 목록 밖의 핀이 깨지면 그 테스트 파일을 `card scope`으로 같은 라운드에 더해요.

## Plan

1. (했어요 — 조사) no_spec 드롭은 below-tier-2 규칙이 거절할 때만 일어나요(batch.rs의 below_tier_two). 거절은 ① 카드 판정 tier 2 ② head나 head가 가져오는 커밋의 floor 경로 ③ 읽기 불가 ④ tip 보호의 네 가지예요. 오래된 base 가지의 실제 드롭 원인은 ②의 순 변경 검사가 tip..head **끝점 diff**를 쓰는 것(C-786: 커밋 하나 docs뿐인데 src/home_style.rs·src/update_tux.rs가 역방향으로 잡혀 tier 2 판정). join_message는 SPEC 없는 조인의 트레일러를 session+verified만 쓰고, 가드(message_file_check)는 메시지 전체 줄에서 카드 번호 모양을 찾아요. submit.rs:187과 check.rs:308·315의 floor_tier는 올바른 범위(base..head·parent..commit)를 쓰므로 손대지 않아요.
2. 구현: batch.rs — ① below-tier-2의 순 변경 검사를 merge_base(tip, head)..head로 고치고(끝점 diff 폐지), ② SPEC 없는 조인 트레일러에 `Moai-Card: {card}`를 더해요. trailers.rs — 마지막 트레일러 문단의 `Moai-Card: C-<digits>` 값은 카드 번호 검사에서 빼고, MOAI_KEYS에 CARD_KEY를 더해 갈라진 문단 검사를 적용해요.
3. 핀: card_land_batch_cli에 오래된 base+tip의 floor 이동 시나리오(AC-5, C-786 모양)를 더하고, 기존 드롭 핀 4개는 그대로 녹색을 유지해요. 트레일러 가드 테스트에 Moai-Card 받음·본문 거절·갈라짐 거절을 더해요. SPEC-linked 핀(check_affected_trailers)은 그대로 녹색이어야 해요.
4. `cargo fmt --all` 뒤 AC-1..5 verify를 순서대로 돌리고 결과를 기록해요.
5. READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- 가드의 면제가 넓어지면 본문 카드 번호가 새는 통로가 돼요 — 면제는 마지막 트레일러 문단의 `Moai-Card:` 줄의 `C-<digits>` 값에만, 줄 단위로 적용해요(REQ-3).
- merge-base 판정으로의 전환은 검사를 약화하지 않아요: 끝점 diff가 잡던 "가져온 커밋이 floor를 되돌리는" 사례는 커밋 단위 검사(every_commit_below_tier_two, 모듈 주석의 @cc:careful 사례)가 여전히 잡아요. 끝점 diff는 tip 자신의 움직임을 역방향으로 섞어 읽는 반면, merge-base..head와 커밋 단위 읽기는 가지가 실제 가져오는 것만 봐요.
- land-batch의 조인 커밋도 커밋-msg 가드를 지나므로, 가드와 빌더는 같은 커밋에서 함께 착지해요(순서가 바뀌면 첫 조인이 거절돼요).
- audit_gate·spec_close가 조인의 Moai-Spec을 읽는 경로는 SPEC 없는 조인에 영향이 없도록, Moai-Spec이 없는 조인의 기존 동작을 테스트로 유지해요.

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 카드 이름은 트레일러 값으로만: 조인 제목은 head만으로 유지하고 `Moai-Card: C-<n>` 트레일러를 더한다 | 커밋-msg 가드의 "제목·본문 카드 번호 거절" 규칙을 유지 · 카드 본문의 Moai-Card 트레일러 지시 | 제목에 카드 이름(별도 결정) |
| D-2 | below-tier-2의 순 변경 검사는 merge_base(tip, head)..head를 읽는다 — 끝점 diff(tip..head)는 tip 자신의 움직임을 역방향으로 섞어 오래된 base 가지를 오판하므로(C-786 실증) 판정 대상을 바로잡는 것이지 게이트를 느슨하게 하는 것이 아니에요: floor를 만지는 자신의 변경·tier 2 판정·읽기 불가·tip 보유의 드롭은 그대로고, 가져온 커밋 전수 읽기도 그대로예요 | 노트 12961의 전수 조사 · gate.rs TIER2_PREFIXES와 batch.rs below_tier_two 읽음(2026-12-05) | 끝점 diff로 되돌림(별도 결정) |
| D-3 | `Moai-Card`를 MOAI_KEYS에 더해 갈라진 문단 검사를 적용한다 | git과 리뷰 게이트는 마지막 문단의 트레일러만 읽음(SPEC-20261125-trailer-paragraph-guard) | 키 목록에서 뺌 |
| D-4 | submit.rs·land check의 floor_tier 호출(base..head·parent..commit)은 올바른 범위를 쓰므로 이 카드에서 바꾸지 않는다 | 호출부 전수(grep floor_tier)에서 범위 확인 · 이 카드의 문제는 batch.rs:194 하나 | 필요시 별도 카드 |

## Interview

- Q1: SPEC 없는 조인 커밋의 제목도 카드 이름으로 바꾸나요, 트레일러만으로 충분한가요? → A: 기본 답은 트레일러만이에요(개정 1에서 사용자 승인) — 제목의 카드 번호는 가드가 거절하는 규칙을 유지하고, 조인은 트레일러로 카드를 이름으로 해요.
- Q2: agents가 쓰는 일반 커밋에도 Moai-Card 트레일러를 허용하나요? → A: 기본 답은 이 카드 범위는 land-batch 조인 커밋이에요 — 가드는 형식상 받아들이지만, 일반 커밋의 트레일러 추가는 이 카드에서 요구하지 않아요.
- Q3: below-tier-2의 순 변경 검사를 merge-base 범위로 고치는 것(개정 2의 핵심)을 승인하시나요? 오래된 base의 깨끗한 SPEC 없는 카드(C-786·C-792·C-751·C-756 모양)가 자동 조인돼요. floor를 만지는 자체 변경·tier 2 판정 카드(C-739·C-741 모양)는 SPEC 요구가 그대로예요. → A: 기본 답은 고치는 것이에요 — 끝점 diff는 tip이 움직인 남의 변경을 가지의 변경으로 잘못 읽는 판정 오류라 게이트 약화가 아니에요.

## Result

(구현 뒤에 기록해요)
