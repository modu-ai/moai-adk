---
id: SPEC-20261211-review-guide-order
title: "The review guide has the reviewer read the facts and write findings before the author's narrative"
status: approved
revision: 1
created: 2026-12-11
approval:
  by: user
  at: 2026-12-11
  basis: "사용자 선택(리더 채팅 질문 'SPEC 승인' → 승인), 결정 로그 235, 카드 노트 14585: head 2649de42cb5b4dba52b96c0b5f928b6fef5e0ff3"
  digest: sha256:2ab5e64862a5a0cc9cc84eb3801252fa6c2e9e9a7c2a7e732183d597a04e409c
---

# The review guide has the reviewer read the facts and write findings before the author's narrative

## Intent

리뷰어가 제출 노트(READY)의 저자 서술을 다른 자료와 함께 먼저 읽으면 앞선 단정에 끌려 결함을 놓쳐요(연구: arXiv:2603.18740 표 II, arXiv:2608.25869; Claude Code 모범 사례는 리뷰어가 저자의 추론을 안 봤기를 권해요). 이 SPEC은 리뷰 지침이 사실(카드 기준 → SPEC → diff → 검사 결과 요약 줄)을 먼저 읽고 소견 목록을 적은 뒤에 저자 서술을 읽게 하고, 리더의 리뷰 지시문에서 원인 설명을 빼고, 보안 경로를 만지는 카드에 보안 질문 목록을 붙여요. 세션 분리와 '카드를 잡은 적 없는 세션' 규칙은 그대로예요.

## Docs

리뷰어에게: 먼저 기준·SPEC·diff·검사 결과를 읽고 소견을 적어요. 그다음에 READY 노트의 설명을 읽어요. 판정 증거에 "소견을 먼저 적었음"과 찾은 결함 수를 적어요. 보안 경로를 만지는 카드는 다섯 보안 질문을 훑어요. 리더에게: 리뷰 지시문은 head, base, 제출 노트 번호, 수신증 폴더, 테스트 상한만 적어요. 상세 절차는 `workflows/audit.md`에 있고 참조 파일은 압축 단락과 가리키는 줄만 가져요(핀 상한 8192바이트 유지).

## Non-goals

- 판정 형식, 네 가지 FAIL 종류, tier 규칙, 세션 분리 규칙은 바뀌지 않아요.
- 코드, 테스트, 게이트, 8192바이트 핀 상한은 바뀌지 않아요.
- 보안 경로 목록을 코드로 강제하지 않아요(리뷰어가 읽는 질문 목록이에요).

## Requirements

- REQ-1: When a reviewer starts a review, the review guide shall have the reviewer read the card criteria, the SPEC, the diff and the check result summary line first, write the findings list, and only then read the author's READY explanation · failure: none — the guide is read by sessions, not enforced by code.
- REQ-2 (REQ-1): The review guide shall have the verdict evidence state that the findings were written first and the number of findings found.
- REQ-3: When the leader sends a review dispatch, the dispatch form shall list only the head, the base, the submission note number, the receipt folder and the test caps, with no cause explanation or expected result from the leader or the author · failure: none — the form is read by sessions, not enforced by code.
- REQ-4: When a card touches a security path, the review guide shall give the reviewer a security question list: input trust, credential exposure, deletion, privilege escalation and gate bypass; a yes answer is a `security` finding with file and line · failure: none — the list is read by sessions, not enforced by code.
- REQ-5: The review guide body shall live in `skills/moai/workflows/audit.md`, while `references/audit.md` and `references/flows/next-flow.md` keep one compressed paragraph and a pointer line each, within the 8192-byte pin.
- REQ-6: When the skill text ships, it shall carry no card-number citation and `references/audit.md` names the real section of `workflows/audit.md` · failure: none — `skill_text_citations` pins the citation rule.

## Acceptance

- AC-1 (REQ-1, REQ-2): `workflows/audit.md` step "Find." and `references/audit.md` "Review order" state the order and the evidence line · verify: `rg -n "findings came first|Review order" skills/moai/workflows/audit.md skills/moai/references/audit.md`
- AC-2 (REQ-3): the dispatch paragraph of `flows/next-flow.md` lists the five fields and says no cause or expected result is carried · verify: `rg -n "Review dispatch" skills/moai/references/flows/next-flow.md`
- AC-3 (REQ-4): `workflows/audit.md` has a "Security sweep" section with the security path list and the five questions; `references/audit.md` points to it · verify: `rg -n "Security sweep" skills/moai/workflows/audit.md skills/moai/references/audit.md`
- AC-4 (REQ-5): both reference files are at most 8192 bytes and the pinning tests pass · verify: `cargo nextest run --locked --offline --test next_flow_skill_scan --test skill_text_citations --test audit_text_facts --test skill_text_fixtures --test lane_completion_handshake --test leader_route --test lane_team_names`
- AC-5 (REQ-6): the source manifest sha256 matches the changed skill files and the card check passes · verify: `moai skill-manifest write --dir .` reads back unchanged, and `moai check affected --card <base>..<head>` is PASS

## Scope

