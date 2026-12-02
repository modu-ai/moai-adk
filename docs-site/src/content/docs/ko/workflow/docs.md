---
title: 문서
description: SPEC마다 사용자 문서를 모아 가이드에 합치고, 번역을 원문과 맞춰 둡니다.
sidebar:
  order: 7
source_blob: "1348c70bfad1e87696f13dcfd761e38a3d9463f9"
---

새 SPEC은 사용자를 향한 `## Docs` 절을 실고 나갑니다 — 프로젝트 독자를 위해 쓴, 이 변경이 그들에게 무엇을 뜻하는지 말하는 텍스트입니다. 문서 명령어들이 그 텍스트를 SPEC에서 가이드로 옮기고, 번역이 영어 원문에 정직하게 맞도록 지켜 줍니다.

## SPEC에서 가이드로

```mermaid
flowchart TD
    spec["모든 SPEC이<br/>사용자 Docs 절을 실음"] --> inbox["docs-inbox가 docs/guide/_inbox에<br/>그것을 씀"]
    inbox --> status["docs-status가 인박스 항목과<br/>아직 합쳐지지 않은 SPEC 문서를 나열"]
    status --> guide["가이드 페이지가 sources를 실고<br/>접어 넣은 SPEC id를 이름 대는"]
    collect["docs-collect가<br/>SPEC별 사용자 문서를 출력"] --> guide
```

- `moai docs-inbox`는 SPEC의 Docs 절을 `docs/guide/_inbox/<SPEC id>.md`에 씁니다 — 아직 어떤 가이드 페이지도 접어 넣지 않은 사용자 텍스트의 임시 자리입니다.
- `moai docs-status`는 인박스 항목과 아직 가이드에 없는 SPEC 문서를 나열합니다. 합쳐진 페이지는 자기가 접어 넣은 SPEC id를 `sources:`에 실습니다 — 파일 맨 위 프론트매터(파일의 메타데이터 블록)의 목록입니다. 그래서 "합쳐짐"은 기억이 아니라 페이지 자신이 진술하는 사실입니다.
- `moai docs-collect`는 가이드를 쓰는 사람을 위해 SPEC별 사용자 문서를 출력합니다. 블록마다 SPEC id, 제목, 상태, 어디에 섰는지 — `folded`(어떤 페이지가 `sources:`에 이름 댑니다), `inbox`, 또는 아직 `spec`에만 있음 — 입니다. `moai docs-collect --spec <id>`가 출력을 SPEC 하나로 좁힙니다. 읽기만 하고 아무것도 쓰지 않습니다.

## 번역을 원문과 맞춰 두기

`moai docs-sync`는 읽기만 하고, 번역 문제를 네 종류 — **missing**, **stale**, **unstamped**, **orphaned** — 로 영어 원문과 비교해 보고합니다. 프로젝트 README 넷(`README.md`, `README.ko.md`, `README.ja.md`, `README.zh.md`)이 같은 절 뼈대를 유지하는지도 검사합니다. 문제가 하나라도 있으면 보고가 exit 1로 실패합니다.

신선함 규칙은 시간이 아니라 내용에 기반합니다. 번역은 영어 페이지의 현재 git blob id — 줄 끝을 LF로 정규화한 뒤 비교하는, 내용의 id — 에서 만들어졌을 때 최신으로 칩니다. 내용이 변하지 않는 손길은 아무것도 낡게 만들지 않고, 내용 변화는 모든 번역을 한꺼번에 낡게 만듭니다.

`moai docs-stamp`가 그 id를 기록합니다. 번역이 만들어진 영어 페이지의 git blob id를 `source_blob`으로 번역의 프론트매터에 씁니다. 호출마다 한 페이지씩 찍고, 쌍에서 쓰는 것은 이 명령어 하나입니다 — `docs-sync`가 보고하고, `docs-stamp`가 기록을 고칩니다.

## 사이트

문서 사이트는 `docs-site/`에 있습니다 — 영어 페이지가 루트에 있고 `ko`, `ja`, `zh`가 언어 경로 아래에 있는 Starlight 사이트(문서 사이트 프레임워크)입니다. 지금 읽는 페이지가 그 영어 원문 페이지 중 하나이고, 그 번역들이 위의 루프로 맞춰집니다.

## 다음으로 볼 곳

[SPEC과 TDD](/ko/workflow/spec-and-tdd/)가 `## Docs` 절이 SPEC의 어디에 앉는지 보여 주고, [프로젝트 설정](/ko/workflow/project-setup/)이 이 작업 주변의 카드와 노트가 쓰이는 언어를 기록합니다.
