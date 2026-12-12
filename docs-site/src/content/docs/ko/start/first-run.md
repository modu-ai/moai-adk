---
title: 첫 실행
description: 첫 세션의 순서 — 스킬과 에이전트 설치, 세션 시작, 프로젝트 설정, 첫 요청.
sidebar:
  order: 2
source_blob: "02815ca7be97820e7809981af99b808b431f355f"
---

바이너리가 머신에 있으면([설치](/ko/start/install/)) 첫 세션은 `moai --help`가 출력하는 순서를 따른다. 업데이트 → 세션 시작 → 프로젝트 설정 → 첫 요청.

## 1. `moai update`

`moai update`는 발견한 Claude Code에 `moai` 스킬과 기본 에이전트를 설치한다. 쓰려는 것을 보여 주고 묻는다. 예라고 답해야만 쓴다. 직접 쓴 내용과 프로젝트 자체의 데이터는 그대로이고, 복구 명령은 [업데이트](/ko/setup/update/)에 있다. 소스에서 빌드했다면 직접 실행한다 — 설치 스크립트는 이 단계를 제안한다.

## 2. 프로젝트 폴더에서 `moai cc`

프로젝트 폴더를 만들거나 들어가서 실행한다.

```sh
moai cc
```

역할 없는 Claude Code 세션 하나를 시작한다. `moai glm`은 같은 세션을 z.ai GLM에서 시작하고, 실행 옵션은 [세션](/ko/setup/sessions/)에 나열되어 있다.

## 3. `/moai project`

첫 메시지로 `/moai project`를 입력한다. MoAI는 프로젝트의 사실을 감지하고 항목별로 인터뷰하며, 확인한 도구와 방법을 기록하고 코드 맵을 제안한다. 답은 `.moai/project.yaml`의 프로젝트 프로필이 된다. 인터뷰 뒤에 있는 명령은 [프로젝트 설정](/ko/workflow/project-setup/)이 다룬다.

## 4. 첫 요청

`/moai <request>`를 입력한다. 요청은 평소 쓰는 말로 — 예: `/moai read this project and summarize how the retry logic works`. MoAI가 맞는 라우트를 골라 실행하고, 증거가 돌아온다. 실행한 명령과 그 결과.

[동작 방식](/ko/concepts/how-it-works/)은 나머지 문서가 쓰는 용어를 설명한다.
