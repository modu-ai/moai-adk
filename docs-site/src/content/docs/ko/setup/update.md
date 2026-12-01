---
title: 업데이트와 복구
description: 설치된 패키지에서 MoAI를 갱신하고, 쓰기를 호스트별로 적용하고, 갱신이 호스트를 pending으로 남겨 두었을 때 복구합니다.
sidebar:
  order: 4
source_blob: "deeef3139d38069985c85449310cf3488edca3fa"
---

`moai update`는 설치된 패키지에서 MoAI를 갱신합니다. 쓸 것을 미리 보고, 한 번 묻고, 예일 때만 씁니다. 갱신이 **호스트**(이 머신의 Claude Code 설치)를 반쯤 — 시작했지만 끝내지 못한 — 남겨 두면 복구 명령어들이 그것을 보여 주고 되돌립니다. 이 페이지는 갱신 명령어와 그 저수준 plan/apply 쌍, 복구, 그리고 하나의 apply가 발행한 파일 수리를 다룹니다.

```mermaid
flowchart LR
    upd["moai update<br/>미리 보고, 한 번 묻고, 씀"] --> done["호스트들이 committed됨"]
    upd -->|"호스트가 pending으로 남음"| rp["recovery-plan<br/>복구를 미리 봄"]
    rp --> ra["recovery-apply<br/>그곳의 갱신을 되돌림"]
```

## moai update

`moai update`는 이 바이너리와 함께 온 패키지에서 호스트가 필요로 하는 사본을 설치합니다. `moai` 스킬(워크플로를 돌리기 위해 Claude Code가 읽어 들이는 지침 패키지)과 기본 에이전트, 그리고 호스트 설정 파일 안의 MoAI 관리 절입니다. 무엇을 검사했는지, 무엇이 바뀌는지, 다음에 무엇을 할지 보여 준 다음 한 번 묻습니다. 예일 때만 씁니다. 묻지 못하는 실행은 미리보기의 다이제스트를 대신 넘깁니다. `moai update --confirm <plan-digest>`. 터미널에서는 읽기 좋은 요약이고, 파이프에는 JSON 봉투가 갑니다. 이미 모두 설치되어 최신이면 그렇게 말합니다.

갱신은 Go 시대의 정리를 자기 확인 토큰 뒤에 함께 실습니다(Go 잔여물 보관, `~/.moai`의 Go 항목 은퇴, 정돈 단계, 명령어 이름 전환) — 그것들은 [Go 세대에서 옮기기](/ko/start/migrate-from-go/)에 속합니다.

기억해 둘 경계가 둘 있습니다:

- `moai update`는 호스트 사본을 새로 고치지, 프로젝트의 적용 파일은 아닙니다. 프로젝트의 적용 파일이 설치된 빌드보다 오래되었다는 것의 의미는 다음 절입니다.
- `moai update`는 훅이 없는 곳에 절대 설치하지 않습니다. MoAI 훅 집합을 이미 설치한 프로젝트는 갱신이 그 집합을 다시 쓰고, 훅을 원하는 프로젝트는 먼저 `hooks-plan`과 `hooks-apply`를 돌립니다([호스트 설정](/ko/setup/host-settings/) 참고).

## plan/apply 쌍

`moai update-plan <home> <stage>`는 갱신이 호스트 사본에 쓰는 것을 호스트별로 미리 봅니다. `update` 아래의 저수준 단계입니다. MoAI를 갱신하려면 `update`를 돌립니다 — 설치된 패키지로 미리 보고 한 번 묻습니다. 프로젝트 자신의 파일을 미리 보려면 `project-update-plan`을 돌립니다([프로젝트 설정](/ko/workflow/project-setup/) 참고). `update-plan`은 홈 폴더와 스테이지된 패키지(`SKILL.md`를 실은, update-apply가 적용하는 패키지 디렉터리)를 둘 다 쥐고 있을 때만 쓰세요. `moai update-apply`가 그 미리보기를 호스트별로 적용합니다. plan은 표준 입력으로 오고, 같은 입력의 새로운 재계산과 일치해야 합니다.

## 복구

`moai recovery-plan <home>`은 갱신이 pending으로 남겨 둔 호스트들의 복구를 미리 봅니다 — 시작됨과 committed 사이에서 멈춘 호스트 사본의 읽기 전용 보기입니다. `moai recovery-apply`는 그 pending 호스트들에서 그 갱신의 변경만 되돌립니다. 같은 규율 아래에서입니다. plan은 표준 입력으로 오고 새로운 재계산과 일치해야 합니다.

## 하나의 apply 수리

`moai apply-recover --receipt <id> <project>`는 하나의 apply가 발행한 파일들을 정확히, 그 apply의 리시트에서 되돌립니다. apply 뒤에 바뀐 파일은 덮어쓰지 않고 건너뜁니다.

## 프로젝트가 뒤처졌을 때

MoAI는 프로젝트의 생성 매니페스트에 마지막으로 적용한 빌드를 기록합니다. 그 기록이 지금 설치된 moai보다 오래되면, 세션 시작 텍스트가 사용자에게 `/moai update`를 실행해 달라고 부탁하는 한 문장을 실고, 상태 줄의 MoAI 항목이 빌드 뒤에 `(🔄 need update!)`를 보여 줍니다. 갱신을 적용하면 현재 빌드를 다시 기록하고 두 알림이 사라집니다. 이 세대가 한 번도 적용한 적 없는 프로젝트는 어느 알림도 가지지 않습니다 — 두 표시는 [프로젝트 설정](/ko/workflow/project-setup/)과 [호스트 설정](/ko/setup/host-settings/)을 참고하세요.

## MoAI가 설치되는 곳

릴리스 설치는 각 버전을 `~/.moai/versions/<version>/bin/moai`에 두고 `moai` 명령어를 `~/.moai/path`에서 링크합니다. 버전들이 나란히 있고 갱신은 링크만 갈아끼웁니다. `bin-names-plan`과 `bin-names-apply` 도우미가 이 빌드의 버전 폴더 안의 링크를 관리합니다 — [설치](/ko/start/install/) 참고.

## 다음으로 볼 곳

[호스트 설정](/ko/setup/host-settings/)은 갱신이 새로 고치는 것이고, [설치](/ko/start/install/)는 이 명령어들이 최신으로 유지하는 첫 설치입니다.
