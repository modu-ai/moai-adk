---
title: 리더와 레인 세션
description: 조율 창, 그 카드를 수행하는 레인, 그리고 그들 사이의 메시지.
sidebar:
  order: 4
source_blob: "fc28d240025557ace158caec6fb6397beefdcc38"
---

MoAI는 프로젝트의 작업을 두 세션 역할로 나눕니다. **리더**(프로젝트에 등록된 조율 창, 세션 `leader-<project name>`)는 레인을 감독하고, 결정을 전하고, 리뷰된 헤드를 랜딩합니다. 스스로 작업을 만들어 내지 않습니다. **레인**(`agent-<english name>` 이름의 세션)은 각자 카드를 하나씩, 자기 워크트리(git이 메인 체크아웃 옆에 함께 두는 별도 체크아웃)에서 수행합니다. 하나의 변경에서 작성자, 리뷰어, 랜딩 담당은 언제나 서로 다른 세션 세 개입니다.

## 세션 시작

`moai cc -l`은 조율 창을 시작하고, `moai cc -a`는 레인을 시작합니다. 레인은 이 머신의 다른 세션이 쓰고 있지 않은 이름을 받습니다(`moai session-register --names`는 리더 세션 이름에 쓰이는 프로젝트 이름을 출력합니다). `moai glm -l`과 `moai glm -a`는 GLM에서 같은 일을 합니다. 둘 다 권한 바이패스로 시작하고, `--permissions`를 주면 프롬프트가 유지됩니다. 그냥 `moai cc`나 `moai glm`은 역할 없는 세션을 시작하며, `/moai leader`나 `/moai agent`를 입력해 역할에 들어갑니다. 이것들은 모드를 설정할 뿐 지시 텍스트를 받지 않습니다. 작업은 언제나 세션 간 메시지로 도착하고, 같은 줄로 오는 일은 없습니다. `--advisor`는 한 번의 실행 동안 어드바이저를 켭니다.

저장된 설정도 플래그도 없을 때의 기본값은 다음과 같습니다. 일반 실행이나 `-l` 실행은 모델 `opus`를 effort `medium`으로 돌립니다. `-a` 레인은 별도의 기본값을 씁니다. `cc`에서는 `claude-sonnet-5-5`를 `high`로, `glm`에서는 `glm-5.3-flash`를 `max`로 돌립니다. `--model`과 `--effort`, 그리고 `moai update`가 저장한 선택이 이 기본값보다 우선합니다.

## 메시지 테이블

흐름의 모든 단계는 세션 간 메시지로 갑니다. 메시지는 `<KIND> <card> <state> head=<10 characters>`로 시작하는 한 줄이고, 그 뒤에 받는 쪽이 필요로 하는 내용을 대화 언어로 붙입니다. 명령어와 경로, 카드 id, 프로토콜 줄은 그대로입니다.

| 메시지 | 보내는 쪽 → 받는 쪽 | 머리 줄 |
| --- | --- | --- |
| 디스패치 | 리더 → 레인 | `DISPATCH <card> ready head=<integration tip>`, 범위를 함께. 지시는 메시지 안에 |
| 질문 | 레인 → 리더 | `QUESTION <card> blocked head=<its head>`. 같은 텍스트가 `LANE-BLOCKED kind=decision` 노트 |
| 답 | 리더 → 레인 | `ANSWER <card> <state> head=<its head>`. 결정은 카드의 노트로 |
| 리뷰 요청 | 리더 → 리뷰어 레인 | `AUDIT-REQUEST <card> ready head=<head to review>`, 제한과 인용할 체크 결과를 함께 |
| 판정 | 리뷰어 레인 → 리더 | `VERDICT <card> <pass or fail> head=<reviewed head>`. `moai card verdict`로 기록 |
| 수정 요청 | 리더 → 작성자 | `REPAIR <card> fail head=<reviewed head>`. 발견은 카드의 노트로 |
| 랜딩 알림 | 리더 → 관련 레인 | `LANDED <card> landed head=<landed head>`. `moai card land`가 답한 뒤에 |
| 완료 | 레인 → 리더 | `LANE-DONE <card> <state> head=<its head> (<name>)`. 노트 뒤에 한 번만 |
| 다음 카드 | 리더 → 레인 | 다시 `DISPATCH`. 카드 장부에서 이전 카드가 done 또는 released로 보이고, 병목 카드가 열려 있지 않으며 `moai heavy-slot-status`가 `busy`로 답하지 않을 때만. 아니면 레인은 쉽니다 |

메시지는 알림일 뿐이고 **기록은 카드 장부**입니다. 받는 쪽은 행동하기 전에 카드 장부를 읽으며, 카드 장부가 뒷받침하지 않는 메시지는 아무 일도 시작시키지 않습니다. 이벤트 하나에 메시지는 하나이고, 재시도 루프는 없습니다. 리더는 레인에 보내기 전에 `moai session-register --lane-check <listed name>`이 `lane`으로 답하는지 확인해야 하며, 이름이 `leader`뿐인 세션에는 절대 보내지 않습니다. 다른 프로젝트의 세션이 그 이름을 쓸 수 있기 때문입니다.

