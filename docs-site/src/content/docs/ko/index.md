---
title: Claude Code용 에이전틱 개발 키트 (Agentic Development Kit)
description: "Rust로 만든 오픈소스 에이전틱 개발 키트(Agentic Development Kit). Claude Code 안에서 SPEC 기반 워크플로 하나로 계획부터 랜딩까지, 다른 세션의 독립 코드 리뷰, 변경마다 git worktree 하나."
sidebar:
  order: 1
hero:
  tagline: 계획부터 랜딩까지 하나의 워크플로, 모든 단계에 기록된 증거.
  actions:
    - text: 설치
      link: /ko/start/install/
    - text: 동작 방식
      link: /ko/concepts/how-it-works/
      variant: secondary
source_blob: "10e322f47a9628bb1ab54c49ba3ac2b8c7d6db86"
---

![MoAI-ADK(Agentic Development Kit): 해 질 녘 해안에 선 모아이 석상을 그린 픽셀 아트](../../../assets/moai-adk-og.jpg)

MoAI-ADK는 공유 `moai` 스킬 하나로, Claude Code 안에서 **계획 → 구현 → 실제 검증 → 독립 리뷰(위험한 변경) → 랜딩**을 하나의 흐름으로 돌린다. 이름은 모두의AI('모두를 위한 AI')에서 왔다. 여러 세션이 나란히 일해도 각 변경은 정확히 한 번만 랜딩된다(NeXT-Flow: **Work in parallel. Land once.**). 모든 단계는 기록된 증거를 남긴다. 실행한 명령, 그 출력, 종료 코드.

## 이것이 해 주는 것

- **요청마다 하나의 워크플로.** `/moai <request>`를 평소 쓰는 말로 입력하면, MoAI가 맞는 라우트를 골라 실행한다.
- **로컬 작업 장부.** 모든 변경은 수용 기준이 붙은 카드 하나이고, 카드의 상태는 세션이 바뀌어도 남는다.
- **변경마다 워크트리 하나.** 변경끼리 서로를 덮어쓰지 않고, 위험한 변경은 그 변경을 쓰지 않은 세션이 통과시켜야 랜딩된다.

## 지금 해 볼 일

1. 바이너리를 얻는다. 설치 프로그램을 실행한다 — macOS/Linux에서는 `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`, Windows PowerShell에서는 `irm https://adk.mo.ai.kr/install.ps1 | iex`. 자세한 내용과 옵션은 [설치](/ko/start/install/) 페이지에 있다.
2. `moai update`를 실행한다 — `moai` 스킬과 기본 에이전트를 사용자의 Claude Code에 설치한다.
3. 프로젝트 폴더에서 `moai cc`를 실행해 세션을 시작한다.
4. `/moai project`를 입력해 프로젝트를 설정한다.
5. `/moai <request>`를 입력한다 — 첫 요청, 평소 쓰는 말로.

## 흐름이 지키는 것

모든 변경은 그것을 판정하는 수용 기준이 붙은 카드를 받고, 모든 단계는 기록된 증거로 끝나며, 위험한 변경은 랜딩 전에 그 변경을 쓰지 않은 세션이 정확히 그 리비전을 리뷰하고, 랜딩 한 번이 그 변경을 통합 브랜치에 합친다. 말만으로는 아무것도 머지되지 않는다.

## 누구를 위한 것인가

Claude Code로 — 또는 같은 런처를 쓰는 z.ai GLM으로 — 소프트웨어를 만들면서, 모든 변경에 검증 기록이 남고 위험한 변경은 독립 리뷰를 거치기를 바라는 개발자와 팀. z.ai GLM을 쓴다면 설정은 [키와 모델](/ko/setup/keys-and-models/)에 있다.

## 혼자일 때와 팀일 때

NeXT-Flow는 격리된 병렬 에이전트 세션을 위한 개발자 한 사람의 흐름이고, 팀은 그 위에서 일한다.

| 층 | 하는 일 | 공유하는 것 |
| --- | --- | --- |
| 개인: NeXT-Flow | 카드, 워크트리, 로컬 통합 브랜치 랜딩 | 카드 장부는 공유하지 않음 |
| 팀: GitHub Flow 또는 git-flow | 그 브랜치에서 `main`으로 pull request, 사람의 리뷰, 머지 | SPEC, 코드, pull request 리뷰 |

카드 장부는 공유하지 않는다. git-flow를 쓰는 팀은 팀의 통합 브랜치로 pull request를 열고, 열려면 기본으로 꺼져 있는 `remote_copy` 설정이 필요하다. [Agentic Git Flow](/ko/concepts/agentic-git-flow/)를 본다.

## 다음으로

- [설치](/ko/start/install/) — `moai` 바이너리를 이 머신에 두고 설치를 확인한다.
- [동작 방식](/ko/concepts/how-it-works/) — `/moai`의 라우트, 기본 에이전트, 카드·SPEC·증거의 관계.
- [Agentic Git Flow](/ko/concepts/agentic-git-flow/) — "Work in parallel. Land once."의 바탕이 되는 브랜치, 워크트리, 랜딩, 릴리스.
