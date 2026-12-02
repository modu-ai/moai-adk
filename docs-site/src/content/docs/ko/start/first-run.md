---
title: 첫 실행
description: 첫 세션의 순서 — 스킬과 에이전트 설치, 세션 시작, 프로젝트 설정, 첫 요청.
sidebar:
  order: 2
source_blob: "56a4fa50cad120201b8344290a34d713cb087858"
---

바이너리가 머신에 있으면([설치](/ko/start/install/)), 첫 세션은 한 가지 순서를 따릅니다: 호스트 사본을 업데이트하고, 프로젝트 폴더에서 세션을 시작하고, 프로젝트를 설정한 다음, 첫 요청을 보냅니다.

```mermaid
flowchart TB
    install["moai 바이너리 설치<br/>한 줄 스크립트(소스 빌드는 CONTRIBUTING)"] --> update["moai update<br/>스킬과 에이전트를 설치"]
    update --> cc["프로젝트 폴더에서 moai cc<br/>Claude Code 세션을 시작"]
    cc --> project["/moai project<br/>감지, 인터뷰, 프로파일 작성"]
    project --> request["첫 요청<br/>Claude Code 대화창에 /moai <요청> 입력"]
```

## 1. `moai update`

`moai update`는 발견한 Claude Code에 `moai` 스킬(워크플로를 돌리기 위해 Claude Code가 읽어 들이는 지침 패키지)과 기본 에이전트(워크플로가 단계를 넘겨주는 보조 세션)를 설치합니다. MoAI가 관리하는 파일(스킬, 기본 에이전트, 호스트 설정의 MoAI 관리 섹션)은 새 판으로 바뀌고, 여러분이 직접 쓴 내용과 프로젝트 데이터는 그대로 남아요. 무엇을 쓰는지 보여 준 다음에 묻고, 예라고 답해야만 씁니다. 업데이트가 쓴 내용은 나중에 [업데이트와 복구](/ko/setup/update/)의 복구 명령으로 되돌릴 수 있습니다. 설치 관리자가 이 단계를 다음 단계로 출력하는 경우는 스킬이 아직 설치되지 않았을 때뿐입니다 — 이미 설치된 머신은 세션 시작으로 바로 건너뜁니다. 한 번 설치되면 여러분이 시작하는 모든 세션이 같은 워크플로 텍스트를 등에 두고 동작합니다.

## 2. 프로젝트 폴더에서 `moai cc`

프로젝트 폴더를 만들거나 들어가서 그 안에서 세션을 시작합니다:

```sh
moai cc
```

이것은 런처 기본값으로 **세션**(여러분의 프로젝트 폴더에서 작업하는 Claude Code 대화 하나)을 시작합니다. `moai glm`은 같은 세션을 z.ai GLM 위에서 시작합니다. 실행 옵션 — `--model`, `--effort`, `--name`, `--permissions`, `--dry-run` — 은 [세션](/ko/setup/sessions/)에 정리되어 있습니다. 세션은 역할 없이 시작하며, 프로젝트 설정에 역할은 필요 없습니다.

## 3. 세션 안에서 `/moai project`

`/moai project`를 첫 메시지로 입력합니다. MoAI는 프로젝트의 사실 — 언어, 매니페스트, 이미 있는 MoAI 폴더 — 을 감지하고, 항목별로 인터뷰를 진행해 여러분이 확인한 도구와 방법을 기록하고, 코드 맵(프로젝트 파일과 심볼을 미리 만들어 둔 인덱스)을 제안합니다. 답변은 프로젝트 **프로파일**(프로젝트에 대해 기록된 사실: 언어, 도구, 방법, 호스트, 워크플로 설정)이 되어 프로젝트의 `.moai/project.yaml`에 쓰입니다. 인터뷰 뒤에 있는 명령어와, 갱신하거나 다시 실행할 때의 동작은 [프로젝트 설정](/ko/workflow/project-setup/)에 있습니다.

## 첫 요청

설정이 끝나면 첫 요청을 보냅니다: Claude Code 대화창에 `/moai <요청>`을 입력합니다 — 요청은 여러분의 말로 쓰면 됩니다. 예: `/moai read this project and summarize how the retry logic works`. MoAI는 요청에 맞는 **라우트**(요청 종류마다 MoAI가 따르는 이름 붙은 패턴)를 골라 실행합니다 — READ, PLAN, RUN, AUDIT, SYNC, PROJECT, UPDATE, AGENT 또는 LEADER — 라우트 단어는 직접 입력할 필요가 없습니다. 라우트의 보조 에이전트들이 한 단계씩 작업하고, 세션은 증거와 함께 보고합니다: 실행된 명령어와 그 결과입니다.

## 다음으로 읽을 것

[동작 방식](/ko/concepts/how-it-works/)이 라우트, 기본 에이전트, 그리고 카드·SPEC·증거가 어떻게 이어지는지 설명합니다 — 나머지 워크플로 페이지들이 쓰는 어휘입니다.
