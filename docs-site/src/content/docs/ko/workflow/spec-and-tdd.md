---
title: SPEC과 TDD
description: 이 변경에 SPEC이 필요한지, SPEC의 GEARS 형식, 승인 digest, 그리고 RED 테스트를 잠그는 TDD 잠금.
sidebar:
  order: 2
source_blob: "a70fe83569246dbf3f33e20736707115bc40ef96"
---

## 이 변경에 SPEC이 필요한가?

**SPEC**(하나의 변경이 구현하는 설계, `.moai/specs/<SPEC-ID>/spec.md`에 쓰는 문서)은 **tier 2** 변경에만 씁니다: 감사 하한 목록에 드는 경로를 만지거나, 삭제·권한 변경·게이트(변경이 통과해야 하는 검사)·HOME을 바꾸는 변경입니다. 그 외 모든 변경은 카드 본문과 인수 기준이 곧 설계이고 SPEC은 쓰지 않습니다. tier 2라면 `moai spec new <slug> --title <title> --minimal`로 시작합니다. SPEC 하나는 브랜치 하나, `spec/<slug>-<yyyymmdd>`,에 타고 한 번 랜딩합니다; 더 큰 작업은 `parent`로 이은 여러 SPEC으로 나눕니다.

## SPEC의 형식

`--minimal`은 Intent, Requirements, Acceptance, Scope, Plan 뼈대를 쓰고, 붙이지 않으면 Non-goals, Risks, Decisions도 따라옵니다. 헤딩은 영어로 두고 본문은 대화 언어를 따릅니다. `moai spec check <id>`는 형식이 깨진 것을 거부하고 요구사항 12개·400줄을 넘으면 경고합니다 — 짜 넣지 말고 SPEC을 나누세요.

- **Requirements**: `- REQ-<n>: [Where …] [While …] [When …] <주어> shall <동작>`의 **GEARS** 형식. `moai spec check`가 두 규칙을 강제합니다: REQ 하나에 `shall` 정확히 하나, 그리고 `When` REQ마다 실패 경로 — 이 REQ을 커버하는 `IF <조건>, THEN <주어> shall …` 한 줄이나 `· failure: none — <이유>` 표시.

![GEARS 요구사항 한 줄의 해부: 세 개의 괄호 태그, 주어, 정확히 하나의 shall, 두 실패 경로 모양](../../../../assets/b-gears-anatomy.png)

*요구사항 한 줄, 부분별로.*

- **Acceptance**(작업을 판정할 테스트 가능한 문장들): `- AC-<n> (REQ-…): <결과>`, 기준마다 `verify:` 명령 하나. 아무도 확인할 수 없는 기준은 met으로 쓰지 않습니다.
- **Scope**: `write:`(변경이 만질 경로), `read-only:`(읽고 만지지 않음), `forbidden:`(절대 만지지 않음).

## 승인 digest

SPEC을 승인하는 것은 사용자의 세션 안 선택뿐입니다. 승인은 프론트 matter에 기록됩니다 — `approval: {by: user, at: <날짜>, basis: "<그 선택>", digest: "<moai spec show가 출력하는 digest>"}` — 그리고 상태가 `approved`가 됩니다. digest는 요구사항, 인수 기준, `forbidden:` 항목, `## Decisions`의 줄을 커버합니다: 이 중 하나라도 바꾸면 `revision`이 올라가고 새 승인이 필요합니다. plan, risks, result 문장은 승인 없이 바꿀 수 있습니다.

## take부터 close까지

`moai spec take <SPEC-ID> [--card <card>]`가 SPEC 브랜치를 만들거나 옮겨 가며 다음 명령들 — 커밋 트레일러, 푸시, draft pull request — 을 출력하고, `--push`나 `--draft-pr`를 주기 전에는 아무것도 실행하지 않습니다. 카드 흐름에서 레인은 커밋만 합니다: 푸시하지 않고 pull request를 열지도 않습니다(v4의 pull request는 릴리스의 것 하나뿐, [Review and merge](/ko/workflow/review-and-merge/) 참고). `moai spec list`와 `moai spec show <id>`는 읽기 전용입니다. 랜딩 뒤 `moai spec close <SPEC-ID>`가 SPEC을 완성합니다: approved 상태, 작업이 base에서 도달 가능, Result가 `moai spec check --closure` 통과 — 모든 AC가 `met`이거나 `withdrawn`; `--card <card> --generation <n>`을 함께 주면 `card done`으로 카드까지 닫습니다. Result는 기준마다 한 줄 — `- AC-<n>: met — <증거>` — 을 싣고, verify 명령이 돌지 않은 기준은 `not_run`이지 met이 아닙니다.

## TDD 잠금

`moai tdd red --check <명령> …`(최대 8개)이 그 헤드 커밋을 사이클의 RED로 기록합니다: 커밋은 트레일러 `Moai-Phase: red`를 달고 테스트 경로를 바꾸며, 모든 체크는 assertion 실패만으로 실패해야 합니다 — 빌드 실패, 네트워크 실패, 빈 선택은 RED가 아닙니다. 사이클이 GREEN이나 REFACTOR인 동안 tool-preflight 훅이 RED 커밋이 바꾼 테스트와 새 테스트 파일에 대한 쓰기를 거부합니다. `moai tdd green`이 기록된 모든 체크를 현재 헤드에서 다시 돌려 모두 통과해야 사이클이 나아갑니다. 잠긴 테스트가 정말 바뀌어야 할 때는 `moai tdd reopen --reason <이유>`가 잠금을 풀고, `moai tdd done`이 사이클을 끝내며, `moai tdd status`가 단계·기록·로그를 보여 줍니다.

## plan 입장시키기

`moai plan-admit <project>`는 승인된 plan을 실행에 입장시킵니다: 표준 입력의 typed request(`moai plan-admit . < request.json` 예제의 request.json)와 프로젝트의 `HEAD` 커밋을 읽고, 작업이 시작될 수 있는지 다시 계산합니다 — `ready`, `stale`(승인하거나 고정했던 것이 바뀜) 또는 `blocked`(필요한 것이 빠짐). 아무것도 쓰지 않고, 판단은 매번 입력에서 다시 계산됩니다.

## 다음은

[Cards](/ko/workflow/cards/)가 SPEC의 인수 기준을 장부로 옮기고, [Review and merge](/ko/workflow/review-and-merge/)는 승인되고 구현된 SPEC을 그 기준으로 판정합니다.
