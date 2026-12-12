---
id: SPEC-20261204-plain-terms-source
title: "번역체 용어를 원천에서 고침: Output Style 정리, rules 파일, note 거절, receipt→check result"
status: approved
revision: 1
created: 2026-12-04
branch: spec/plain-terms-source-20261204
approval: {by: user, at: 2026-12-04, basis: "리더 ANSWER(2026-12-04): 사용자가 리더 창의 선택 질문에서 \"승인: 전부\"를 골랐어요 — 옵션 (a), 슬라이스 1~4 모두(결정 노트 12775). 대상은 이 SPEC 의 개정 1이고, 리더가 같은 approval digest 를 다시 읽어 확인했어요. 승인 질문에 넣은 digest 는 이 SPEC 이 승인 전에 기록한 값이에요.", digest: "sha256:782c05de50fd60dc975c59f888e7ac46742205c608438ccda4936b8c01e8c153"}
---

# 번역체 용어를 원천에서 고침: Output Style 정리, rules 파일, note 거절, receipt→check result

## Intent

영어 receipt를 레인과 리더가 "영수증"으로 옮겨 쓰는 일이 11-27 결정(C-592 노트 10530) 뒤에도 반복됐어요(11-30 두 번, 12-04 sarah·mary·ezekiel 노트와 리더 채팅; 음차 "리시트"까지). 원인은 단어 목록이 리더 메모리에만 있어 새 세션·GLM 레인이 못 보는 것과, Output Style의 윤문 원칙이 스타일을 고른 세션에만 적용되는 것이에요(사용자 지적 2026-12-04, "AI번역체 인데???"). 사용자 결정(노트 12727·12728): 영어 원문의 고유 용어를 평이한 말로 바꾸고, 윤문 원칙은 install이 만드는 rules 파일 한 곳에 두고, Output Style에서는 빼고, 단어 목록은 안내 문서가 아니라 노트 검사와 테스트에 둬요. 읽는 사람은 모든 세션·레인과 `moai card note`를 쓰는 사람이에요.

## Docs

`moai card note`가 한국어 본문에 번역체(영수증·리시트·시험·착지·원장·감사·수리·조각·지문)를 담으면 거절하며 대체어(체크 결과·테스트·랜딩·레저·리뷰·수정·슬라이스·다이제스트)를 알려 줘요. Output Style의 Voice는 언어(해요체)·코드 그대로·시간 추정 금지 줄만 남고, 윤문 원칙은 rules 파일(rules/moai.md 템플릿)에서만 읽혀요. `moai update`의 영어 안내는 receipt 대신 check result를 말해요. 예: 체크 결과가 `result=PASS`일 때만 랜딩이 진행돼요. 이 변화는 `/moai update`의 체크 결과 절차 문서와 함께 읽어요.

## Non-goals

- audit→review 영어 이름 바꾸기는 이 카드에 없어요(C-593과 맞춰 별도로 진행해요, 결정 12727).
- 코드 식별자(모듈·함수·파일 이름의 receipts_dir, run_receipt 등)는 바꾸지 않아요 — 사용자가 보는 문장만 바꿔요.
- CLAUDE.md는 바꾸지 않아요 — 단어 목록을 안내 문서에 넣지 않는 11-27 결정을 노트 12727이 유지했어요.
- 이미 올라간 노트는 고치지 않아요(append-only).

## Requirements

- REQ-1: The output style template's Voice section shall keep only the language line, the verbatim-code line and the no-time-estimates line, never the local-wording, polish or gloss lines. · failure: none — the principles move to the rules template (REQ-2), so a reader loses no guidance
- REQ-2: The rules template that install renders into rules/moai.md shall carry the wording principles — the local wording, no translationese, the gloss rule — exactly once. · failure: none — the template change is pinned by the rendered-output tests
- REQ-3: The card note command shall refuse a Korean body that carries a banned literal coinage, naming its replacement word; the banned list (영수증, 리시트, 시험, 착지, 원장, 감사, 수리, 조각, 지문 with the replacements 체크 결과, 테스트, 랜딩, 레저, 리뷰, 수정, 슬라이스, 다이제스트) lives in one file pinned by a test; the same refusal covers card add and criterion bodies; English bodies and protocol lines stay exempt. · failure: none — a refusal names the fix, so nothing is blocked without a way out
- REQ-4: The product's user-facing English prose shall say check result instead of receipt — command answers, help text and skill guidance; code identifiers stay unchanged. · failure: none — the identifiers a user never reads are out of this card
- REQ-5: The READY shall record the number of recent notes (the newest 300) whose body carries a banned literal, read before and after the change with sqlite3 on a read-only URI. · failure: none — the count is a measurement, not a gate

## Acceptance

- AC-1 (REQ-1, REQ-2): 렌더 골든(render-9·render-10)과 소유 시험이 세 줄이 빠진 Output Style과 원칙을 실은 rules 템플릿을 고정한다 · verify: `cargo nextest run --offline --locked --test home_style_ownership_cli`
- AC-2 (REQ-3): 한국어 본문의 영수증·리시트·시험이 담긴 note가 대체어를 이름하며 거절되고, 영어 본문과 프로토콜 줄은 통과한다 · verify: `cargo nextest run --offline --locked --test card_note_terms_cli`
- AC-3 (REQ-4): update의 사용자 facing 문장과 스킬 안내가 check result를 말한다 · verify: `cargo nextest run --offline --locked --test update_run_receipt_cli`
- AC-4 (REQ-5): 최근 300개 노트의 전/후 집계가 SPEC Result에 기록된다 · manual: sqlite3 read-only URI로 card_note를 세어 두 수를 Result에 적는다

