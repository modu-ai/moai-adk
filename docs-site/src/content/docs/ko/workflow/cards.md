---
title: 카드
description: 로컬 카드 레저. 카드 하나, 세션 하나, 가져가기부터 랜딩까지.
sidebar:
  order: 3
source_blob: "51a939979357fffb271743ab8142db783471aec1"
---

작업은 프로젝트 **레저**(`moai card` 명령어가 읽고 쓰는 로컬 기록) 안에서 **카드**로 추적됩니다. 카드의 본문, 수용 기준, 노트, 예약이 카드의 상태입니다. 그것이 카드의 전부입니다. GitHub는 릴리스와 CI, 릴리스 게이트를 실을 뿐, 레저가 아닙니다. 그리고 카드 하나는 한 번에 한 세션이 수행합니다. 같은 세션의 다른 카드가 열려 있는 동안 후속 조각은 시작하지 않습니다.

## 생애 주기

```mermaid
flowchart TD
    draft["draft<br/>본문이 쓰임"] --> ready["ready<br/>기준이 쓰임"]
    ready --> active["active<br/>가져가짐, 예약이 유지됨"]
    active --> review["review<br/>감사에 제출됨"]
    review --> done["done<br/>랜딩되고 닫힘"]
```

카드를 닫는 것은 랜딩뿐입니다. 제출 노트나 카드를 돌려주는 세션은 그 세션의 카드에 대한 작업을 끝낼 뿐, 카드 자체를 끝내지 않습니다.

## 카드를 가져가고 잡아 두기

`moai card next`가 본문과 기준이 쓰인 카드를 지목합니다. `moai card take <card> --scope <p> --worktree <w> --branch <b>`가 그 카드를 예약합니다. **예약**(레저에 기록되는, 카드에 대해 쥐고 있는 소유 주장)은 **세대**(그 예약의 버전 번호)를 돌려주고, 카드의 **쓰기 범위**(세션이 바꿀 수 있는 경로)를 쥐며, 만료될 수 있는 **리스** 아래에서 유지됩니다. 소유권은 예약입니다. 로컬 파일이나 메시지, 화면에 떠 있는 한가한 창은 결코 소유권이 아닙니다.

모든 쓰기는 먼저 게이트를 통과합니다. 세션이 쓰기 전에 `moai card check <card> --generation <g> --path <p>`가 그 경로를 허용해야 합니다. 긴 대기 전에는 `moai card renew <card> --generation <g> --lease-secs 86400`으로 리스를 갱신합니다. 살아 있는 예약을 조정하는 명령어가 셋 있습니다. `moai card reopen <card> --generation <g>`은 후속 작업을 위해 카드를 다시 열고, `moai card give-back <card> --path <p>`는 카드가 더 이상 필요 없게 된 범위의 경로를 돌려주며, 공유 파일(두 카드 이상이 원할 수 있는 파일)은 애초에 범위에 넣지 않습니다. `moai card line-lease`가 그 파일의 특정 줄을 짧은 쓰기 동안 라인 리스로 빌려 주고, 쓰기가 끝나면 곧바로 돌려줍니다.

## 노트, 프로토콜 줄, 기준

`moai card note`가 카드에 노트를 붙입니다. 보고와 결정, 거부가 사는 곳이 노트입니다. 세 프로토콜 줄은 고정된 모양을 가집니다:

- `LANE-BLOCKED kind=decision`: 레인이 필요한 결정과 그 선택지, 기본값을 기록하고 기다립니다. 동료 세션을 통해 묻는 일은 없습니다.
- `LANE-READY-INTEGRATION <card> head=<40hex>`: 독립 리뷰를 시작하는 제출입니다. 노트는 알림이고, 결정하는 것은 레저입니다.
- `LANE-DONE <card> <state> head=<10hex> (<name>)`: 레인의 완료 줄로, 노트 다음에 한 번 보냅니다.

기준은 증거로만, 명령어로 met으로 표시됩니다. `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`. 문서나 메시지, 다른 에이전트의 말은 아무것도 표시하지 않습니다.

## 카드 돌려주기

`moai card submit <card> --generation <g>`이 레인의 돌려주기입니다. 예약된 워크트리가 깨끗하고, 자기 브랜치 팁에 있으며, 열린 기준이 없는지 확인합니다. 빠른 게이트(공백, 포매팅, 표, 트레일러)를 돌립니다. `moai check affected --card`를 한 번 실행하고 그 리시트에서 READY note를 씁니다. 첫 줄은 `LANE-READY-INTEGRATION <card> head=<40hex>`입니다. 그다음 카드를 review로 보내고 경로를 돌려줍니다. `moai card review <card> --generation <g>`는 이 장치 없이 가져간 카드를 review로 보내며, `--keep`이 지목한 경로는 쥐고 있습니다. 쥔 사람이 사라진 예약을 치우는 것은 리더의 몫입니다. `moai card release <card> --generation <g> --by leader --reason <what was found>`가 만료된 예약을 `released`로 끝내고 카드를 ready로 되돌립니다. 통과 판정을 받은 review 카드는 이것을 거부합니다. 랜딩되어야 하기 때문입니다.

감사자(변경을 쓰지 않은 세션)는 `moai card verdict <card> --head <40hex> --base <40hex> --verdict pass|fail --tier <0-2> --evidence "<one line>"`로 판정을 직접 기록합니다(tier는 0부터 2까지이고, 바뀐 경로가 요구하는 감사 깊이입니다). 리더는 감사된 헤드를 `moai card land <card> --head <40hex> --by leader`로 랜딩합니다. 통합 브랜치의 compare-and-swap(명령어가 마지막에 본 자리를 브랜치가 아직 가리킬 때만 움직입니다) 한 번, 같은 호출에서 카드를 닫습니다. `moai card land-batch C-n=<head> … --by leader`는 감사된 헤드 2개에서 4개를 한 배치로 랜딩합니다.

## 레저 주변 명령어

- `moai ledger-status`는 프로젝트의 레저 상태를 보여 줍니다.
- `moai ledger-export`는 레저 이벤트를 저장소의 레저 ref로 커밋합니다.
- `moai ledger-register-plan`은 프로젝트 레저 등록을 미리 보고, `moai ledger-register-apply`가 미리 본 것을 만듭니다. 다시 plan → apply 형태입니다. 미리보기는 아무것도 쓰지 않고, apply는 미리 본 것만 씁니다.
- `moai card-import-plan`은 호스트의 열린 이슈를 카드로 임포트하는 것을 미리 보고, `moai card-import-apply`가 미리 본 집합만 임포트합니다.
- `moai card-summary-plan`은 카드가 자기 이슈에 올릴 요약을 미리 보고, `moai card-summary-apply`가 한 번 올립니다.
- `moai ledger-recover-plan`은 손상된 프로젝트 레저의 복구를 미리 보고, `moai ledger-recover-apply`가 미리 본 복구 그대로 복구합니다.
- `moai scope-check`는 쓰기 범위를 검사합니다(`--task`가 기록합니다).

## 다음으로 볼 곳

[리더와 레인 세션](/ko/workflow/team/)은 세션들이 카드를 나눠 가지는 방법이고, [리뷰와 머지](/ko/workflow/review-and-merge/)는 제출 뒤에 오는 감사입니다.
