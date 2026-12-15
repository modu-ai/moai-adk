---
id: SPEC-20261215-next-flow-solo-definition
title: "NeXT-Flow는 1인 흐름이고 팀은 그 위에 GitHub Flow를 쓴다고 문서에 적어요"
status: approved
revision: 1
approval: {by: user, at: 2026-12-15, basis: "사용자 선택(리더 채팅, D-1~D-6 그대로 승인; 리더 USER-DECISION 노트 15351, 결정 로그 351, 2026-12-15 12:11 KST)", digest: "sha256:51699539771ec37293677416c81778e48d0e492e0ccca9ebe2d83070e51783dd"}
created: 2026-12-15
---

# NeXT-Flow는 1인 흐름이고 팀은 그 위에 GitHub Flow를 쓴다고 문서에 적어요

## Intent

사용자 결정 2026-12-14(결정 333)은 NeXT-Flow를 "1인 개발자의 에이전트 병렬 세션 격리 개발 흐름"(개인 층)으로 정했어요. 팀 통합은 그 위에 GitHub Flow(또는 팀이 쓰는 git-flow)를 써요. 개인 통합 브랜치에서 `main`으로 PR을 열고, 사람이 리뷰하고, 머지해요. 카드 장부는 개인 로컬 도구라 공유하지 않고, 공유하는 것은 SPEC(`.moai/specs`), 코드, PR 리뷰예요.

지금 흐름 원문과 용어집은 "people and agents build one product side by side"라고 적어 팀 협업 도구처럼 읽히고, 팀이 무엇을 써야 하는지 말하지 않아요. 이 SPEC은 흐름 원문, README 네 언어, 문서 사이트에 두 층의 구분을 적어요.

## Docs

- `skills/moai/references/flows/next-flow.md` 첫머리: 정의 한 줄과 두 층 표.
- README 네 언어: 혼자일 때와 팀일 때 절.
- 문서 사이트 네 언어의 `concepts/agentic-git-flow`, `index`, `start/quickstart`: 같은 절.
- 용어집 네 언어: NeXT 항목의 팀 협업 문구 수정.

## Interview

- none: 결정 333과 카드 C-1087이 범위를 정해요. 남은 선택은 Decisions에 있고 승인 때 함께 물어요.

## Non-goals

- 제품 동작 변경(랜딩, 보호 훅, `remote_copy`, 장부 공유).
- 팀 머지 뒤 `main`을 개인 통합 브랜치로 되가져오는 절차의 정의.
- PR을 만드는 명령 추가.
- NeXT라는 이름, 흐름 이름, `work_flow.flow` 값 변경.
- 릴리스 흐름 설명의 갱신.
- 이미 stale인 번역 페이지를 따라잡는 일.

## Requirements

- REQ-1: The flow reference shall state, before its first `##` heading, that NeXT-Flow is one developer's flow for isolated parallel agent sessions, and carry a table of two layers: personal (cards, worktrees, landing on the local integration branch) and team (GitHub Flow or the team's git-flow: pull request from the integration branch, human review, merge).
- REQ-2: The table or its paragraph shall say that the card ledger is not shared and that the team shares SPECs, code and pull request reviews.
- REQ-3: The shipped text and the documentation pages shall not say that the flow has people and agents building one product side by side.
- REQ-4: The four READMEs shall each carry one `##` section on working alone and in a team, at the same position, with the same content.
- REQ-5: The pages `concepts/agentic-git-flow`, `index` and `start/quickstart` shall carry that section in all four languages, with links that stay in their own language.
- REQ-6: A sentence that limits pull requests or GitHub to releases shall say that it speaks of NeXT-Flow itself, not of the team layer.
- REQ-7: The flow reference shall stay within 8192 bytes and keep every sentence the tests pin.
- REQ-8: The documentation shall not promise a way to bring `main` back into the integration branch, nor a command that opens a pull request.

## Acceptance

