---
title: 리더와 레인 세션
description: 조율 창, 그 카드를 수행하는 레인, 그리고 그들 사이의 메시지.
sidebar:
  order: 4
source_blob: "b34d54d39426eaf592d262994ff615191375f326"
---

MoAI는 프로젝트의 작업을 두 세션 역할로 나눕니다. **리더**(프로젝트에 등록된 조율 창, 세션 `leader-<project name>`)는 레인을 감독하고, 결정을 전하고, 감사된 헤드를 랜딩합니다. 자기 멋대로 작업을 만들지 않습니다. **레인**들(`agent-<english name>` 이름의 세션들)은 카드를 하나씩, 자기 워크트리(git이 메인 체크아웃 옆에 함께 두는 별도 체크아웃)에서 수행합니다. 하나의 변경에서 작성자와 감사자, 랜더는 언제나 서로 다른 세션 셋입니다.

## 세션 시작

`moai cc -l`은 조율 창을 시작하고, `moai cc -a`는 레인을 시작합니다. 이 머신의 다른 세션이 쥐고 있지 않은 이름을 가져갑니다(`moai session-register --names`가 리더 세션 이름의 근원이 되는 프로젝트 이름을 출력합니다). `moai glm -l`과 `moai glm -a`는 GLM에서 같은 일을 합니다. 평범한 세션은 `/moai leader`나 `/moai agent`를 입력해 역할에 들어갑니다. 이것들은 모드를 설정할 뿐 지시 텍스트를 받지 않습니다. 작업은 언제나 세션 간 메시지로 도착하고, 같은 줄로 오는 일은 없습니다.

아무것도 저장되지 않았고 플래그도 없을 때의 기본값: 평범한 실행이나 `-l` 실행은 모델 `opus`를 effort `medium`으로 돌립니다. `-a` 레인은 자기 기본값을 가집니다. `cc`에서는 `claude-sonnet-5-5`를 `high`로, `glm`에서는 `glm-5.3-flash`를 `max`로. `--model`과 `--effort`, 그리고 `moai update`가 저장한 선택이 이 모든 것을 이깁니다.

## 메시지 테이블

흐름의 모든 단계는 세션 간 메시지로 갑니다. 메시지는 머리가 `<KIND> <card> <state> head=<10 characters>`인 한 줄이고, 뒤에 받는 사람이 필요한 것을 대화 언어로 붙입니다. 명령어와 경로, 카드 id, 프로토콜 줄은 그대로입니다.

| 메시지 | 보내는 쪽 → 받는 쪽 | 머리 줄 |
| --- | --- | --- |
| 디스패치 | 리더 → 레인 | `DISPATCH <card> ready head=<integration tip>`, 범위를 함께. 지시는 메시지 안에 |
| 질문 | 레인 → 리더 | `QUESTION <card> blocked head=<its head>`. 같은 텍스트가 `LANE-BLOCKED kind=decision` 노트 |
| 답 | 리더 → 레인 | `ANSWER <card> <state> head=<its head>`. 결정은 카드의 노트로 |
| 감사 요청 | 리더 → 감사자 | `AUDIT-REQUEST <card> ready head=<head to audit>`, 인용할 캡과 리시트를 함께 |
| 판정 | 감사자 → 리더 | `VERDICT <card> <pass or fail> head=<audited head>`. `moai card verdict`로 기록 |
| 수리 요청 | 리더 → 작성자 | `REPAIR <card> fail head=<audited head>`. 발견은 카드의 노트로 |
| 랜딩 알림 | 리더 → 해당 레인들 | `LANDED <card> landed head=<landed head>`, `moai card land`가 답한 뒤 |
| 완료 | 레인 → 리더 | `LANE-DONE <card> <state> head=<its head> (<name>)`, 노트 뒤에 한 번 |
| 다음 카드 | 리더 → 레인 | 다시 `DISPATCH`. 레저가 이전 카드를 done이나 released로 보여 주는 같은 라운드에 |

메시지는 알림이고 **레저가 기록**입니다. 받는 쪽은 행동 전에 레저를 읽고, 레저가 뒷받침하지 않는 메시지는 아무것도 시작하지 않습니다. 이벤트마다 메시지 하나, 재시도 루프는 없습니다.

## 카드 하나, 메시지 단위로

```mermaid
flowchart TD
    s1["1 · 리더 → 레인<br/>DISPATCH card ready head=tip, 범위를 함께"]
    s2["2 · 레인<br/>자기 워크트리에서 구현과 검증"]
    s3["3 · 레인 → 리더<br/>LANE-READY-INTEGRATION 노트, 이어서 LANE-DONE"]
    s4["4 · 리더 → 감사 레인<br/>AUDIT-REQUEST card ready head=submitted head"]
    s5["5 · 감사 레인 → 리더<br/>VERDICT card pass head=audited head"]
    s6["6 · 리더<br/>moai card land이 통합 브랜치를 움직임"]
    s7["7 · 리더 → 레인<br/>LANDED card landed head=landed head"]
    s8["8 · 리더 → 레인<br/>DISPATCH 다음 카드, 같은 라운드"]
    s1 --> s2 --> s3 --> s4 --> s5 --> s6 --> s7 --> s8
```

## 결정

