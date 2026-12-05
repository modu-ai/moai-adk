---
id: SPEC-20261205-land-no-spec-join
title: "SPEC 없는 카드의 land-batch 조인이 카드를 이름으로: Moai-Card 트레일러"
status: approved
revision: 1
created: 2026-12-05
branch: spec/land-no-spec-join-20261205
approval: {by: user, at: 2026-12-05, basis: "리더 ANSWER(2026-12-05): 사용자가 두 가지를 승인했어요 — ① Moai-Card 트레일러 조인 방식 승인(추천), ② 카드 번호는 트레일러 줄에만(추천), 제목은 head만. 리더가 승인 질문에 넣은 다이제스트를 다시 읽어 대조했어요 — 표시값(파일 sha256) sha256:795b795a46848a5c21d3b4fd7ec7c08c5e20bf1966edfeee078e4709dd6f1882 이고, 아래 digest 는 같은 개정 1 내용의 ledger 기록값인 approval_digest(spec show, approval@2)예요.", digest: "sha256:8ab28846f8be472ea6029b8bea855386061b792de1469c963717b204a75734fa"}
---

# SPEC 없는 카드의 land-batch 조인이 카드를 이름으로: Moai-Card 트레일러

## Intent

land-batch는 SPEC이 없는 카드의 head가 tip을 첫 부모로 갖지 않으면 "no_spec: the card names no SPEC, so its join commit cannot name one"으로 그 카드를 빼요(C-741, C-739에서 두 번, 오늘은 C-786·C-792·C-751·C-739·C-756 다섯 장이 리더 수동 조인 중). 원인은 조인 커밋이 SPEC으로 이름 지어지는 규칙과, 커밋 메시지의 카드 번호를 전부 거절하는 커밋-msg 가드예요. 원천 수정: SPEC이 없는 카드의 조인 커밋은 `Moai-Card: C-<n>` 트레일러로 카드를 이름으로 하고, 가드는 트레일러 값으로 쓰인 카드 번호를 받아들이되 본문·제목의 카드 번호는 그대로 거절해요. 읽는 사람은 랜딩을 하는 리더와 land-batch를 돌리는 세션, 커밋-msg 가드가 잡는 모든 커밋이에요. 아직 조인이 어려워 수동 조인 중인 다섯 장은 이 카드가 착지하면 조인 가능해요(이미 감사된 head이므로 재검토 없이).

## Docs

카드 본문(docs/later.md 2026-12-05 줄의 원인 기록). src/card/land/batch.rs의 no_spec 거절(156행 부근)과 join_message·trailers(361-397행), src/trailers.rs의 card_number_findings·message_file_check(781-908행)와 MOAI_KEYS(871행 부근), src/card/land/check.rs의 is_clean_join. 오늘의 grep 계수(2026-12-05).

## Non-goals

- SPEC이 있는 카드의 조인은 그대로예요: `Moai-Spec: <SPEC>` 트레일러와 "merge(next-flow): <SPEC> into <branch>, head <head>" 제목은 바꾸지 않아요.
- no_spec 거절 자체는 남아요 — below-tier-2 규칙이 거절하는 카드(tier 2 판정·floor 경로)는 SPEC 없이는 조인할 수 없어요.
- 조인 커밋의 제목은 카드 번호를 담지 않아요(오늘과 같이 head만) — 카드는 트레일러로 이름돼요.
- `moai trailers` 형식 명령은 바꾸지 않아요(조인 빌더가 문자열을 직접 만들어요).
- already-clean 조인(tip이 head를 담는 경우)의 경로는 바꾸지 않아요.

## Requirements

- REQ-1: land-batch shall keep a card whose card names no SPEC when the below-tier-two rule holds and join it through a commit carrying a `Moai-Card: C-<n>` trailer naming the card beside the session and verification trailers, with the subject unchanged (`merge(next-flow): head <head> into <branch>`) — the `no_spec` drop staying only for a card the below-tier-two rule refuses. · failure: none — a card the rule refuses is dropped with its reason, so nothing unsafe joins
- REQ-2: The commit-message guard shall accept a card number as the value of a `Moai-Card:` trailer line sitting in the message's last trailer paragraph, shaped `C-<digits>`, still refusing a card number anywhere else — subject, body prose, or a `Moai-Card` line split from the last paragraph (the split guard covers the new key). · failure: none — the refusal names the line and stays for prose, so the ledger keeps its rule
- REQ-3: The SPEC-linked path shall stay exact: a card that names a SPEC joins with its `Moai-Spec: <SPEC>` trailer and the trailers step of the checks still refuses its commits without the SPEC, while a no-SPEC join carries no `Moai-Spec` line. · failure: none — the existing refusals keep their words, so no SPEC binding is lost

## Acceptance

