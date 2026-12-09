---
title: SPEC과 TDD
description: SPEC을 쓰고 다이제스트로 승인을 받고, 작업하는 동안 RED 테스트를 잠금으로 지켜 둡니다.
sidebar:
  order: 2
source_blob: "85aa1a0303004e23bf73d9982b05800a08385424"
---

**SPEC**(카드 하나가 구현할 설계로, `.moai/specs/<SPEC-ID>/spec.md`에 씁니다)은 MoAI가 위험이 큰 곳에 설계를 두는 방식입니다. SPEC은 **tier 2** 변경, 곧 리뷰의 하한 목록(floor list)에 든 경로를 바꾸거나 삭제, 권한, 게이트, HOME을 건드리는 변경에 씁니다. 그 밖의 변경은 카드의 본문과 수용 기준이 설계이므로 SPEC을 쓰지 않습니다. SPEC 하나에는 브랜치 하나(`spec/<slug>-<yyyymmdd>`)가 붙고 한 번 랜딩됩니다. **랜딩**은 끝나고 리뷰까지 마친 변경 하나를 통합 브랜치에 명령으로 합치는 일입니다. 더 큰 작업은 `parent`로 이어진 여러 SPEC으로 나눕니다.

## SPEC의 형태

`moai spec new <slug> --title <title> --minimal`이 뼈대(Intent, Requirements, Acceptance, Scope, Plan)를 씁니다. `--minimal`이 없으면 Non-goals, Risks, Decisions가 더해집니다(Non-goals나 Risks 중 하나가 있으면 둘 다 필요합니다). 섹션 제목은 영어로 두고, 본문은 대화 언어를 따릅니다. `moai spec check <id>`는 형태가 깨진 SPEC을 거부하고, 요구사항이 12개를 넘거나 400줄을 넘으면 경고합니다. 해법은 SPEC을 나누는 것이지 억지로 줄여 넣는 것이 아닙니다.

- **Requirements**는 한 줄에 하나씩 `- REQ-<n>: <sentence>` 형태로 쓰며, **GEARS** 형태, 곧 `[Where …] [While …] [When …] <subject> shall <behavior>`를 따릅니다. `moai spec check`가 강제하는 규칙은 둘입니다. 요구사항 하나에 `shall`은 정확히 하나여야 하고(두 번째 동작은 별도의 REQ 줄로 씁니다), `When` 요구사항에는 모두 실패 경로가 있어야 합니다. 실패 경로는 그 요구사항에 연결된 `IF <condition>, THEN <subject> shall …` 줄이거나, 명시적인 `· failure: none — <reason>`입니다.

![GEARS 요구사항 한 줄의 해부: 태그 3개, 주어, shall 동작 하나, 실패 경로 두 갈래](../../../../assets/b-gears-anatomy.png)

*요구사항 한 줄을 부분별로 나눈 모습.*
- **Acceptance**는 수용 기준(작업을 판정하는, 검증할 수 있는 문장)입니다. `- AC-<n> (REQ-…): <result>` 형태이며, 기준마다 `verify:` 명령어가 하나씩 있습니다. 아무도 확인할 수 없는 기준은 met으로 쓰지 않습니다.
- **Scope**는 `write:`(카드가 바꿀 수 있는 경로), `read-only:`(읽을 수는 있지만 건드리지 않는 것), `forbidden:`(전혀 건드리면 안 되는 것)입니다. 프로젝트 프로파일의 공유 파일은 forbidden으로 적지 않습니다. 카드는 라인 리스(파일의 특정 줄에 대한 짧은 리스)로만 그 파일을 씁니다.

## 승인 다이제스트

초안에는 승인이 없고, SPEC을 승인하는 것은 사용자가 세션 안에서 직접 한 선택뿐입니다. Interview 섹션에는 묻고 답한 선택이 담깁니다. 승인은 프론트매터(파일 맨 위의 `---` 메타데이터 블록)에 `approval: {by: user, at: <date>, basis: "<the selection>", digest: "<the digest moai spec show prints>"}`로 기록되고, 상태가 `approved`가 됩니다. 다이제스트는 요구사항, 수용 기준, `forbidden:` 항목, `## Decisions`의 줄을 덮습니다. 나중의 수정이 슬그머니 바꾸면 안 되는 것이 바로 이것들입니다. 다이제스트가 덮는 내용을 바꾸면 `revision`이 올라가고 새 승인이 필요합니다. plan, risks, result, interview 텍스트는 승인 없이 바꿀 수 있습니다.

