---
title: 문서
description: 각 SPEC의 사용자 문서를 모아 가이드에 합치고, 번역을 동기화된 상태로 유지합니다.
sidebar:
  order: 7
source_blob: "11e0318edd5619b344227edcfa13ca8f88e700a1"
---

SPEC은 사용자용 `## Docs` 섹션을 담을 수 있습니다. 프로젝트의 독자를 위해 쓴, 그 변경이 독자에게 무엇을 뜻하는지 말하는 텍스트입니다. docs 명령어들은 그 텍스트를 SPEC에서 가이드로 옮기고, 번역이 영어 원본과 어긋나지 않게 지킵니다. 워크플로의 sync 단계에서는 `moai-docs` 에이전트 하나가 문서 수정과 SPEC의 `## Result`를 씁니다.

## SPEC에서 가이드로

```mermaid
flowchart TD
    spec["SPEC이 담는<br/>사용자 Docs 섹션"] --> inbox["docs-inbox가 그것을<br/>docs/guide/_inbox에 씀"]
    inbox --> status["docs-status가 인박스 항목과<br/>아직 합쳐지지 않은 SPEC 문서를 나열"]
    status --> guide["가이드 페이지의 sources에<br/>합쳐 넣은 SPEC id가 적힘"]
    collect["docs-collect가 각 SPEC의<br/>사용자 문서를 출력"] --> guide
```

- `moai docs-inbox <SPEC id>`는 SPEC의 Docs 섹션을 `docs/guide/_inbox/<SPEC id>.md`에 씁니다. 헤더(SPEC id, 제목, 생성일, 텍스트의 다이제스트)와 템플릿 안내를 뺀 텍스트가 들어 있습니다. 아직 어떤 가이드 페이지도 합쳐 넣지 않은 사용자 텍스트가 머무는 곳입니다. 파일은 그것이 설명하는 변경과 함께 커밋합니다. 다시 실행해도 같은 바이트를 씁니다. 그 텍스트가 없는 SPEC에는 아무것도 쓰지 않고 거절합니다.
- `moai docs-status`는 SPEC을 이름으로 든 가이드 페이지가 없는 인박스 항목(`unfolded`)과, 사용자 텍스트가 있지만 인박스에도 없고 어떤 페이지도 이름으로 들지 않은 SPEC(`missing`)을 나열합니다. 합쳐진 페이지는 합쳐 넣은 SPEC id를 프런트매터(파일 맨 위의 메타데이터 블록)의 목록 `sources:`에 담으므로, "합쳐짐"은 기억이 아니라 페이지 스스로 밝히는 사실입니다. 아무것도 쓰지 않습니다.
- `moai docs-collect`는 가이드를 쓰는 사람을 위해 각 SPEC의 사용자 문서를 출력합니다. 블록마다 SPEC id, 제목, 상태, 생성일, 그리고 현재 위치를 담습니다. 위치는 `folded`(어떤 페이지가 `sources:`에 이름으로 듦), `inbox`, 아니면 아직 `spec`뿐입니다. `moai docs-collect --spec <id>`는 출력을 SPEC 하나로 좁힙니다. 읽기만 하고 아무것도 쓰지 않습니다.

## 번역 동기화 유지

`moai docs-sync`는 읽기만 합니다. 각 페이지를 영어 원본에 대해 fresh, stale, missing, unstamped, orphaned 중 하나로 보고하거나, 이유와 함께 건너뜁니다. 또한 프로젝트의 README 넷(`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`)이 `README.md`의 제목 수준을 갖고 서로 링크하는지도 검사합니다. 문제가 하나라도 있으면 보고는 종료 코드 1로 실패합니다.

신선도 규칙은 시간이 아니라 내용 기준입니다. 번역은 영어 페이지의 현재 git blob id(줄 끝을 LF로 읽고 비교한 내용의 id)로 만들어졌을 때 최신으로 칩니다. 그래서 내용을 바꾸지 않는 터치는 아무것도 낡게 하지 않고, 내용이 바뀌면 모든 번역이 한꺼번에 낡습니다.

`moai docs-stamp <page>`가 그 id를 기록합니다. 번역이 만들어진 영어 페이지의 git blob id인 `source_blob`을 번역의 프런트매터에 쓰고 다른 바이트는 바꾸지 않습니다. 한 번에 한 페이지를 찍으며, 이 둘 중 무언가를 쓰는 것은 이 명령어뿐입니다. `docs-sync`는 보고하고 `docs-stamp`는 기록을 바로잡습니다. 번역이 원본과 맞춰진 뒤에 실행합니다.

## 사이트

문서 사이트는 `docs-site/`에 있습니다. 영어 페이지는 루트에, `ko`, `ja`, `zh`는 각자의 언어 경로 아래에 두는 Starlight 사이트(문서 사이트 프레임워크)입니다. 지금 읽고 있는 페이지는 그 영어 원본 페이지 중 하나이고, 번역은 위의 순환으로 동기화됩니다.

## 다음으로

[Spec과 TDD](/ko/workflow/spec-and-tdd/)는 SPEC을 쓰는 방법이고, [프로젝트 설정](/ko/workflow/project-setup/)은 이 작업을 둘러싼 카드와 노트를 어떤 언어로 쓰는지 기록합니다.
