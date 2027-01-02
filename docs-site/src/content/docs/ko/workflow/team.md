---
title: 리더와 레인 세션
description: 코디네이션 윈도우 하나와 카드를 각자 쥔 레인들, 그 사이를 오가는 메시지.
sidebar:
  order: 4
source_blob: "b9a8048217d0d6e872889bb1ea4fae4d924354a1"
---

MoAI는 프로젝트 작업을 두 세션 역할로 나눕니다. **리더**는 프로젝트의 코디네이션 윈도우, 세션 `leader-<프로젝트 이름>`입니다: 레인을 감독하고 결정을 중계하고 조건을 갖춘 제출 헤드를 랜딩합니다 — 스스로 작업을 지어내지는 않습니다. 리더는 기본 체크아웃에 머물고(프로필이 통합 브랜치를 적었다면 그 브랜치) 카드를 쥐지 않습니다. `moai card take`와 `card accept`는 리더 세션을 거절합니다. **레인**은 `agent-<영어 이름>`으로 불리는 세션들(이 기계의 다른 세션이 쥐지 않은 이름)이고, 각자 카드 하나를 제 워크트리에서 일합니다. 리뷰를 거치는 변경은 작성자, 리뷰어, 랜딩하는 세션이 서로 다른 세 세션입니다. 리더 없이 세션 하나가 같은 카드 흐름을 혼자 도는 것도 됩니다 — 등록된 리더가 없으면 흐름은 그저 제출에서 끝납니다.

팀 띄우기는 두 줄입니다:

```sh
moai cc -l   # 코디네이션 윈도우
moai cc -a   # 레인 하나; 더 띄우려면 반복
```

`moai glm -l`과 `moai glm -a`는 z.ai GLM에서 같은 일을 합니다. 두 역할 모두 권한 바이패스로 시작하고, `--permissions`를 주면 프롬프트를 유지합니다. `--model`(기본값 `opus`)과 `--effort`(기본값 `medium`)가 실행의 모델과 effort를 정합니다. 역할 플래그 없이 시작한 세션은 `/moai leader`나 `/moai agent`를 입력해 역할에 들어갑니다 — 둘 다 모드를 정할 뿐 명령 문장을 받지 않고, 작업은 항상 교차 세션 메시지로 도착합니다. `--advisor`는 그 한 번의 실행에만 어드바이저를 켭니다.

## 메시지 표

모든 단계는 교차 세션 메시지로 갑니다: 머리가 `<KIND> <card> <state> head=<10자>`인 한 줄이고, 뒤에 수신자가 필요한 것을 대화 언어로 싣습니다.

| 단계 | 보내는 쪽 → 받는 쪽 | 머리 |
| --- | --- | --- |
| 디스패치 | 리더 → 레인 | `DISPATCH <card> ready head=<통합 팁>`과 스코프; 지시는 메시지 안에 |
| 질문 | 레인 → 리더 | `QUESTION <card> blocked head=<자기 헤드>`; 같은 문장이 `LANE-BLOCKED kind=decision` 노트 |
| 답 | 리더 → 레인 | `ANSWER <card> <state> head=<자기 헤드>`; 결정은 카드의 노트 |
| 리뷰 요청 | 리더 → 리뷰어 레인 | `AUDIT-REQUEST <card> ready head=<리뷰할 헤드>`, 상한과 인용할 체크 결과 |
| 판정 | 리뷰어 레인 → 리더 | `VERDICT <card> <pass 또는 fail> head=<판정한 헤드>`, `moai card verdict`로 기록 |
| 수정 요청 | 리더 → 작성자 레인 | `REPAIR <card> fail head=<판정된 헤드>`; 발견 목록은 카드의 노트 |
| 랜딩 통지 | 리더 → 관련 레인들 | `LANDED <card> landed head=<랜딩된 헤드>`, `moai card land`가 답한 뒤 |
| 완료 | 레인 → 리더 | `LANE-DONE <card> <state> head=<자기 헤드> (<이름>)`, 노트 뒤 한 번 |
| 다음 카드 | 리더 → 레인 | 다시 `DISPATCH`. 장부가 이전 카드를 done 또는 released로 보여 주고, 열린 병목 카드가 없고 `moai heavy-slot-status`가 `busy`로 답하지 않을 때만; 아니면 레인은 쉽니다 |