```mermaid
flowchart TD
    draft["moai spec new<br/>뼈대 절들"] --> check["moai spec check<br/>형태 오류를 지목"]
    check --> intv["Interview<br/>묻고 답한 선택"]
    intv --> appr["다이제스트로 승인<br/>사용자가 세션 안에서 고름"]
    appr --> impl["spec/slug-date 위에서 구현<br/>tdd red가 RED 테스트를 잠금"]
    impl --> res["Result<br/>기준마다 AC-n met 줄 하나"]
```

## 작업 시작

`moai spec take <SPEC-ID> [--card <card>]`가 작업을 시작합니다. SPEC의 브랜치를 만들거나 그 브랜치로 전환하고, 다음에 할 명령어(커밋 트레일러(커밋 메시지 안의 신원 줄), 푸시, 드래프트 풀 리퀘스트)를 출력하며, `--push`나 `--draft-pr`를 주지 않으면 그 명령어를 하나도 실행하지 않습니다. 카드 흐름에서 레인은 커밋만 합니다. 푸시하지 않고 풀 리퀘스트도 열지 않으므로 두 옵션을 쓰지 않습니다. v4의 풀 리퀘스트는 릴리스 풀 리퀘스트 하나뿐입니다([리뷰와 머지](/ko/workflow/review-and-merge/) 참고). `moai spec list`와 `moai spec show <id>`는 읽기만 하며, `verify:` 명령어를 읽을 뿐 실행하지는 않습니다. 랜딩 뒤에는 `moai spec close <SPEC-ID> [--card <card> --generation <n>]`가 SPEC을 끝냅니다. SPEC이 승인되었고, 그 작업이 베이스에서 도달 가능하며, Result가 `--closure` 검사를 통과할 때만 상태가 `completed`가 됩니다. Result에는 기준마다 `- AC-<n>: met — <evidence>` 형태의 줄이 하나씩 들어가고, verify 명령어가 실행되지 않은 기준은 met이 아니라 `not_run`입니다.

## TDD 잠금

`moai tdd`는 GREEN 동안 RED 테스트를 잠그는 TDD 사이클을 기록합니다. `moai tdd red --check <command> …`는 헤드 커밋을 새 사이클의 RED로 기록합니다. 그 커밋은 트레일러 `Moai-Phase: red`를 담고 테스트 경로를 바꿔야 하며, 모든 `--check` 줄이 그 헤드에서 실행되어 assertion 실패로만 실패해야 합니다(빌드 실패, 네트워크 실패, 빈 선택은 RED가 아닙니다). 그 순간부터 사이클이 GREEN이나 REFACTOR인 동안에는 tool-preflight 훅이 RED 커밋이 바꾼 테스트와 새 테스트 파일에 대한 쓰기를 거부합니다. `moai tdd green`은 기록된 모든 RED 체크를 현재 헤드에서 다시 실행하며, 모두 통과해야 사이클이 다음 단계로 넘어갑니다. 잠긴 테스트를 정말 바꿔야 할 때는 `moai tdd reopen --reason <why>`로 잠금을 해제하고, `moai tdd done`은 사이클을 끝내며, `moai tdd status`는 단계와 기록, 로그를 보여 줍니다.

## plan 받아들이기

`moai plan-admit <project>`는 승인된 plan을 실행 대상으로 받아들입니다. 표준 입력의 타입이 정해진 요청과 프로젝트의 `HEAD` 커밋을 읽고, 작업을 시작해도 되는지 다시 계산합니다. 결과는 `ready`, `stale`(승인하거나 고정해 둔 대상이 바뀜), `blocked`(필요한 것이 없음) 중 하나입니다. 아무것도 쓰지 않으며, 결정은 매번 입력에서 다시 계산됩니다.

## 다음으로 볼 곳

[카드](/ko/workflow/cards/)는 SPEC의 수용 기준을 카드 장부로 가져오는 방법을, [리뷰와 머지](/ko/workflow/review-and-merge/)는 승인되고 구현된 SPEC을 그 기준과 비교해 판정하는 방법을 설명합니다.