## Scope

- write: `skills/moai/references/home`(그 안의 `output-style.md`와 `routing.md`)
- read-only: `skills/moai/workflows/update.md`, `src/ledger/**`
- forbidden: `CLAUDE.md`, `src/card/guard.rs`
- line-lease: `skills/moai/references/source-manifest.json`, `skills/moai/workflows/update.md`

## Plan

1. 조사(했어요): output-style Voice 줄·핀 지도(git grep at 1552d49995 — 골든 render-9·10, ownership 시험, update_tux 픽스처, e2e, 매니페스트), receipt 분포(src/update.rs 213·extra_skill 87·run_receipt 19·workflows 36), note 거절 자리(src/card/work.rs:330 note, card add·criterion), 전 수치(최근 노트 12,769개 중 금지어 5,237개 — 최근 300개 기준은 구현 시 다시 잼).
2. 승인 뒤 슬라이스 1: output-style 세 줄 제거 + routing.md 원칙 추가 + 골든·소유 시험 갱신(MOAI_HELP_GOLDEN_WRITE 계열 재생성은 lease 아래).
3. 슬라이스 2: 금지어 목록 파일 + note·add·criterion 거절 + card_note_terms_cli 테스트(RED 먼저).
4. 슬라이스 3: receipt→check result 사용자 facing 문자열·스킬 문장(핀 시험 갱신 포함).
5. 슬라이스 4: 전/후 집계(최근 300 노트)를 SPEC Result에 기록, moai tdd 사이클, `moai check affected --card`, READY.

## Risks

- receipt 이름 바꾸기는 핀 시험 여럿을 깨뜨려요(update_run_receipt_cli·update.md 문자열 핀·help 골든) — 같은 세대의 card scope 확장 사유로 기록하고 이어 붙여요(C-720·C-721 전례).
- update.md는 바이트 한도가 핀된 문서예요 — 문장 교체가 한도를 넘기면 줄여 써요(의미 보존).
- 거절 검사가 영어 본문의 프로토콜 줄(AUDIT … verdict:, LANE-READY-INTEGRATION)을 건드리지 않도록, 검사는 한국어 본문에서만 금지어를 찾아요.
- Output Style 제거 줄이 설치본 사용자에게 즉시 반영되지 않아요(moai update 재설치 몫) — 랜딩 뒤 리더의 스킬 동기화 절차가 있어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 세 줄(현지 용어·윤문·gloss)은 Output Style에서 빼고 rules 템플릿 한 곳에만 둔다 | 노트 12728(사용자 "이미 Output Style에 있는건 제거하고 ruels에서 다루자") | 줄 복원(별도 결정) |
| D-2 | 이 카드의 영어 이름 바꾸기는 receipt→check result로 한정한다; audit→review는 C-593, 코드 식별자는 유지 | 노트 12727의 "등"을 사용자 지적 용어로 우선 적용 · 규모(213+87처) | 다음 카드로 용어 확대 |
| D-3 | 금지 목록은 src 한 파일에 두고 테스트로 고정한다; 안내 문서에는 넣지 않는다; 리시트를 목록에 넣는다 | 노트 12727(3)·12726 | 목록 파일 위치 변경(별도 결정) |
| D-4 | 전/후 집계는 최근 300개 노트 기준으로 sqlite3(read-only URI)로 잰다 | 재현 가능한 측정 · 노트 12727(3)의 테스트·검사 한정 원칙 | 기간 창 조정 |

## Interview

- Q1: 단어 목록을 CLAUDE.md에 넣으면 모든 세션이 보는데 왜 안 넣나요? → A: 사용자가 11-27에 안내 문서에 목록을 넣지 않기로 정했고 노트 12727이 그것을 유지했어요. 목록은 note 거절 검사와 테스트가 대신 모든 자리에서 지켜줘요.

## Result

- AC-1: met — home_style_ownership_cli 13/13 통과: AC-10 반전 핀이 Output Style에서 세 문장의 부재와 rules 템플릿(routing.md)에서 원칙의 존재를 고정하고, render-11 픽스처(이전 렌더 sha256 4dca32a4…11f)와 새 핀(6b651b93…f05)이 EARLIER_RENDERS·RENDERS·D-4 목록에 11번째로 추가됐어요.
- AC-2: met — card_cli의 plain_terms_refusal_names_the_replacement_word가 note·add body·add --ac 세 표면에서 영수증·리시트·시험 거절과 대체어(체크 결과·테스트) 명명을 관찰하고, 영어 본문 통과를 관찰해요. 가드 뮤턴트(note 배선의 거절 제거) exit 100.
- AC-3: not met — 조사 결과 승인 scope(src/update·update 가족) 안의 "receipt"은 run-record·revert-token 개념이고, 카드 본문이 명시한 체크 결과 receipt의 영어 원문은 src/check_affected.rs·READY 게이트·flows(바이트 한도 핀)에 있어 scope 밖이에요. 사용자 결정(노트 12821): C-749로 분리(실제 대상을 scope로) — 갭 줄: C-749로 분리(사용자 결정).
- AC-4: met — sqlite3(read-only URI) card_note 집계: 최근 300개 노트(12524..12823) 중 금지어 140개, 직전 300개(12224..12523) 중 158개. 거절 화면은 이 카드 이후 새 노트에만 적용되므로 감소는 새 노트가 쌓이면서 진행돼요.
