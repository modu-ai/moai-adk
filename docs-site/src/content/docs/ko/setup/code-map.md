---
title: 코드 인덱스와 검색
description: 코드 맵 인덱스를 만들고, 맵과 그래프를 읽고, 검색하고, 파일 범위를 다이제스트와 함께 묶습니다.
sidebar:
  order: 6
source_blob: "1df2ba7c2a408d6a7215732ff86e4cb12fdbc897"
---

**코드 맵**은 MoAI가 프로젝트의 파일과 심볼을 대상으로 만든 인덱스입니다. `index-build`로 한 번 만들면 이 페이지의 나머지 명령어는 읽기만 합니다. 맵과 함께 `context-bundle`과 `context-verify`는 파일 범위를 다이제스트와 함께 묶어 세션이 읽은 것을 증거로 가지고 다닐 수 있게 합니다. 경로를 받는 `atlas-tag-scan`만 빼고 각 명령어는 요청을 표준 입력으로 받습니다(형식이 정해진 JSON 요청, 명령어마다 형태 하나).

```mermaid
flowchart TD
    build["index-build<br/>세대 하나를 발행"] --> status["index-query<br/>fresh, stale, partial<br/>또는 unavailable"]
    build --> atlas["atlas-map, atlas-graph"]
    build --> search["search<br/>경로, 심볼, 텍스트"]
    scan["atlas-tag-scan<br/>파일이나 폴더의<br/>태그 표식을 읽음"]
    bundle["context-bundle<br/>다이제스트가 붙은 범위"] --> verify["context-verify<br/>파일과 다시 대조"]
```

## 인덱스 만들고 확인하기

`moai index-build <project>`는 인덱스 **세대**(맵의 변하지 않는 스냅샷 하나)를 만듭니다. 추적 파일을 스캔하고, 매니페스트 디렉터리를 스테이징한 뒤, 원자적 포인터 스왑으로 발행합니다. 빌드가 실패하면 이전 세대를 유지하고 결과를 partial로 표시합니다. `moai index-query <project>`는 읽기 전용 상태 확인입니다. 발행된 세대를 찾아 `fresh`, `stale`, `partial`, `unavailable` 중 하나로 답하고, 감지한 변경(추가, 삭제, 수정, 추적되지 않는 새 파일, 브랜치 전환)을 함께 알려 줍니다.

## 맵 읽기

- `moai atlas-map <project>`: 요청한 경로나 디렉터리 접두사에 대해 발행된 세대의 맵 기록을 보여 줍니다. 파일 노드와 태그 노드, 그 사이의 `annotated_by` 에지, 커버리지가 비어 있는 곳이 나옵니다. 읽을 수 있는 인덱스 기록이 없으면 `unavailable`로 답합니다.
- `moai atlas-graph <project>`: 같은 기록을 대상으로 지정한 노드 id에서 정해진 홉 수 안으로 따라가는 탐색입니다. `unavailable` 답은 같습니다.
- `moai atlas-tag-scan <path>`: 파일이나 디렉터리에서 `@MOAI:`와 `@MX:` 태그 표식을 찾는 스캔입니다. 두 표식 네임스페이스는 하나의 노드 형식으로 정규화하고, 중복은 진단하며, 아무것도 쓰지 않습니다.

## 검색과 번들

`moai search <project>`는 경로, 심볼, 텍스트를 검색합니다. 정확한 경로를 먼저 시도하고, 그다음 발행된 인덱스 세대에서(발행된 세대가 없으면 추적 파일에서) 문자 그대로 일치하는 것을 찾습니다. 결과마다 출처 인용이 붙습니다. 이 검색은 벡터를 앞세우지 않습니다. 임베딩 검색은 없고, 타입이 정해진 에지 단계는 unavailable로 보고합니다.

`moai context-bundle <project>`는 요청한 파일 범위를 예산 안에서 다이제스트와 함께 묶습니다. 번들은 증거입니다. 읽은 쪽이 어느 파일의 어느 범위를 봤는지 기록합니다. `moai context-verify <project>`는 번들의 범위를 지금의 파일과 다시 대조합니다.

## 다음으로 갈 곳

코드를 찾은 뒤 변경을 검증하는 방법은 [체크](/ko/workflow/verify/)에 있고, 모든 명령어는 그룹별로 [명령어](/ko/reference/commands/)에 나와 있습니다.
