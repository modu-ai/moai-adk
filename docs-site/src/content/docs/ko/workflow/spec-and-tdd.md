---
title: SPEC과 TDD
description: SPEC을 쓰고 다이제스트로 승인을 받고, 작업하는 동안 RED 테스트를 잠금으로 지켜 둡니다.
sidebar:
  order: 2
source_blob: "c2f3ac1f5b1afb1a19016b156c2c9bf74d79db90"
---

**SPEC**(카드 하나가 구현할 설계로, `.moai/specs/<SPEC-ID>/spec.md`에 씁니다)는 MoAI가 위험이 있는 곳에 설계를 두는 자리입니다. SPEC은 **tier 2** 변경(감사의 바닥 목록에 든 경로를 바꾸거나, 지우거나, 권한이나 게이트, HOME을 바꾸는 변경)을 위해 씁니다. 그 밖의 변경은 카드의 본문과 수용 기준이 설계이고, SPEC은 쓰지 않습니다. SPEC 하나가 브랜치 하나(`spec/<slug>-<yyyymmdd>`)와 함께 가고 한 번 랜딩됩니다. **랜딩**(끝나고 감사까지 마친 변경 하나를 통합 브랜치로 명령으로 합치는 것)입니다. 더 큰 작업은 `parent`로 이어진 여러 SPEC으로 나눕니다.

## SPEC의 형태

`moai spec new <slug> --title <title> --minimal`이 뼈대를 씁니다: Intent, Requirements, Acceptance, Scope, Plan. `--minimal`이 없으면 Non-goals, Risks, Decisions를 더합니다(Non-goals나 Risks가 하나라도 있으면 둘 다 필요합니다). 제목(heading)은 영어로 두고, 본문은 대화 언어를 따릅니다. `moai spec check <id>`는 깨진 형태를 거부하고 요구사항 12개나 400줄을 넘으면 경고합니다. 답은 SPEC을 나누는 것이지, 꾹꾹 눌러 담는 것이 아닙니다.

- **Requirements**, 한 줄에 하나: `- REQ-<n>: <sentence>`. **GEARS** 형태: `[Where …] [While …] [When …] <subject> shall <behavior>`. `moai spec check`가 강제하는 규칙이 둘 있습니다. 요구사항 하나에 `shall`은 정확히 하나(두 번째 동작은 자기 REQ 줄로 갑니다), 그리고 `When` 요구사항은 실패 경로를 실습니다. 그 요구사항이 다루는 것에 연결된 `IF <condition>, THEN <subject> shall …` 줄이거나, 명시적인 `· failure: none — <reason>` 줄입니다.

![GEARS 요구사항 한 줄의 해부: 태그 3개, 주어, shall 동작 하나, 실패 경로 두 갈래](../../../../assets/b-gears-anatomy.png)

*요구사항 한 줄을 부분별로 나눈 해부.*
- **Acceptance**: 수용 기준(작업을 판정하는 검증 가능한 문장들): `- AC-<n> (REQ-…): <result>`, 기준마다 `verify:` 명령어 하나. 아무도 검사할 수 없는 기준은 met으로 쓰지 않습니다.
- **Scope**: `write:`(카드가 바꿀 수 있는 경로), `read-only:`(읽을 수는 있지만 만지지 않는 것), `forbidden:`(전혀 만지면 안 되는 것). 프로젝트 프로파일의 공유 파일은 forbidden으로 적지 않습니다. 카드는 라인 리스(파일의 특정 줄에 대한 짧은 리스)로만 그것을 씁니다.

## 승인 다이제스트

초안에는 승인이 없고, SPEC을 승인하는 것은 사용자의 세션 안 선택뿐입니다. Interview 절이 물었고 답한 선택을 실습니다. 승인은 프론트매터(파일 맨 위의 `---` 메타데이터 블록)에 기록됩니다(`approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}`), 그리고 상태가 `approved`가 됩니다. 다이제스트는 요구사항과 수용 기준, `forbidden:` 항목, `## Decisions`의 줄을 덮습니다. 나중에 고치면 안 되는 것이 바로 그것들입니다. 다이제스트가 덮는 것을 바꾸면 `revision`이 올라가고 새 승인이 필요합니다. plan, risks, result, interview 텍스트는 승인 없이도 바꿀 수 있습니다.