사용자만 답할 수 있는 질문에 부딪힌 레인은 자기 카드에 `LANE-BLOCKED kind=decision` 노트를 하나 씁니다. 그 노트가 결정과 그 선택지, 기본값을 실고, 레인은 기다립니다. SPEC을 승인하는 것도 사용자만 내릴 수 있는 결정입니다. 레인은 승인을 대신 기록하지 않습니다([SPEC과 TDD](/ko/workflow/spec-and-tdd/)의 승인 다이제스트). 동료 세션을 통해 묻는 일은 없고, 동료는 권한을 내어 줄 수도 없습니다. 리더 쪽에서는 `moai decision-due`가 번들의 답 없는 결정을 정렬해 하나도 방치되지 않게 하고, `moai decision-file-check`가 하나의 결정 번들 파일을 검사하고, `moai decision-append`가 사용자 결정 로그에 행을 더하고, `moai decision-record`가 한 실행에 결정 기록 하나를 덧붙입니다. 답은 카드의 노트로 돌아갑니다.

## 디스패치와 영속 메시지

디스패치는 자기 생애 주기를 가집니다. `moai dispatch-record`가 디스패치 리비전을 기록하고, `moai dispatch-ack`가 받는 쪽의 확인과 결정을 기록하고, `moai dispatch-start`가 받아들여진 디스패치가 시작됐음을 기록하고, `moai dispatch-check`가 디스패치 리비전과 늦게 도착한 확인을 검사합니다. 놓쳐도 살아남아야 하는 메시지는 영속입니다. `moai message-record`가 하나를 발행하고, `moai message-ack`가 받는 쪽의 확인을 발행하고, `moai message-reconcile`이 로컬 메시지를 리모트와 대조합니다.

## 목표

`moai goal-show`는 이 클론의 상시 목표를 보여 주고, `moai goal-plan`이 바꾸는 것을 미리 보며 `moai goal-apply`가 미리 본 것을 쓰고, `moai goal-block`이 상태에서 목표 붙여넣기 블록을 만듭니다.

## 레인 도우미

- `moai lane-next`는 레인의 다음 작업을 찾습니다.
- `moai lane-run`은 레인을 무중단으로 또는 카드 한 장씩 실행합니다. 선택은 한 번만 물어집니다(`/moai project`로, 또는 사람이 창 앞에 있을 때 레인 시작 때), 그리고 프로파일에 저장됩니다. `moai lane-run set nonstop|single [--lane <name>]`이 다시 묻지 않고 바꾸고, `moai lane-run show [--lane <name>]`은 실제 적용된 선택과 그 이유를 보고합니다. 무중단 모드에서 `moai lane-run prompt --lane <name>`은 호스트의 자기 속도 `/loop`용 프롬프트를 출력합니다. 루프는 시작 후 30일 뒤 만료되고 재개로 되돌아오지 않으며, `CLAUDE_CODE_DISABLE_CRON=1`은 카드 한 장씩을 강제하는데 `show`가 그 사실을 말합니다. `moai lane-run goal --card <name>`은 카드 하나의 `/goal` 조건을 출력합니다. `/goal`은 사용자가 직접 입력합니다.
- `moai lane-loop-line`은 레인의 웨이크 줄을 호스트용으로 출력합니다.
- `moai lane-status`는 이름 대는 레인들의 상태 표를 보여 주고, `moai lane-screen`은 레인의 화면을 상태로 읽고, `moai lane-send`는 화면이 허락할 때 레인 터미널에 텍스트를 보냅니다. 세션을 지우는 것과 화면 읽기는 레인 터미널 관리자의 몫입니다.
- `moai lane-safe-to-reset`은 레인 세션을 지워도 안전한지 검사하고, `moai lane-handoff-check`는 워크트리를 떠나도 안전한지 검사합니다.
- `moai lane-limit-resume`은 GLM 사용 한도가 멈춰 세운 레인들을 보고합니다.
- `moai lane-resume-note`는 카드의 재개 노트를 쓰고 `moai lane-resume-check`가 코멘트에서 그것을 다시 읽으며, `moai lane-duty-line`은 리더가 레인에 입력할 줄을 출력하고, `moai lane-stop-hook`은 제거된 레인 Stop 훅에 답하고, `moai lane-env`은 레인의 cargo 폴더를 출력하고, `moai host-wake`는 호스트 어댑터로 웨이크 한 번을 수행합니다.

## 리더 도우미와 흐름 건강

`moai leader`는 조율 창이 읽는 것을 읽고, `moai leader-tick`은 감독 틱 하나를 돌리고, `moai leader-round`는 리더의 레인별 행동 목록을 만들고, `moai leader-pulse`는 주기 라운드 지시를 출력하고, `moai leader-run`은 프로젝트의 감독 리스를 잡거나 끝내거나 읽습니다. 흐름 자신의 건강은 측정하지 추측하지 않습니다. `moai flow-measure`는 카드 흐름의 단계들이 얼마나 걸렸는지 보고하고, `moai flow-wip-check`는 열린 풀 리퀘스트를 WIP 캡(한 번에 진행 중일 수 있는 수의 상한)과 비교해 검사합니다.

## 다음으로 볼 곳

[카드](/ko/workflow/cards/)는 디스패치가 넘겨주는 것이고, [리뷰와 머지](/ko/workflow/review-and-merge/)는 레인이 제출한 뒤 리더가 돌리는 감사 라운드입니다.
