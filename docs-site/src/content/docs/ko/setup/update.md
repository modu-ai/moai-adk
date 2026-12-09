---
title: 업데이트와 복구
description: 설치된 패키지에서 MoAI를 갱신하고, 쓰기를 호스트별로 적용하고, 갱신이 호스트를 pending으로 남겨 두었을 때 복구합니다.
sidebar:
  order: 4
source_blob: "927b63e49dd943e240bde83dac4bb048286d3489"
---

`moai update`는 설치된 패키지에서 MoAI를 갱신합니다. 무엇을 쓸지 미리 보여 주고, 한 번 묻고, 예라고 답했을 때만 씁니다. 갱신이 **호스트**(이 머신의 Claude Code 설치)를 중간에 멈춘 상태(시작은 했지만 끝나지 않은 상태)로 남기면, 복구 명령어가 그것을 보여 주고 되돌립니다. 이 페이지는 갱신 명령어, 그 아래의 저수준 plan/apply 쌍, 복구, 그리고 apply 한 번이 게시한 파일을 고치는 방법을 설명합니다.

```mermaid
flowchart TD
    upd["moai update<br/>미리 보고, 한 번 묻고, 씀"] --> done["호스트 커밋됨"]
    upd -->|"호스트가 pending으로 남음"| rp["recovery-plan<br/>복구를 미리 봄"]
    rp --> ra["recovery-apply<br/>그 호스트의 갱신을 되돌림"]
```

## moai update

`moai update`는 이 바이너리와 함께 온 패키지에서 호스트에 필요한 사본을 설치합니다. 설치하는 것은 `moai` 스킬(Claude Code가 워크플로를 실행하려고 불러오는 지침 패키지), 기본 에이전트, 호스트 설정 파일 안의 MoAI 관리 절입니다. 무엇을 확인했는지, 무엇이 바뀌는지, 다음에 무엇을 할지 보여 준 다음 한 번 묻고, 예라고 답해야만 씁니다. 물어볼 수 없는 실행에서는 미리보기의 다이제스트를 대신 넘깁니다. 형식은 `moai update --confirm <plan-digest>`입니다. 터미널에서는 읽기 쉬운 요약이 나오고, 파이프에는 JSON 봉투가 나가며, `--json`은 터미널에서도 봉투를 요청합니다. 이미 모두 설치되어 최신이면 그렇다고 알려 줍니다.

갱신에는 Go 시절의 정리 작업도 들어 있으며, 각 작업은 자기 확인 옵션 뒤에 있습니다. Go 잔여물 보관(`--confirm-cleanup`), Go `~/.moai` 항목 은퇴(`--confirm-home`), 정리 단계(`--confirm-tidy`), `moai` 이름 스크립트를 이 빌드로 바꾸기(`--confirm-switch`), Go 세대 git 훅 교체(`--confirm-git-hooks`)입니다. 충돌한 파일에는 따로 `--confirm-conflict-replace` 옵션이 있고(아래 참고), PATH의 첫 `moai`가 v3인 경우에도 `--confirm-go-aside <token>`이 따로 있고, 이 옵션은 단독으로 실행됩니다([v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/) 참고). `--confirm` 없이는 각각 미리보기로 남습니다. 이 정리 작업은 모두 [v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/)에서 다룹니다.

기억해 둘 경계가 둘 있습니다.

- `moai update`는 호스트 사본을 갱신하며, 프로젝트가 적용한 파일은 갱신하지 않습니다. 프로젝트가 적용한 파일이 설치된 빌드보다 오래되었을 때 어떻게 되는지는 아래 "프로젝트가 뒤처졌을 때"에서 설명합니다.
- `moai update`는 훅이 없는 곳에 훅을 설치하지 않습니다. 이미 MoAI 훅 집합을 설치한 프로젝트는 갱신이 그 집합을 다시 쓰고, 훅을 원하는 프로젝트는 먼저 `hooks-plan`과 `hooks-apply`를 실행합니다([호스트 설정](/ko/setup/host-settings/) 참고).

## 설치나 업데이트가 끝날 때