- AC-1 (REQ-1, REQ-2): 흐름 원문의 첫머리에 정의와 표가 있어요 · verify: `awk '/^## /{exit} {print}' skills/moai/references/flows/next-flow.md | grep -cE 'one developer|^\| (Personal|Team)'` 결과가 3 이상이고 감사자가 첫머리를 읽어요
- AC-2 (REQ-7): 흐름 원문이 크기 한도와 고정 문장을 지켜요 · verify: `cargo nextest run --offline --locked --test next_flow_skill_scan --test lane_team_names --test lane_completion_handshake --test flow_name_scan --test audit_reads_by_object_id`
- AC-3 (REQ-3): 옛 문장이 없어요 · verify: `! grep -rn 'one product side by side' skills docs-site/src/content/docs` 이고 감사자가 ko, ja, zh 용어집 줄을 읽어요
- AC-4 (REQ-4): README 네 언어가 같은 틀이고 절이 있어요 · verify: `moai docs-sync | jq -e '[.result.problems[] | select(.path | startswith("README"))] | length == 0'` 그리고 `grep -nE '^## (Alone or in a team|혼자일 때와 팀일 때|ひとりのときとチームのとき|单人与团队)$' README.md README.ko.md README.ja.md README.zh.md` 가 파일마다 한 줄
- AC-5 (REQ-4): README 테스트가 통과해요 · verify: `cargo nextest run --offline --locked --test docs_scans --test docs_installer_paths --test claude_md_layout_scan --test docs_sync_cli`
- AC-6 (REQ-5): 언어마다 세 페이지에 절이 있고 번역 링크가 자기 언어를 가리켜요 · verify: `grep -rlE '^## (Alone or in a team|혼자일 때와 팀일 때|ひとりのときとチームのとき|单人与团队)$' docs-site/src/content/docs | wc -l` 가 12 이고 `cargo nextest run --offline --locked --test docs_site_rules`
- AC-7 (REQ-5): 고친 세 페이지의 번역이 fresh로 찍혀요 · verify: `moai docs-sync | jq -e '[.result.problems[] | select(.path | test("index|quickstart|agentic-git-flow"))] | length == 0'`
- AC-8 (REQ-5): 사이트가 빌드돼요 · verify: `npm --prefix docs-site ci && npm --prefix docs-site run build` (Node 24)
- AC-9 (REQ-6, REQ-8): 릴리스 한정 문장이 한정되고 새 약속이 없어요 · verify: 감사자가 `git diff 7c91c15ad0..<head>`를 읽어요

## Scope

- write: `.moai/specs/SPEC-20261215-next-flow-solo-definition/spec.md`
- write: `skills/moai/references/flows/next-flow.md`
- write: `README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`
- write: `docs-site/src/content/docs/{,ko/,ja/,zh/}{index.md,start/quickstart.md,concepts/agentic-git-flow.md,help/glossary.md}`
- read-only: `tests/`, `skills/moai/references/source-manifest.json`, `docs-site/astro.config.mjs`
- forbidden: `src/`, 테스트의 바이트 한도, `CLAUDE.md`, 다른 문서 페이지

## Plan

1. `next-flow.md`: 고정되지 않은 문장을 줄이고 정의와 표를 넣어요.
2. README 네 언어에 절을 넣고 릴리스 한정 문장을 고쳐요.
3. 영어 문서 페이지를 고쳐요.
4. 번역 페이지를 고치고 `docs-stamp`를 해요.
5. 검증 명령을 적힌 그대로 실행해요.

## Risks

- `next-flow.md`를 고치는 랜딩 전 카드(C-930, C-934, C-960, C-1075)와 바이트와 문장이 겹쳐요. 현재 8181바이트라 여유가 11바이트예요. 뒤에 랜딩하는 쪽이 조인에서 AC-2를 다시 확인해야 해요.
- 상한에 맞추려고 문장을 줄이다가 규칙의 뜻이 바뀔 수 있어요. 규칙은 지우지 않고 표현만 줄이며, 감사자가 줄인 문장을 앞뒤로 비교해요.
- C-1066(review, held)이 문서 사이트의 같은 페이지를 고쳐요. 조인에서 다시 확인해요.
- 개인 통합 브랜치에서 PR을 열려면 원격에 올려야 하는데 `remote_copy`는 기본으로 꺼져 있어요.
- 팀 PR이 머지된 뒤 개인 통합 브랜치를 맞추는 절차가 없고, 보호 훅은 손으로 하는 이동을 거부해요.

