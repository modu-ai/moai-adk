---
id: SPEC-20261222-release-docs-check
title: "Public releases check the docs site and README"
status: approved
revision: 2
created: 2026-12-22
approval: {by: user, at: 2026-12-22, basis: "2026-12-22 리더 채팅 AskUserQuestion 선택: 개정 2 승인 (Recommended), 규칙 표 R-92 한 줄을 새 ruleset 문장에 맞춤", digest: "sha256:5a108c60c9ebdff54497830fdc796eef083b05f40d72bf8a92938c346e1792c7"}
---

# Public releases check the docs site and README

## Intent

공개 문서가 릴리스 여러 개 동안 실제 동작과 어긋난 채로 남았어요. 릴리스 절차에 문서를 확인하는 단계가 없어서예요. 사용자 선택 2026-12-22: 릴리스 절차에 문서 확인을 넣어요.

근거(2026-12-22 확인): 문서만 바꾼 `release/v4.2652.1`은 리허설 → 릴리스 실행(mode `docs`: `docs-site` 잡 success, 세 OS 체크 skipped, `ci` success) → `main` PR → `audit-gate` 재실행(2번째 시도 success) → 머지(#3274) 순서로 끝났고, 태그와 GitHub release 없이 `main` 머지만으로 사이트가 배포됐어요. 공개 주소에서 바뀐 문장을 확인했어요.

## Docs

`none:` 사용자에게 보이는 동작은 바뀌지 않아요. 저장소 규칙 파일 `CLAUDE.md`만 바뀌어요.

## Requirements

- REQ-1: When a public release is prepared, the leader shall compare what a user sees change since the previous release tag with `docs-site/` and the root READMEs in en, ko, ja and zh before pushing `release/…`.
- REQ-2 (REQ-1): IF a document differs from the change or a language is missing, THEN the leader shall land the fix before pushing `release/…`.
- REQ-3: When the release head is chosen, the leader shall build `docs-site/` and check its internal links at that head.
- REQ-4 (REQ-3): IF the build or a link check fails, THEN the leader shall land the fix before pushing `release/…`.
- REQ-5: When the comparison ends, the leader shall record on the release pull request the range read and what was fixed, or that nothing differed.
- REQ-6: When the release pull request is merged to `main` and the site is deployed, the leader shall check that https://adk.mo.ai.kr answers and shows the changed pages with links that resolve, and record it on the same pull request.
- REQ-7 (REQ-5, REQ-6): IF a record or check failed or was not run, THEN the leader shall report the release as unfinished.
- REQ-8: The `CLAUDE.md` file shall state this rule inside its Flow 8 (Release) item, under 200 lines in total, without changing its managed section.
- REQ-9: The `CLAUDE.md` file shall describe the `main` release ruleset as read on 2026-12-22.

## Acceptance

아래에서 `B`는 `bf544401dec616280781dbcf15b8b07de1be2f1f`예요. AC-1~AC-4는 문장이 있는지만 확인해요. 규칙을 실제로 지키는지는 다음 릴리스 PR의 기록으로 봐요.

- AC-1 (REQ-1, REQ-8): Flow 8 한 줄에 대조 시점, 대상, 네 언어가 있어요. · verify: `grep '^8\. Release\.' CLAUDE.md | grep -F 'since the previous release tag' | grep -F 'docs-site/' | grep -qF 'root READMEs in en, ko, ja and zh'`
- AC-2 (REQ-2, REQ-3, REQ-4): 차이, 빠진 언어, 빌드나 링크 실패는 먼저 고쳐 랜딩해요. · verify: `grep '^8\. Release\.' CLAUDE.md | grep -F 'checks its internal links' | grep -qF 'a failed build or link check is fixed and landed first'`
- AC-3 (REQ-5): 결과를 적는 곳과 내용이 정해져 있어요. · verify: `grep '^8\. Release\.' CLAUDE.md | grep -qF 'records the range read and what was fixed, or that nothing differed'`
- AC-4 (REQ-6, REQ-7): 공개 주소까지 확인해야 끝나요. · verify: `grep '^8\. Release\.' CLAUDE.md | grep -F 'https://adk.mo.ai.kr' | grep -qF 'leaves the release unfinished'`
- AC-5 (REQ-8): `CLAUDE.md`가 200줄 미만이에요. · verify: `test "$(wc -l < CLAUDE.md)" -lt 200`
- AC-6 (REQ-8): `CLAUDE.md`는 두 줄(Flow 8, 통합 브랜치 항목)만 바뀌고 관리 구역은 그대로예요. · verify: `git diff --numstat bf544401dec616280781dbcf15b8b07de1be2f1f -- CLAUDE.md | grep -qE '^2[[:space:]]+2[[:space:]]+CLAUDE\.md$'`
- AC-7 (REQ-9): 새 ruleset 문장이 있고 "리더가 `main`으로 옮긴다"는 낡은 구절이 없어요. · verify: `grep -qF 'main release gate' CLAUDE.md && grep -qF '(id 26791615, read 2026-12-22)' CLAUDE.md && ! grep -qE 'moves its target|which the leader moves' CLAUDE.md`
- AC-8 (REQ-9): 문장이 실제 설정과 맞아요. 출력은 `main release gate refs/heads/main`이어야 해요. · verify: `gh api 'repos/{owner}/{repo}/rulesets/26791615' --jq '.name + " " + (.conditions.ref_name.include|join(","))'`
- AC-9 (REQ-8): 바뀐 파일은 `CLAUDE.md`, 이 SPEC 폴더, 규칙 표 `.moai/specs/SPEC-20261123-claude-md-rewrite/rule-table.md`뿐이고, 규칙 표는 한 줄만 바뀌어요. · verify: `! git diff --name-only bf544401dec616280781dbcf15b8b07de1be2f1f..HEAD | grep -qvE '^(CLAUDE\.md|\.moai/specs/SPEC-20261222-release-docs-check/.*|\.moai/specs/SPEC-20261123-claude-md-rewrite/rule-table\.md)$' && git diff --numstat bf544401dec616280781dbcf15b8b07de1be2f1f..HEAD -- .moai/specs/SPEC-20261123-claude-md-rewrite/rule-table.md | grep -qE '^1[[:space:]]+1[[:space:]]'`
- AC-10 (REQ-8): 새로 추가한 줄에 카드 번호가 없어요(공개 파일). · verify: `! git diff -U0 bf544401dec616280781dbcf15b8b07de1be2f1f..HEAD -- CLAUDE.md .moai/specs/SPEC-20261222-release-docs-check | grep '^+' | grep -qE '(^|[^A-Za-z0-9])C-[0-9]+'`
- AC-11 (REQ-8): `CLAUDE.md`를 읽는 기존 테스트가 통과해요(요약 줄에 `result=PASS`). · verify: `moai check affected --card bf544401dec616280781dbcf15b8b07de1be2f1f..HEAD`

## Scope

- write: `CLAUDE.md`
- write: `.moai/specs/SPEC-20261123-claude-md-rewrite/rule-table.md`
- forbidden: `.github/**`
- forbidden: `docs-site/**`
- forbidden: `skills/**`
- forbidden: `src/**`
- forbidden: `tests/**`

## Decisions

아래는 기본안이에요. 사용자가 다르게 고르면 해당 요구사항, AC, Plan을 함께 바꿔요.

- D-1 확인 결과를 적는 곳: 대조 결과는 릴리스 PR 본문, 머지 뒤 확인은 같은 PR의 댓글. (대안: 카드 노트 — 비공개라 저장소 밖에서는 안 보여요. `~/.moai/reports/` — 이 컴퓨터에만 남아요.)
- D-2 네 언어 중 하나가 빠지면: 릴리스를 보류해요. (대안: 기록하고 내보낸 뒤 다음 릴리스 전에 채워요. 또는 en·ko만 보류 조건으로 해요.)
- D-3 테스트로 문장 고정: 안 해요. 글 규칙을 테스트로 고정하면 문구를 다듬을 때 깨지고, 확인을 실제로 했는지는 증명하지 못해요. (대안: `tests/`에 핵심 구절 검사를 넣어요. 쓰기 범위가 넓어지고 AC가 늘어요. 예전에 `CLAUDE.md`를 줄이다가 규칙이 빠진 적이 있어, 재발 방지를 앞세우면 이 대안이에요.)
- D-4 `CLAUDE.md`에서 줄일 곳: Flow 8의 낡은 ruleset 문장과 81행의 낡은 구절을 고치고, Flow 8에서 Flow 5·7·Verify와 겹치는 `candidate/**`·`candidate/land-**` 설명을 지워요. (대안: 낡은 두 곳만 고쳐요. 또는 그대로 둬요 — 낡은 문장이 남아요.) 줄 수는 지금 125줄이라 한도와는 거리가 있어요.
- D-5 Flow 8에 문서 전용 경로도 적기: 한 구절로 적어요(세 OS 체크를 건너뛰고 `docs-site/`를 빌드, 태그 없이 `main` 머지가 배포). (대안: 안 적어요. 지금 Flow 8은 모든 릴리스가 체크를 돌리는 것처럼 읽혀요.)
- D-6 빌드와 링크 확인 수단: 푸시 전에 로컬에서 `docs-site` 빌드와 내부 링크 확인, 머지 뒤 바뀐 페이지를 직접 확인해요. (대안: 배포 상태만 확인해요. 또는 CI 잡이나 링크 검사 도구를 따로 만들어요 — 별도 SPEC이에요. `full` 릴리스는 CI에서 `docs-site`를 빌드하지 않아요.)
- D-7 대조 범위의 시작: 이전 `moai-adk-v*` 태그. `release.yml`의 모드 판정과 같은 기준이에요. 문서 전용 릴리스는 태그가 없어 범위가 겹치지만, 겹쳐 읽는 것은 해가 없어요. (대안: 이전 `main` 머지.)
- D-8 옛 ruleset 문장을 고정한 규칙 표: 표의 R-92 한 줄에서 anchor를 새 문장으로 바꿔요. `tests/repo_claude_md.rs`가 이 표의 문장이 `CLAUDE.md`에 있는지 확인해요. (대안: ruleset 문장을 옛것 그대로 두고 REQ-9, AC-7, AC-8을 빼요 — 낡은 설명이 남아요.)

## Interview

- Q1: 릴리스 절차에 문서 확인을 넣을까요? → A: 넣기 (사용자 선택 2026-12-22)
- Q2: 개정 1(digest `sha256:b8f9ad07a1e54085ec09403d82853fb77a66f2d0a531fd21124d8712d24d6140`)은 2026-12-22에 승인됐어요. 구현 뒤 카드 체크가 규칙 표의 옛 문장 때문에 실패해서, 개정 2(AC-9, D-8, 쓰기 범위 한 줄)를 승인할까요? → A: 개정 2 승인 (사용자 선택 2026-12-22)

## Risks

- AC는 문장의 존재만 봐요. 실제 실행 여부는 다음 릴리스 PR에서 확인해야 해요.
- `release/…` 푸시 전 확인이 늘어 긴급 수정 릴리스도 이 단계를 거쳐요.
- `CLAUDE.md`를 바꾸므로 이 변경이 든 릴리스는 문서 전용이 아니라 전체 검사로 돌아요.

## Non-goals

- 링크 검사 도구나 CI 잡을 새로 만들지 않아요.
- `.github/workflows/release.yml` 머리말의 낡은 설명(릴리스 PR 대상이 `v4`라는 문장)은 이 SPEC에서 고치지 않아요.
- `Scope and sessions`의 모델·effort 문장은, 랜딩 시점에 이미 틀린 말이 되어 있지 않으면 건드리지 않아요.

## Plan

1. `CLAUDE.md` Flow 8의 ruleset 문장(`Ruleset` 로 시작해 "after the user's confirmation."까지, 뒤의 `moai/audit` 문장은 남겨요)을 다음으로 바꿔요: "Ruleset `main release gate` (id 26791615, read 2026-12-22) protects `main` (the default branch, user decision 2026-12-12): a pull request, the checks `moai/audit`, `ci` and `check-guard`, no force-push or deletion, no bypass."
2. 같은 줄의 "a push to NeXT and an ordinary pull request run nothing" 뒤에 이어지는 `candidate/**`·`candidate/land-**` 구절을 지워요.
3. 같은 줄의 "the release build on the same three" 뒤에 넣어요: "(a range of docs paths only skips the check set and builds `docs-site/`, see Verify; no tag is needed, the merge to `main` deploys the site)"
4. Flow 8 끝에 넣어요: "Public docs: before pushing `release/…` the leader compares what a user sees change since the previous release tag with `docs-site/` and the root READMEs in en, ko, ja and zh, and builds `docs-site/` and checks its internal links; a difference, a missing language or a failed build or link check is fixed and landed first. The release pull request records the range read and what was fixed, or that nothing differed. A release is finished only when, after the merge to `main` has deployed the site, https://adk.mo.ai.kr answers and, where pages changed, shows them with links that resolve, recorded on the same pull request; a failed or unrun check leaves the release unfinished."
5. 81행의 "protected by ruleset 26791615, which the leader moves to `main` after the user's confirmation"을 "ruleset 26791615 protected it then and targets `main` now"로 바꿔요.
6. 커밋한 뒤 AC를 실행하고, 작성자가 아닌 세션의 리뷰를 받아요(tier 2). 이 파일을 고치기 전에 사용자 승인이 필요해요.

## Result

2026-12-22 구현. 커밋 `769c67527a5111e0d13f49977bc5419a0dfd31f7`(`CLAUDE.md`), `76ae780cd73e389afcc029b69d3f39613bd10be2`(규칙 표).

- 바뀐 파일: `CLAUDE.md` 두 줄(Flow 8, 통합 브랜치 항목. 125줄 그대로, 30218 → 30735바이트, 관리 구역은 그대로), 규칙 표의 R-92 한 줄.
- AC-1: met — verify exit 0
- AC-2: met — verify exit 0
- AC-3: met — verify exit 0
- AC-4: met — verify exit 0
- AC-5: met — verify exit 0 (125줄)
- AC-6: met — verify exit 0 (`CLAUDE.md` 2줄 추가, 2줄 삭제)
- AC-7: met — verify exit 0
- AC-8: met — 출력 `main release gate refs/heads/main`
- AC-9: met — verify exit 0 (규칙 표 1줄 추가, 1줄 삭제)
- AC-10: met — verify exit 0
- AC-11: 제출 head에서 실행하고, 결과 요약 줄은 카드의 제출 노트에 적어요.
- 개정 1의 구현에서 head `bef2d503ae8ef8484ce4936c09cf5e644a1d5020`의 카드 체크는 `result=FAIL`이었어요. 규칙 표 R-92가 옛 ruleset 문장을 고정하고 있었어요. 개정 1을 쓸 때 "이 문장을 고정한 테스트는 없다"고 본 것이 틀렸고, 개정 2에서 그 한 줄을 고쳤어요.
- 남은 일: Flow 8 첫 문장 "Only a real deployment reaches GitHub"은 승인된 요구사항 밖이라 고치지 않았어요. 모델·effort 문장은 기본값을 바꾸는 작업이 아직 랜딩 전이라 두었어요.
- 아직 확인할 수 없는 것: 리더가 실제로 문서를 대조하는지는 다음 릴리스 PR의 기록으로 봐요.
