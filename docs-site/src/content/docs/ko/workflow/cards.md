---
title: 카드
description: 로컬 카드 장부. 카드 하나, 세션 하나, 가져가기부터 랜딩까지.
sidebar:
  order: 3
source_blob: "92486cb0778020f43c64bd4f1729c7be8aad3ecc"
---

작업은 프로젝트 **카드 장부**(`moai card` 명령어가 읽고 쓰는 로컬 기록) 안에서 **카드**로 추적됩니다. 카드의 본문, 수용 기준, 노트, 예약이 카드의 상태입니다. 카드가 가리키는 SPEC은 설계입니다. GitHub에는 릴리스와 CI, 릴리스 게이트가 있을 뿐, 카드 장부는 아닙니다. 카드 하나는 한 번에 한 세션이 수행하며, 같은 세션의 다른 카드가 열려 있는 동안에는 후속 슬라이스를 시작하지 않습니다.

## 생애 주기

```mermaid
flowchart TD
    draft["draft<br/>카드가 추가됨"] --> ready["ready<br/>가져갈 수 있음"]
    ready --> active["active<br/>가져가짐, 예약이 유지됨"]
    active --> review["review<br/>제출됨, 독립 리뷰를 기다림"]
    review --> done["done<br/>랜딩되고 닫힘"]
    review -->|"card reopen"| active
    active -->|"card release"| ready
```

카드를 닫는 것은 랜딩뿐입니다. 제출 노트나 카드를 돌려주는 세션은 그 세션의 카드에 대한 작업을 끝낼 뿐, 카드 자체를 끝내지 않습니다.

## 카드를 가져가고 잡아 두기

`moai card next`가 지금 작업할 카드를 지목합니다. 이 세션이 이미 잡고 있는 카드가 우선이고, 없으면 가장 먼저 나오는 ready 카드입니다. `moai card take <card> --scope <p> --worktree <w> --branch <b>`가 그 카드를 예약합니다. **예약**(카드 장부에 기록되는, 카드에 대한 소유 주장)은 **세대**(그 예약의 버전 번호)를 돌려주고, 카드의 **쓰기 범위**(세션이 바꿀 수 있는 경로)를 확보하며, 만료될 수 있는 **리스**로 유지됩니다. 소유권은 곧 예약입니다. 로컬 파일이나 메시지, 화면에 떠 있는 유휴 창은 소유권이 아닙니다.

모든 쓰기는 먼저 게이트를 통과합니다. 세션이 쓰기 전에 `moai card check <card> --generation <g> --path <p>`가 그 경로를 허용해야 합니다. 긴 대기 전에는 `moai card renew <card> --generation <g> --lease-secs 86400`으로 리스를 갱신합니다(60초에서 86400초). 살아 있는 예약을 조정하는 명령어가 셋 더 있습니다. `moai card reopen <card> --generation <g>`는 리뷰 중인 카드를 다시 active로 되돌리고, `moai card give-back <card> --generation <g> --path <p>`는 카드가 더 이상 필요로 하지 않는 범위의 경로를 돌려줍니다. 공유 파일(두 카드 이상이 원할 수 있는, 프로젝트 프로필에 적힌 파일)은 통째로 예약하지 않고, `moai card line-lease`가 명령 하나 동안만 빌려 준 뒤 끝나면 곧바로 돌려받습니다.

## 노트, 프로토콜 줄, 기준

`moai card note <card> --kind <kind>`는 표준 입력의 텍스트를 노트로 덧붙입니다. kind는 `decision`, `report`, `observation`, `comment` 중 하나입니다. 노트는 추가만 할 수 있어 바뀌거나 지워지지 않고 누구나 추가할 수 있으므로, 결정에는 카드를 잡고 있지 않은 세션이 답합니다. `moai card inbox`는 리더를 아직 기다리는 레인 노트를 나열합니다. 프로토콜 줄 세 가지는 형식이 정해져 있습니다.

- `LANE-BLOCKED kind=decision` — 레인이 필요한 결정과 선택지, 기본값을 기록하고 기다립니다. 피어 세션을 통해 묻는 일은 없습니다.
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 독립 리뷰를 시작시키는 제출입니다. 노트는 알림이고, 판단은 카드 장부가 합니다.
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — 레인의 완료 줄로, 노트 뒤에 한 번만 보냅니다.