## Decisions

| Id | Decision | Basis | Undo |
| --- | --- | --- | --- |
| D-1 | `next-flow.md`의 상한은 올리지 않고 기존 문장을 줄여요. | 상한은 테스트가 고정한 게이트예요. | 상한을 올리는 별도 SPEC |
| D-2 | 용어집 네 언어도 고쳐요. 번역 용어집 3쪽은 도장을 찍지 않아요. | 같은 모순 문장이 있고, 이미 stale이라 도장을 찍으면 거짓 fresh가 돼요. | 용어집 변경만 되돌려요 |
| D-3 | 팀 층의 동기화 절차는 적지 않고 후속 카드로 남겨요. PR에는 `remote_copy`가 필요하다는 점만 적어요. | 제품에 정의된 절차가 없어요. | 절차를 정한 뒤 문서에 더해요 |
| D-4 | PR 대상은 `main`으로 적고, git-flow 팀은 팀의 통합 브랜치라고 덧붙여요. | 결정 333의 문장이에요. | 문장 하나 수정 |
| D-5 | 릴리스 한정 문장은 "NeXT-Flow 자체는"으로 한정해요. | 그대로 두면 새 절과 어긋나요. | 문장 되돌리기 |
| D-6 | `next-flow.md`를 고치는 다른 카드가 먼저 랜딩하면 조인한 뒤 AC-2를 다시 확인해요. 순서는 리더의 랜딩 큐에 맡겨요. | 같은 파일의 겹침이에요. | 순서를 바꿔 지정 |

## Result

대상 커밋은 `9fac50b97a04b4959b3403c23f69a992c7f9589b`이에요.

바뀐 것: 흐름 원문 `skills/moai/references/flows/next-flow.md`, README 네 언어, 문서 사이트의 `concepts/agentic-git-flow`·`index`·`start/quickstart`·`help/glossary` 네 언어예요. NeXT-Flow는 1인 흐름이고 팀은 그 위에 GitHub Flow나 git-flow를 쓴다는 두 층을 적었고, 릴리스 한정 문장은 NeXT-Flow 자체에 대한 말로 한정했어요. 흐름 원문은 상한에 맞추려고 고정되지 않은 문장을 줄였고 지금 8177/8192바이트예요.

- AC-1: met — SPEC의 `awk | grep -cE` 명령 결과 3(감사자의 첫머리 읽기는 남아 있어요)
- AC-2: met — 구현 에이전트가 실행: AC-2·AC-5·AC-6의 `cargo nextest` 대상 164/164 통과, exit 0
- AC-3: met — 구현 에이전트 실행 exit 0, 문서 작성 시 `grep -rn 'one product side by side'` 출력 없음(감사자의 용어집 ko·ja·zh 줄 읽기는 남아 있어요)
- AC-4: met — `moai docs-sync`에 README 문제 없음, README 네 파일에 절 제목이 한 줄씩
- AC-5: met — AC-2의 nextest 실행(164/164, exit 0)
- AC-6: met — 절이 있는 문서 페이지 12개, `docs_site_rules`는 AC-2의 nextest 실행에 포함
- AC-7: met — `moai docs-sync`에 `index`·`quickstart`·`agentic-git-flow` 문제 없음(true)
- AC-8: met — 구현 에이전트가 실행: `npm --prefix docs-site ci`와 `run build` exit 0(Node 24.22.1, 113쪽)
- AC-9: 감사자 몫이에요. 아직 확인하지 않았어요.

남은 점과 한계:

- 카드 check는 구현 에이전트가 돌리지 않았고, 부모 세션이 돌려 `allowed: true`를 받았어요.
- 한국어 페이지는 파일마다의 기존 말투를 그대로 따랐어요.
- 흐름 원문의 워크트리 제거 항목에서 `.claude/worktrees/` 위치 표기가 빠졌어요. 위치는 "A lane" 절에 남아 있어요.
