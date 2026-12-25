---
title: 업데이트와 복구
description: 설치된 패키지에서 MoAI를 업데이트하고, 충돌한 파일을 교체하고, pending으로 남은 호스트를 복구하고, 뒤처진 프로젝트를 따라잡습니다.
sidebar:
  order: 4
source_blob: "cf8e030828693edbcc040b9fe912ca03e229dab5"
---

`moai update`는 이 바이너리와 함께 설치된 패키지에서 MoAI를 업데이트합니다. 쓸 내용을 미리 보여 주고, 한 번 묻고, 예라고 답했을 때만 씁니다. 중간에서 멈춘 것들, 곧 pending으로 남은 **호스트**(이 머신의 Claude Code 설치), 충돌한 파일, 적용한 파일이 설치된 빌드보다 뒤처진 프로젝트가 있다면 이 페이지가 각각의 해결 명령어를 안내합니다.

```mermaid
flowchart TD
    upd["moai update<br/>미리 보고, 한 번 묻고, 씀"] --> done["호스트 커밋됨"]
    upd -->|"호스트가 pending으로 남음"| rp["recovery-plan<br/>복구를 미리 봄"]
    rp --> ra["recovery-apply<br/>그곳의 업데이트를 되돌림"]
```

## 업데이트

`moai update`는 이 바이너리와 함께 온 패키지에서 호스트에 필요한 사본을 설치합니다. `moai` 스킬(Claude Code가 워크플로를 실행하려고 불러오는 지침 패키지), 기본 에이전트, 호스트 설정 파일 안의 MoAI 관리 절입니다. 무엇을 확인했는지, 무엇이 바뀌는지, 다음에 무엇을 할지 보여 준 뒤 한 번 묻고, 예라고 답해야만 씁니다. 물어볼 수 없는 실행은 미리보기의 다이제스트를 넘깁니다. `moai update --confirm <plan-digest>`. 터미널에서는 [화면 언어](#화면-언어)로 된 읽기 쉬운 요약이 나오고, 파이프에는 JSON 봉투가 나가며, `--json`은 터미널에서도 봉투를 요청합니다. 이미 모두 설치되어 최신이면 그렇다고 알려 줍니다.

`moai update`는 `moai` 바이너리를 내려받지 않습니다. 새 릴리스로 올리려면 [설치 스크립트](/ko/start/install/)를 다시 실행한 다음 `moai update`를 실행합니다.

경계가 둘 있습니다. `moai update`는 호스트 사본을 새로 고치지 프로젝트가 적용한 파일은 다루지 않습니다(뒤처진 프로젝트는 아래 절에 있습니다). 그리고 설치된 훅 집합은 다시 쓰지만 훅이 없는 곳에는 설치하지 않습니다. 훅을 원하는 프로젝트는 먼저 `hooks-plan`과 `hooks-apply`를 실행합니다([호스트 설정](/ko/setup/host-settings/) 참고).

Go 시절 정리 작업은 각자의 확인 옵션 뒤에서 실행됩니다. Go 잔여물 보관(`--confirm-cleanup`), Go `~/.moai` 항목 은퇴(`--confirm-home`), 정리 단계(`--confirm-tidy`), `moai` 이름 스크립트를 이 빌드로 전환(`--confirm-switch`), Go 세대 git 훅 교체(`--confirm-git-hooks`), PATH의 첫 v3 `moai` 치우기(`--confirm-go-aside <token>`, 단독으로 실행됨). `--confirm`이 없으면 각각 미리보기로 남습니다. 이 작업은 [v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/)에 속합니다.

## 화면 언어

`moai update`의 화면과 `moai config models --ask`의 질문은 실행마다 화면 언어 하나로 나옵니다. 지원하는 언어는 한국어(`ko`), 영어(`en`), 일본어(`ja`), 중국어(`zh`)입니다. 아래 순서에서 값이 있는 첫 항목이 언어를 정합니다.

1. `MOAI_LANG`
2. 프로젝트의 `.moai/project.yaml`에 있는 `language.user_chat`
3. 홈 폴더에 기록된 대화 언어
4. 로캘 변수 `LC_ALL`, `LC_MESSAGES`, `LANG`(이 순서대로)

어디에도 값이 없으면 영어입니다. 그 밖의 언어를 가리키는 값도 영어이며, 이때 뒤의 항목은 보지 않습니다. `MOAI_LANG=fr`이면 `ko`로 설정한 프로젝트에서도 영어입니다. 한 번의 실행에만 언어를 지정하려면 다음과 같이 합니다.

```sh
MOAI_LANG=ko moai update
```

오류 메시지와 실패 사유는 영어 그대로이고, `--help`와 `--json` 출력도 영어입니다. 파이프(터미널이 아닌 곳)로 나가는 출력과 quiet 출력(`MOAI_OUTPUT=quiet`)은 언어에 따라 달라지지 않습니다.

## 파일이 충돌할 때

미리보기는 파일의 바이트가 MoAI가 쓸 내용과 다른데 MoAI가 그 파일을 썼다는 기록도 없으면 그 파일을 `conflict`로 표시합니다. 직접 고쳤거나, 이전 설치가 기록을 남기지 않은 경우입니다. 업데이트는 충돌을 스스로 덮어쓰지 않습니다. 스킬, 에이전트, 규칙 파일(`~/.claude/rules/moai.md`, `~/.claude/rules/moai-flow.md`)에는 미리보기가 교체를 제안합니다. 파일 목록, 백업 폴더, 그리고 계층과 호스트, 각 파일의 정확한 바이트에 묶인 **확인 토큰**을 알려 줍니다. 확인하는 실행에 이 토큰을 더하세요.

```sh
moai update --confirm <plan-digest> --confirm-conflict-replace <token>
```

토큰을 주면 업데이트는 그 계층의 충돌 파일을 모두 먼저 `~/.moai/backups/`에 복사하고, 각 복사본을 다시 읽어 확인한 뒤에야 패키지 바이트를 씁니다. 복사가 실패하거나 미리보기 뒤에 파일이 바뀌었으면 그 계층의 충돌 파일은 하나도 쓰이지 않습니다. 토큰이 없으면 모든 파일이 그대로이고, plan에 없는 토큰은 아무것도 쓰기 전에 업데이트를 멈춥니다. 토큰 하나는 계층 하나를 덮으므로 에이전트와 규칙은 각자의 토큰이 필요합니다.

## 저수준 plan/apply 쌍

`moai update-plan <home> <stage>`는 업데이트가 호스트 사본에 쓸 내용을 호스트별로 미리 보고, `moai update-apply`가 그 미리보기를 적용합니다. 둘은 `update` 아래의 저수준 단계입니다. MoAI를 업데이트하려면 `update`를 실행하고, 프로젝트 자체 파일을 미리 보려면 `project-update-plan`을 실행합니다([프로젝트 설정](/ko/workflow/project-setup/) 참고). 이 쌍은 홈 폴더와 스테이징된 패키지(`SKILL.md`가 들어 있는 패키지 디렉터리)를 둘 다 갖고 있을 때만 씁니다. plan은 표준 입력으로 들어오며 같은 입력을 다시 계산한 결과와 일치해야 합니다.

## 복구

`moai recovery-plan <home>`은 업데이트가 pending으로 남긴 호스트의 복구를 미리 봅니다. 시작과 커밋 사이에서 멈춘 호스트 사본이 어느 것인지 보여 주는 읽기 전용 화면입니다. `moai recovery-apply`는 그 호스트에서 해당 업데이트의 변경만 되돌리고, plan은 표준 입력으로 들어오며 다시 계산한 결과와 일치해야 합니다. apply 한 번을 되돌리려면: `moai apply-recover --receipt <id> <project>`는 apply가 게시한 파일만 정확히 되돌리고, 그 뒤에 바뀐 파일은 건너뛰며 덮어쓰지 않습니다.

## 프로젝트가 뒤처졌을 때

MoAI는 프로젝트의 generation manifest에 프로젝트 파일을 마지막으로 적용한 빌드를 기록합니다. 그 기록이 지금 설치된 moai보다 오래되면 세션 시작 텍스트에 `/moai update`를 실행하게 하라는 문장이 하나 들어가고, 상태 줄의 MoAI 항목은 빌드 뒤에 `(🙏 /moai update)`를 붙여 보여 줍니다. 업데이트를 적용하면 현재 빌드가 다시 기록되고 두 알림이 모두 사라집니다. 이 세대가 한 번도 적용하지 않은 프로젝트에는 어느 알림도 없습니다. 두 표시는 [프로젝트 설정](/ko/workflow/project-setup/)과 [호스트 설정](/ko/setup/host-settings/)에 설명되어 있습니다.

## 마지막 안내

터미널에서 스킬과 에이전트가 제자리에 놓인 채로 끝나는 설치와, 최신 또는 전부 적용으로 끝나는 `moai update`는 네 줄로 마무리합니다. 공식 문서 위치(https://adk.mo.ai.kr)와 GitHub star 요청(https://github.com/modu-ai/moai-adk)입니다. 두 문장은 한국어·일본어·중국어·영어 중 하나로 나오며, [화면 언어](#화면-언어)와 같은 순서로 정합니다. 실패했거나 거절했거나 남은 일이 있는 실행에는 나오지 않고, 파이프 출력과 `--json` 출력에도 없습니다. 이 안내는 네트워크를 쓰지 않고 파일도 쓰지 않습니다.

## MoAI가 설치되는 곳

설치 스크립트([설치](/ko/start/install/) 참고)는 각 버전을 `~/.moai/versions/<version>/bin/moai`에 두고 `moai` 명령어를 `~/.moai/path`에서 링크합니다. 버전들이 나란히 놓이고 업그레이드는 링크 하나만 교체합니다. 스크립트는 v4 릴리스를 설치하며, 소스에서 빌드하는 것이 다른 방법입니다.

## 다음으로 갈 곳

[호스트 설정](/ko/setup/host-settings/)은 업데이트가 새로 고치는 대상이고, [설치](/ko/start/install/)는 이 명령어들이 최신으로 유지하는 첫 설치입니다.