- write: `.moai/specs/SPEC-20261211-review-guide-order/spec.md`, `skills/moai/references/audit.md`, `skills/moai/references/flows/next-flow.md`, `skills/moai/references/source-manifest.json`, `skills/moai/workflows/audit.md`
- forbidden: `src/`, `CLAUDE.md`, `.moai/project.yaml`

## Plan

1. 이미 커밋된 `references/audit.md`·`next-flow.md` 변경에 이어, `workflows/audit.md`에 리뷰 순서 문장과 보안 점검 절을 넣고 참조 파일은 압축 단락과 가리키는 줄만 남겨요(작업 중인 수정이 이 상태예요).
2. 핀 테스트(`next_flow_skill_scan`, `skill_text_citations`, `audit_text_facts`, `skill_text_fixtures` 등)를 돌려 고정 문장이 그대로인지 확인해요.
3. 소스 매니페스트를 갱신하고 `cargo fmt --all` 뒤 커밋, `check affected --card`, SPEC Result, submit이에요. 승인 전에는 submit하지 않아요.

## Risks

- 참조 파일 크기가 핀 상한에 매우 가까워요(여유가 수십 바이트) — 이후 편집은 같은 핀을 다시 확인해야 해요.
- `workflows/audit.md`는 tier 2 하한 경로예요: 독립 풀 감사(다른 세션)가 필요해요.

## Interview

- none: 길 A와 쓰기 범위 확대는 리더 결정 14181(결정 131, 2026-12-10)이 정했어요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | 리뷰 지침 본문은 `workflows/audit.md`에 두고 참조 파일은 압축 단락과 가리키는 줄만 둬요 | 리더 결정 14181(길 A), 8192바이트 핀 유지 | 본문을 참조 파일로 되돌려요(핀 상한 변경 카드가 먼저 필요해요) |
| D-2 | 출하 스킬 텍스트의 카드 번호 인용을 없애고 3행의 절 이름을 Procedure로 맞춰요 | 리더 결정 14181, `skill_text_citations` 핀 | 인용을 되살려요 |
| D-3 | 보안 질문은 코드로 강제하지 않고 리뷰어가 읽는 목록으로만 둬요 | 카드 기준 3 | 게이트 카드로 격상해요 |

## Result

- 이 슬라이스는 리더의 요청(합류 검사 FAIL: `lane_completion_handshake`가 고정한 문장 6개가 `next-flow.md`에서 빠졌어요)으로 통합 팁 `654737c5c25e66799098891821b179aa96ecf3cb`에서 다시 잘랐어요(브랜치 `card/review-guide-order-20261212`). 이전 브랜치 `card/review-guide-order-20261210`의 순 변경(base `eb1ae256d383`..`a6d9787e8914`)을 한 번에 적용하고, 충돌한 `audit.md` 층 목록과 `next-flow.md`는 팁 쪽 문장을 그대로 두었어요. `next-flow.md`의 레인·완료 메시지·전환·마지막 흐름 절은 팁의 문장을 그대로 두고(`lane_completion_handshake`가 고정한 문장 16개를 `rg -F`로 확인했어요), 검토 지시문 절만 더했어요. 8192바이트 핀 안에 들이려고 테스트가 고정하지 않은 규칙·랜딩 불릿을 줄였어요.
- AC-1: met — `workflows/audit.md` 5단계(`Find.`)에 순서 문장과 증거 줄("findings came first", 결함 수)이 있고, `references/audit.md`의 `## Review order`가 같은 순서를 압축해 적어요. `rg -n "findings came first|Review order" …`가 두 파일에서 줄을 찾아요.
- AC-2: met — `flows/next-flow.md`의 `### Review dispatch (leader to auditor)`가 head·base·제출 노트·수신증 폴더·테스트 상한만 적고 원인 설명·기대 결과는 싣지 않는다고 적어요.
- AC-3: met — `workflows/audit.md`에 `## Security sweep`(보안 경로 목록과 다섯 질문: 입력 신뢰, 자격 증명 노출, 삭제, 권한 상승, 게이트 우회)이 있고, `references/audit.md`의 `## Review order`가 그 절을 가리켜요.
- AC-4: met — 크기: `references/audit.md` 8188바이트(핀 8192), `flows/next-flow.md` 8162바이트(핀 8192). 핀 테스트(`next_flow_skill_scan`, `skill_text_citations`, `audit_text_facts`, `skill_text_fixtures`, `lane_completion_handshake`, `leader_route`, `lane_team_names`)는 아래 검사 결과에서 확인해요.
- AC-5: 소스 매니페스트의 세 파일 sha256을 새 내용으로 갱신했어요(줄 잠금 아래에서). 검사 결과는 이 커밋의 카드 체크 요약을 READY 노트가 인용해요.
- 과정: 이전 슬라이스의 카드 검사가 계약 테스트를 선택하지 않아(`card_by=none`) 합류 검사에서야 `lane_completion_handshake` 실패가 드러났어요. 이번에는 그 테스트와 `leader_route`, `next_flow_skill_scan`, `lane_team_names`를 이름으로 검사에 더해요.
- 남은 것: tier 2(`skills/moai/workflows/audit.md`) 변경이라 다른 세션의 전체 리뷰가 필요하고, 스킬 사본 동기화는 랜딩 때 리더의 몫이에요.