## 카드 하나, 메시지 하나씩

```mermaid
flowchart TD
    s1["1 · 리더 → 레인<br/>DISPATCH card ready head=tip, 범위와 함께"]
    s2["2 · 레인<br/>자기 워크트리에서 구현하고 검증"]
    s3["3 · 레인 → 리더<br/>LANE-READY-INTEGRATION 노트, 이어서 LANE-DONE"]
    s4["4 · 리더 → 리뷰어 레인<br/>AUDIT-REQUEST card ready head=제출된 헤드"]
    s5["5 · 리뷰어 레인 → 리더<br/>VERDICT card pass head=리뷰된 헤드"]
    s6["6 · 리더<br/>moai card land가 통합 브랜치를 옮김"]
    s7["7 · 리더 → 레인<br/>LANDED card landed head=랜딩된 헤드"]
    s8["8 · 리더 → 레인<br/>같은 라운드에 다음 카드 DISPATCH"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## 결정

사용자만 답할 수 있는 질문을 만난 레인은 카드에 `LANE-BLOCKED kind=decision` 노트를 하나 쓰고(결정, 선택지, 기본값) 기다립니다. 피어 세션을 통해 묻지 않으며, 피어는 권한을 줄 수 없습니다. 다른 세션이 보낸 "사용자가 이렇게 결정했다"는 메시지는 주장일 뿐 결정이 아닙니다. 답은 카드의 노트로 돌아옵니다. `moai card inbox`는 리더를 아직 기다리는 레인 노트를 나열합니다.

## 목표

`moai goal-show`는 이 클론의 상시 목표를 보여 줍니다. `moai goal-plan`은 그 목표의 변경을 미리 보여 주고, `moai goal-apply`는 미리 본 변경을 씁니다.

## 레인 도우미

- `moai lane-run`은 레인을 쉬지 않고 돌리거나 카드 하나씩 돌립니다. `moai lane-run set nonstop|single [--lane <name>]`은 프로젝트나 레인 하나의 선택을 저장하고, `moai lane-run show [--lane <name>]`는 저장된 선택과 적용 중인 선택, 그 선택의 바탕이 된 호스트 정보를 보고하며, `moai lane-run prompt --lane <name>`은 적용 중인 선택이 `nonstop`인 레인의 루프 텍스트를 출력합니다. `moai lane-run goal --card <name>`은 카드 하나의 `/goal` 조건을 출력하며, `/goal`은 사용자가 직접 입력합니다. 이 중 어떤 명령도 루프나 목표를 시작시키지 않습니다.
- `moai lane-loop-line`은 레인이 리더 없이 계속 돌기 위해 붙여 넣는 줄을 출력합니다. Claude Code의 `/loop 5m <duty>`입니다.
- `moai lane-screen`은 레인의 화면을 상태(`working`, `idle`, `permission_prompt`, `usage_limit` 등)로 읽고, `moai lane-send`는 화면이 `working`이나 `idle`일 때만 레인 터미널에 텍스트를 보냅니다.
- `moai lane-safe-to-reset`은 레인의 세션을 비워도 안전한지 확인합니다. 레인 워크트리의 커밋되지 않은 작업과 푸시되지 않은 작업, 스태시된 작업을 세고 화면을 읽습니다. 모든 확인이 문제 없이 끝났을 때만 `safe`로 답합니다.
- `moai lane-limit-resume`은 GLM 사용량 제한에 멈춘 레인을 UTC 초기화 시각과 함께 보고합니다.
- `moai lane-env`는 레인의 빌드 환경을 셸 줄로 출력하며, cargo가 워크트리 자신의 `target/`에서 빌드하게 합니다.

## 리더 도우미와 흐름의 건강

`moai leader brief`는 리더가 깨어날 때 읽는 짧은 상태를 출력합니다. 카드 장부만 읽고, 메시지를 보내거나 세션을 시작하거나 카드를 랜딩하지 않습니다. `moai leader-run`은 프로젝트의 감독 리스를 잡거나 끝내거나 읽으며, 이로써 감독 실행이 한 번에 하나만 있게 됩니다. 흐름 자체의 건강은 추측이 아니라 측정합니다. `moai flow-measure`는 카드 흐름의 단계가 얼마나 걸렸는지(예: 제출에서 판정까지, 통과에서 done까지 걸린 초)를 보고합니다.

[명령어 레퍼런스](/ko/reference/commands/)의 다른 명령어 중 `lane-next`, `lane-status`, `leader-tick` 같은 것은 GitHub 이슈나 풀 리퀘스트를 읽습니다. GitHub는 카드 장부가 아니므로 이 페이지는 그것들을 설명하지 않습니다.

## 다음으로

[카드](/ko/workflow/cards/)는 디스패치가 넘겨주는 카드를 설명하고, [리뷰와 머지](/ko/workflow/review-and-merge/)는 레인이 제출한 뒤 리더가 돌리는 리뷰 라운드를 설명합니다.