헤드를 돌려주는 노트(`LANE-READY-INTEGRATION`, `REPAIRED`, `READY `)는 그 헤드의 워크트리에 체크 결과 `target/check-affected-<head12>/summary.txt`(`result=PASS` 포함)가 있고 본문에 `leftovers:` 줄이 하나 있을 때만 기록됩니다. 그렇지 않으면 `moai card note`가 노트를 거절하고 아무것도 쓰지 않습니다.

기준은 증거가 있을 때만 명령어로 충족 처리합니다. `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`로 처리하며, 대신 `--withdraw --reason <text>`를 쓰면 철회합니다. 문서나 메시지, 다른 에이전트의 말만으로는 아무것도 처리되지 않습니다.

## 카드 돌려주기

`moai card submit <card> --generation <g>`는 레인이 카드를 돌려주는 명령어입니다. 예약된 워크트리가 깨끗하고 브랜치 끝에 있으며 열린 기준이 없는지 확인합니다. 빠른 게이트(`diff_check`, `fmt`, `ops_rustfmt`, `tables`, `trailers`)를 돌린 뒤, 같은 헤드와 베이스에서 통과한 체크 요약을 인용하거나 `moai check affected --card`를 한 번 돌립니다. 그 결과로 READY 노트를 쓰고(첫 줄 `LANE-READY-INTEGRATION <card> head=<40hex>`), 카드를 리뷰로 보내며 경로를 돌려줍니다. 실패한 단계가 있으면 카드 장부는 바뀌지 않습니다. `moai card review <card> --generation <g>`는 이런 절차 없이 가져간 카드를 바로 리뷰로 보내며, `--keep`으로 지정한 경로는 남겨 둡니다.

예약을 잡은 쪽이 사라졌다면 리더가 정리합니다. `moai card release <card> --generation <g> --by leader --reason <what was found>`는 만료된 예약을 `released`로 끝내고 카드를 ready로 되돌립니다. 통과 판정이 있는 리뷰 카드는 이를 거절합니다. 그 카드는 랜딩해야 하기 때문입니다.

리뷰어는 변경을 작성하지 않은 세션으로, `moai card verdict`로 직접 판정을 기록합니다. 리더는 `moai card land <card> --head <40hex> --by leader`로 리뷰된 헤드를 랜딩합니다. 두 명령어 모두 [리뷰와 머지](/ko/workflow/review-and-merge/)에 있습니다.

## 카드 장부 주변

- `moai ledger-status`는 프로젝트의 카드 장부가 있는지, 스키마 버전과 상태별 카드 수를 보여 줍니다. 읽기만 합니다.
- `moai ledger-register-plan`은 프로젝트의 카드 장부를 만드는 일을 미리 보고, `moai ledger-register-apply`는 미리 본 내용대로 카드 장부를 만듭니다. 미리보기는 아무것도 쓰지 않고, 적용은 미리 본 것만 씁니다.
- `moai ledger-recover-plan`은 손상된 카드 장부에서 읽을 수 있는 가장 좋은 사본으로 새 카드 장부를 만드는 일을 미리 보고, `moai ledger-recover-apply`는 미리 본 복구만 정확히 수행하며 손상된 파일은 새 이름으로 남겨 둡니다.
- 열린 작업을 GitHub 이슈로 두었던 프로젝트에서는 `moai card-import-plan`이 그것을 초안 카드로 바꾸는 일을 미리 보고, `moai card-import-apply`는 미리 본 집합만 가져옵니다. 가져온 뒤에는 로컬 카드 장부가 기준이 되며, 이슈는 닫히거나 바뀌지 않습니다. `moai card-summary-plan`은 카드의 출처 이슈에 올릴 요약을 미리 보고, `moai card-summary-apply`는 그것을 한 번 올립니다.

## 다음으로

[리더와 레인 세션](/ko/workflow/team/)은 세션들이 카드를 나눠 맡는 방식을 설명하고, [리뷰와 머지](/ko/workflow/review-and-merge/)는 제출 뒤에 이어지는 독립 리뷰를 설명합니다.