```mermaid
flowchart TD
    draft["moai spec new<br/>뼈대 절들"] --> check["moai spec check<br/>형태 오류를 지목"]
    check --> intv["Interview<br/>물었고 답한 선택"]
    intv --> appr["다이제스트로 승인<br/>사용자가 세션 안에서 고름"]
    appr --> impl["spec/slug-date 위에서 구현<br/>tdd red가 RED 테스트를 잠금"]
    impl --> res["Result<br/>기준마다 AC-n met 줄 하나"]
```

## 작업 시작

`moai spec take <SPEC-ID> [--card <card>]`가 작업을 시작합니다. SPEC의 브랜치를 만들거나 옮겨 타고, 커밋 트레일러(커밋 메시지 안의 신원 줄)와 푸시, 드래프트 풀 리퀘스트 명령어를 출력합니다(`--push`와 `--draft-pr`만 실제로 실행합니다). `moai spec list`와 `moai spec show <id>`는 읽기만 합니다. 이 명령어들은 `verify:` 명령어를 읽기만 하고, 절대 실행하지 않습니다. 머지 뒤에는 `moai spec close <SPEC-ID> [--card <card> --generation <n>]`가 SPEC을 끝냅니다. 승인된 SPEC이고 그 작업이 베이스에서 도달할 수 있고 Result가 `--closure`를 통과할 때만 상태가 `completed`가 됩니다. Result는 기준마다 한 줄을 실습니다: `- AC-<n>: met — <evidence>`. verify 명령어가 실행되지 않은 기준은 met이 아니라 `not_run`입니다.

## TDD 잠금

`moai tdd`는 GREEN 동안 RED 테스트를 잠그는 TDD 사이클을 기록합니다. `moai tdd red --check <command> …`는 헤드 커밋을 새 사이클의 RED로 기록합니다. 그 커밋은 트레일러 `Moai-Phase: red`를 실고, 테스트 경로를 바꾸며, 모든 `--check` 줄이 그 헤드에서 실행되어 assertion 실패로만 실패해야 합니다(빌드 실패, 네트워크 실패, 빈 선택은 RED가 아닙니다). 그 순간부터(사이클이 GREEN이나 REFACTOR인 동안) tool-preflight 훅이 RED 커밋이 바꾼 테스트와 새 테스트 파일에 대한 쓰기를 거부합니다. `moai tdd green`은 기록된 모든 RED 검사를 현재 헤드에서 다시 돌리고, 사이클이 다음으로 가기 전에 모두 통과해야 합니다. 잠긴 테스트가 정말로 바뀌어야 할 때는 `moai tdd reopen --reason <why>`가 잠금을 끝내고, `moai tdd done`이 사이클을 끝내며, `moai tdd status`가 단계와 기록, 로그를 보여 줍니다.

## plan을 받아들이고, 나머지는 보관하기

`moai plan-admit`은 plan을 실행에 받아들입니다. SPEC과 그 작업, 승인에서 작업이 시작될 수 있는지 다시 계산합니다: `ready`, `stale`(승인하거나 고정했던 것이 바뀌었습니다), `blocked`(필요한 것이 없습니다). 아무것도 저장하지 않습니다. 결정은 매번 입력에서 다시 계산됩니다.

오래된 SPEC은 트리를 떠나도 찾을 수 있게 남고, 같은 plan → apply 방식을 따릅니다. `moai archive-plan`이 보관할 수 있는 SPEC을 미리 보고, `moai archive-apply`가 미리 본 SPEC을 보관하고, `moai archive-restore`가 보관된 SPEC 하나를 되살리며, `moai archive-search`가 보관함을 검색합니다.

## 다음으로 볼 곳

[카드](/ko/workflow/cards/)가 SPEC의 수용 기준을 레저로 실어 가고, [리뷰와 머지](/ko/workflow/review-and-merge/)가 승인되고 구현된 SPEC을 그 기준과 비교해 판정합니다.