**마지막 안내.** 터미널에서 스킬과 에이전트까지 갖춰진 설치가 끝나거나, `moai update`가 최신 상태 또는 전부 적용으로 끝나면 마지막에 네 줄을 보여 줍니다. 내용은 공식 문서 위치(https://adk.mo.ai.kr)와 GitHub star 요청(https://github.com/modu-ai/moai-adk)입니다. 두 문장은 사용자 언어가 한국어·일본어·중국어이면 그 언어로, 그 밖에는 영어로 나옵니다. 실패했거나, 거절했거나, 남은 일이 있는 실행에는 나오지 않고, 파이프 출력과 `--json` 출력에도 없습니다. 이 안내를 보여 줄 때는 네트워크를 쓰지 않고 파일도 쓰지 않습니다.

**MoAI 개선 참여.** 터미널에서는 설치 스크립트와 `moai update`가 안내에 앞서 참여할지 한 번 묻습니다(Enter는 예). 이때 보내는 것은 없습니다. 참여한 사용자의 터미널에서 `moai` 자체가 비정상 종료하면 가린 이슈 초안을 보여 줍니다. 초안에는 버전, 운영체제, 명령 이름, 소스 위치, 그리고 값·경로·이름을 가린 오류 한 줄이 들어갑니다. 그다음 보낼지 묻고, 기본값은 아니오입니다. 예라고 답하면 사용자의 `gh` 계정으로 공개 저장소 github.com/modu-ai/moai-adk에 올립니다. 로그인한 `gh`가 없으면 초안과 새 이슈 주소만 보여 줍니다. 같은 오류는 두 번 묻지 않습니다. CI, 파이프, Claude Code 세션에서는 묻지 않으며, `--yes`로 실행한 설치도 묻지 않습니다.

`moai participation`은 지금 답을 보여 주고, `moai participation off`와 `on`은 답을 바꿉니다. 답은 `~/.moai/config/participation.yaml`에 둡니다.

## 파일이 충돌할 때

미리보기는 파일의 바이트가 MoAI가 쓸 내용과 다른데 MoAI가 그 파일을 썼다는 기록도 없으면 그 파일을 `conflict`로 표시합니다. 직접 고친 파일이거나, 이전 설치가 기록을 남기지 않은 경우입니다. 갱신은 충돌한 파일을 스스로 덮어쓰지 않습니다. 스킬, 에이전트, 규칙 파일(`~/.claude/rules/moai.md`, `~/.claude/rules/moai-flow.md`)에는 대신 교체 제안이 미리보기에 나옵니다. 제안은 파일 목록, 백업 폴더, **확인 토큰**(계층, 호스트, 각 파일의 정확한 바이트에 묶인 짧은 코드)을 보여 줍니다. 확인하는 실행에 그 토큰을 더하세요.

```sh
moai update --confirm <plan-digest> --confirm-conflict-replace <token>
```

토큰을 주면 갱신은 그 계층에서 충돌한 파일을 모두 먼저 `~/.moai/backups/`에 복사하고(스킬은 `<UTC>-<host>-conflict`, 에이전트는 `<UTC>-claude-agents-conflict`, 규칙은 `<UTC>-claude-routing-conflict`), 복사본을 다시 읽어 확인한 다음에야 패키지 바이트를 씁니다. 복사가 실패하거나 미리보기 뒤에 파일이 바뀌었으면 그 계층의 충돌 파일은 하나도 쓰지 않습니다. 토큰이 없으면 모든 파일이 그대로 남고, 계획에 없는 토큰은 아무것도 쓰기 전에 갱신을 멈춥니다. 토큰 하나는 계층 하나를 덮으므로 에이전트와 규칙은 각자의 토큰으로 교체하세요. 링크, 계층 폴더 밖의 파일, 예전의 flat 에이전트 파일(터미널이 하나씩 묻습니다), 백업을 만들 수 없는 홈 상태 폴더에는 교체 제안이 없으며, 미리보기가 남은 일을 알려 줍니다.

## plan/apply 쌍

`moai update-plan <home> <stage>`는 갱신이 호스트 사본에 쓸 내용을 호스트별로 미리 봅니다. `update` 아래의 저수준 단계입니다. MoAI를 갱신하려면 `update`를 실행하세요. 설치된 패키지로 미리 보고 한 번 묻습니다. 프로젝트 자체의 파일을 미리 보려면 `project-update-plan`을 실행하세요([프로젝트 설정](/ko/workflow/project-setup/) 참고). `update-plan`은 홈 폴더와 스테이징된 패키지(`SKILL.md`가 들어 있는 패키지 디렉터리로, update-apply가 적용하는 원본 상태)가 둘 다 준비되어 있을 때만 쓰세요. `moai update-apply`는 그 미리보기를 호스트별로 적용합니다. plan은 표준 입력으로 들어오며 같은 입력으로 다시 계산한 결과와 일치해야 합니다.

## 복구

`moai recovery-plan <home>`은 갱신이 pending으로 남긴 호스트를 어떻게 복구할지 미리 봅니다. 시작과 커밋 사이에서 멈춘 호스트 사본이 어느 것인지 읽기 전용으로 보여 줍니다. `moai recovery-apply`는 그 pending 호스트에서 해당 갱신의 변경만 되돌리며, 같은 규칙을 따릅니다. plan은 표준 입력으로 들어오며 다시 계산한 결과와 일치해야 합니다.

## apply 한 번 고치기

`moai apply-recover --receipt <id> <project>`는 apply 한 번이 게시한 파일만, 그 apply의 receipt(실행 기록)를 보고 정확히 되돌립니다. apply 이후에 바뀐 파일은 건너뛰며, 덮어쓰지 않습니다.

## 프로젝트가 뒤처졌을 때

MoAI는 프로젝트의 generation manifest에 프로젝트 파일을 마지막으로 적용한 빌드를 기록합니다. 그 기록이 지금 설치된 moai보다 오래되면, 세션 시작 텍스트에 `/moai update`를 실행하라고 여러분에게 알리는 문장이 하나 들어가고, 상태 줄의 MoAI 항목은 빌드 뒤에 `(🙏 /moai update)`를 붙여 보여 줍니다. 업데이트를 적용하면 현재 빌드가 다시 기록되고 두 알림이 모두 사라집니다. 이 세대가 한 번도 적용하지 않은 프로젝트에는 두 알림이 모두 없습니다. 두 표시에 대한 설명은 [프로젝트 설정](/ko/workflow/project-setup/)과 [호스트 설정](/ko/setup/host-settings/)에 있습니다.

## MoAI가 설치되는 곳

설치 스크립트([설치](/ko/start/install/) 참고)는 각 버전을 `~/.moai/versions/<version>/bin/moai`에 두고 `moai` 명령어를 `~/.moai/path`에서 링크하므로 버전들이 나란히 놓이고, 업그레이드는 링크 하나만 교체하면 됩니다. 첫 v4 릴리스 전까지 스크립트는 여전히 Go 판을 내어 주며, v4는 소스에서 빌드합니다.

## 다음으로 갈 곳

[호스트 설정](/ko/setup/host-settings/)은 갱신이 새로 고치는 대상을, [설치](/ko/start/install/)는 이 명령어들이 최신으로 유지하는 첫 설치를 설명합니다.