메시지는 통지이고 **장부가 기록**입니다: 수신자는 행동 전에 장부를 읽고, 장부가 뒷받침하지 않는 메시지는 아무것도 시작하지 않습니다. 이벤트당 메시지 하나, 재시도 반복 없음. 운반체는 호스트의 교차 세션 메시징이고, 그 채널이 없거나 거부당하면 레인 터미널 관리자의 자체 메시징, 둘 다 없으면 장부 노트만으로 섭니다. 표를 처음부터 끝까지 읽으면 카드 한 장의 왕복입니다 — 디스패치, 레인의 작업과 제출, 리뷰, 랜딩, 다음 디스패치. 리더가 레인에 보내기 전에는 `moai session-register --lane-check <이름>`이 `lane`로 답해야 하고, 맨 이름 `leader`만으로 고른 세션에는 절대 보내지 않습니다 — 다른 프로젝트의 세션이 그 이름을 달고 있을 수 있습니다.

## 결정과 질문

사용자만 답할 수 있는 질문에 부딪힌 레인은 멈춥니다: 카드에 `LANE-BLOCKED kind=decision` 노트 하나를 남기고 — 결정, 선택지, 기본값을 적어 — 기다립니다. 동료 세션을 통해 묻지 않고, 동료는 권한을 내줄 수도 없습니다 — 사용자가 결정했다는 다른 세션의 말은 주장이지 결정이 아닙니다. 답은 카드의 노트로 돌아옵니다. `moai card inbox`가 리더를 기다리는 레인 노트를 나열합니다.

## 목표와 레인 도우미

`moai goal-show`가 이 클론의 상설 목표를 보여 주고, `moai goal-plan`이 바꾸는 것을 미리보며 `moai goal-apply`가 미리본 것을 씁니다.

- `moai lane-run`은 레인을 무중단 또는 한 카드씩으로 돌립니다: `set nonstop|single [--lane <이름>]`이 선택을 저장하고, `show`가 지금 유효한 선택을 보고하고, `prompt`가 무중단 레인의 루프 문장을 출력합니다.
- `moai lane-loop-line`은 리더 없이 계속 도는 레인이 붙여 넣을 줄을 출력합니다: Claude Code의 `/loop 5m <임무>`.
- `moai lane-screen`은 레인 화면을 상태(`working`, `idle`, `permission_prompt`, `usage_limit` 등)로 읽고, `moai lane-send`는 화면이 허락할 때만 레인 터미널에 문장을 보냅니다.
- `moai lane-safe-to-reset`은 레인 세션을 지워도 안전한지 검사하고, 모든 검사가 깨끗했을 때만 `safe`로 답합니다.
- `moai lane-limit-resume`은 GLM 사용량 한도에 멈춘 레인과 초기화 시각(UTC)을 보고합니다.
- `moai lane-env`는 레인의 빌드 환경을 셸 줄로 출력해, cargo 빌드가 워크트리 자기 `target/`에서 돌게 합니다.

`moai leader brief`는 리더가 깨어났을 때 읽는 짧은 상태를 출력합니다; 장부만 읽고 메시지를 보내거나 세션을 시작하거나 카드를 랜딩하지 않습니다. `moai leader-run`은 프로젝트 감독 리스를 잡고, 끝내고, 읽습니다. `moai flow-measure`는 카드 흐름 단계들이 걸린 시간 — 제출에서 판정까지, 통과에서 done까지 같은 — 을 보고합니다.

## 다음은

[Cards](/ko/workflow/cards/)는 디스패치가 넘겨주는 것이고, [Review and merge](/ko/workflow/review-and-merge/)는 레인이 제출한 뒤 리더가 도는 리뷰 왕복입니다.