- AC-1 (REQ-1): land-batch CLI 테스트가, tip 뒤처진 SPEC 없는 카드가 `Moai-Card: C-<n>` 트레일러를 실은 조인 커밋으로 착지되는 것을 고정해요(제목은 head만, 드롭 사라짐) · verify: `cargo nextest run --offline --locked --test card -- -E 'test(card_land_batch_cli)'`
- AC-2 (REQ-2): 트레일러 가드 테스트가, 마지막 트레일러 문단의 `Moai-Card: C-<n>` 값은 받고 제목·본문의 카드 번호와 앞 문단에 갈라진 `Moai-Card` 줄은 여전히 거절하는 것을 고정해요 · verify: `cargo nextest run --offline --locked --test trailer_check_cli --test trailer_paragraph_guard_cli`
- AC-3 (REQ-3): SPEC 있는 카드의 조인은 Moai-Spec을 실고, 체크의 trailers 단계가 그 SPEC 없는 커밋을 여전히 거절하는 것이 고정돼요 · verify: `cargo nextest run --offline --locked --test check_affected_trailers`
- AC-4 (REQ-1): 아래 tier-2 규칙이 거절하는 SPEC 없는 카드는 오늘의 이유 그대로 no_spec으로 드롭돼요 · verify: AC-1의 테스트 파일에서 같은 규칙의 드롭 사례를 함께 고정해요

## Scope

- `src/card/land/batch.rs`(조인 빌더·필터), `src/trailers.rs`(가드)
- `tests/card/card_land_batch_cli.rs`, `tests/trailer_check_cli.rs`, `tests/trailer_paragraph_guard_cli.rs`, `tests/check_affected_trailers.rs`
- SPEC 폴더 `.moai/specs/SPEC-20261205-land-no-spec-join/**`
- 구현 조사에서 위 목록 밖의 핀이 깨지면 그 테스트 파일을 `card scope`으로 같은 라운드에 더해요.

## Plan

1. (했어요 — 조사) no_spec 거절은 batch.rs 156행 부근, below-tier-2 통과 시 이미 kept(조인 가능)예요 — 오늘의 드롭은 below-tier-2가 거절할 때만이 아니라 이 규칙이 처음 들어온 뒤의 동작이에요. join_message는 SPEC 없는 조인의 제목을 head만으로 쓰고 트레일러는 session+verified뿐이에요. 가드(message_file_check)는 메시지 전체 줄에서 카드 번호 모양을 찾아요.
2. 구현: batch.rs — SPEC 없는 조인의 트레일러에 `Moai-Card: {card}`를 더하고(CARD 상수), join_message의 None 가지가 카드를 이름으로 해요. trailers.rs — 마지막 트레일러 문단의 `Moai-Card: C-<digits>` 값은 카드 번호 검사에서 빼고, MOAI_KEYS에 CARD_KEY를 더해 갈라진 문단 검사를 적용해요.
3. 핀: card_land_batch_cli의 no_spec 테스트를 유지-조인으로 고치고, 트레일러 가드 테스트에 Moai-Card 받음·본문 거절·갈라짐 거절 세 사례를 더해요. SPEC-linked 경로의 기존 핀(check_affected_trailers)은 그대로 녹색이어야 해요.
4. `cargo fmt --all` 뒤 AC-1..4 verify를 순서대로 돌리고 결과를 기록해요.
5. READY에서 `moai check affected --card <base>..<head>`를 감싸지 않고 한 번 돌려요.

## Risks

- 가드의 면제가 넓어지면 본문 카드 번호가 새는 통로가 돼요 — 면제는 마지막 트레일러 문단의 `Moai-Card:` 줄의 `C-<digits>` 값에만, 줄 단위로 적용해요(REQ-2).
- land-batch의 조인 커밋도 커밋-msg 가드를 지나므로, 가드와 빌더는 같은 커밋에서 함께 착지해요(순서가 바뀌면 첫 조인이 거절돼요).
- audit_gate·spec_close가 조인의 Moai-Spec을 읽는 경로는 SPEC 없는 조인에 영향이 없도록, Moai-Spec이 없는 조인의 기존 동작을 테스트로 유지해요.

## Decisions

| 결정 | 내용 | 근거 | 되돌리기 |
| --- | --- | --- | --- |
| D-1 | 카드 이름은 트레일러 값으로만: 조인 제목은 head만으로 유지하고 `Moai-Card: C-<n>` 트레일러를 더한다 | 커밋-msg 가드의 "제목·본문 카드 번호 거절" 규칙을 유지 · 카드 본문의 Moai-Card 트레일러 지시 | 제목에 카드 이름(별도 결정) |
| D-2 | no_spec 드롭은 below-tier-2 거절에만 남긴다 | tier 2 floor 경로·판정은 SPEC 없이 조인할 수 없음(기존 규칙) | 드롭 폐지(별도 결정) |
| D-3 | `Moai-Card`를 MOAI_KEYS에 더해 갈라진 문단 검사를 적용한다 | git과 감사 게이트는 마지막 문단의 트레일러만 읽음(SPEC-20261125-trailer-paragraph-guard) | 키 목록에서 뺌 |

## Interview

- Q1: SPEC 없는 조인 커밋의 제목도 카드 이름으로 바꾸나요, 트레일러만으로 충분한가요? → A: 기본 답은 트레일러만이에요 — 제목의 카드 번호는 가드가 거절하는 규칙을 유지하고, 조인은 트레일러로 카드를 이름으로 해요.
- Q2: agents가 쓰는 일반 커밋에도 Moai-Card 트레일러를 허용하나요? → A: 기본 답은 이 카드 범위는 land-batch 조인 커밋이에요 — 가드는 형식상 받아들이지만, 일반 커밋의 트레일러 추가는 이 카드에서 요구하지 않아요.

## Result

(구현 뒤에 기록해요)
