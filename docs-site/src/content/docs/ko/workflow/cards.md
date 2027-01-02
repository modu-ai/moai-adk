---
title: 카드
description: 카드 한 장, 세션 하나 — 로컬 장부에서 받아 스코프 안에서 쓰고, 리뷰로 반납합니다.
sidebar:
  order: 3
source_blob: "e1abae0c8e04f46b25464b66073b719a815a9b10"
---

작업은 프로젝트 **장부**(ledger, `moai card` 명령이 읽고 쓰는 로컬 기록)의 **카드**로 추적됩니다. 카드의 본문·인수 기준·노트·예약이 곧 상태이고, 카드가 가리키는 SPEC이 설계입니다. GitHub은 릴리스·CI·릴리스 게이트를 담당할 뿐 장부가 아닙니다. 카드 한 장은 한 번에 한 세션이 일합니다.

## 카드 한 장의 여정

`moai card next`가 지금 일할 카드를 이름으로 불러 줍니다: 이 세션이 이미 쥔 것이 먼저, 없으면 장부의 첫 ready 카드. `moai card take <card> --scope <p> --worktree <w> --branch <b>`로 예약하고 그 워크트리에서 일합니다. 작업이 끝나면 `moai card submit <card> --generation <g>`가 카드를 리뷰(`review`) 상태로 보내고, 카드는 거기서 랜딩을 기다립니다. 카드를 닫는 것은 랜딩(`moai card land <card> --head <40hex> --by leader`, 배치로는 `moai card land-batch`와 `moai card land-queue`)이고, 랜딩이 증명된 카드는 `moai card finish`로도 닫힙니다. `moai card done`은 열린 기준이 없는 리뷰 상태 카드를 닫는데, NeXT-Flow에서는 랜딩된 head가 통합 브랜치에 들어 있어야 하고, 그 밖의 흐름에서는 머지된 pull request가 연결되어 있어야 합니다. 제출은 카드를 돌려주는 것이지 닫는 게 아닙니다.

## 예약과 쓰기 자격

**예약**(장부에 기록되는, 쥐고 있는 소유권)이 소유입니다: 예약은 **generation**(그 예약의 버전 번호)을 답하고, **write scope**(쥐고 있는 사람이 바꿀 수 있는 경로)를 쥐고, 끝날 수 있는 **리스** 아래 돕니다. 모든 쓰기는 먼저 자격 검사를 통과합니다: `moai card check <card> --generation <g> --path <p>`가 그 경로를 허락(`allowed: true`)해야 씁니다. 긴 대기 전에는 리스를 갱신합니다: `moai card renew <card> --generation <g> --lease-secs <초>`(60–86400). `moai card reopen`은 리뷰 중인 카드를 active로 되돌리고, `moai card give-back <card> --generation <g> --path <p>`는 스코프의 경로를 돌려주고, 공유 파일(카드 둘 이상이 원할 수 있는 파일)은 통째로 예약하지 않습니다 — `moai card line-lease <card> --generation <g> --path <p> -- <명령>`이 한 명령 동안만 임차하고 바로 돌려줍니다.

## 노트, 프로토콜 줄, 기준

`moai card note <card> --kind <kind>`가 노트를 붙입니다(텍스트는 표준 입력); kind는 `decision`, `report`, `observation`, `comment`입니다. 노트는 추가만 되고 바뀌거나 지워지지 않습니다. 어느 세션이든 추가할 수 있지만, 두 가지는 등록된 리더 세션만 씁니다: `REJOIN `으로 시작하는 노트와 `withdraw-criteria:` 줄이 든 노트입니다. 결정에 대한 답은 카드를 쥐지 않은 세션이 남깁니다. `moai card inbox`가 리더를 기다리는 레인 노트를 나열합니다. 프로토콜 줄 셋은 형태가 정해져 있습니다:

- `LANE-BLOCKED kind=decision` — 레인이 필요한 결정과 선택지, 기본값을 기록하고 기다립니다.
- `LANE-READY-INTEGRATION <card> head=<40hex>` — 제출이며, 리뷰가 필요하면 이 제출로 시작합니다. 노트는 통지이고 장부가 판단합니다.
- `LANE-DONE <card> <state> head=<10hex> (<name>)` — 레인의 완료 줄, 노트 뒤 한 번 보냅니다.

첫 줄이 head를 돌려주는 노트(`LANE-READY-INTEGRATION <card> head=<40hex>`, `REPAIRED`, `READY `)는 그 head의 워크트리가 체크 결과를 쥐고 있을 때만 보관됩니다 — `target/check-affected-<head12>/summary.txt`가 `result=PASS`로 끝나고 — 본문이 레인이 치우지 못한 것을 적은 `leftovers:` 한 줄(없으면 `leftovers: none`)을 싣고 있어야 합니다. 헤드 길이가 다른 것은 의도입니다: 노트는 40자 전체 헤드를, `LANE-DONE` 줄은 10자 짧은 형태를 싣습니다. 기준은 명령과 증거로만 met 표시됩니다: `moai card criterion <card> <n> --generation <g> --met --evidence <ref>`, 대신 철회는 `--withdraw --reason <text>`; 문서나 다른 세션의 말로는 아무것도 표시되지 않습니다.

## 카드 반납

`moai card submit <card> --generation <g>`가 반납입니다. 예약된 워크트리가 깨끗하고 브랜치 꼭대기에 있으며 열린 기준이 없는지 검사하고, 빠른 게이트(`diff_check`, `fmt`, `ops_rustfmt`, `tables`, `trailers`)를 돌린 뒤, 같은 head·base의 통과 체크 결과를 인용하거나 `moai check affected --card`를 한 번 돌립니다. READY 노트를 쓰고 카드를 리뷰로 보내며 경로를 돌려줍니다; 한 단계가 실패하면 장부는 그대로입니다. `moai card review <card> --generation <g>`는 그 장치 없이 쥔 카드를 리뷰로 보내고, `--keep`으로 이름 지은 경로는 리뷰를 위해 남겨 둡니다. 끝난 세션의 예약 정리는 리더의 몫입니다 — `moai card release <card> --generation <g> --by leader --reason <r>` — 통과 판정이 붙은 리뷰 카드는 이를 거부합니다. 랜딩돼야 하기 때문입니다. 판정 자체는 변경을 쓰지 않은 세션이 `moai card verdict`로 기록합니다; [Review and merge](/ko/workflow/review-and-merge/)가 둘 다 다룹니다.

리더는 대기 중인 카드를 한 번에 랜딩할 수 있습니다. `moai card land-queue --by leader`가 리뷰 중인 카드를 읽고, 조건을 갖춘 헤드를 골라 2~8개씩 묶어 그룹마다 랜딩합니다. 조건에 못 미치는 헤드는 이유와 함께 목록에 남고 카드는 리뷰 상태 그대로입니다.

랜딩됐지만 열린 기준이 남은 카드는 `moai card split <card> --head <40hex> --by leader`로 나눕니다. 열린 기준은 새 draft 카드로 옮겨 가고, 이전 카드는 랜딩을 근거로 닫힙니다. met 기준이 하나도 없는 카드는 닫는 대신 withdraw하며, 리스가 살아 있는 동안에는 하지 않습니다. 예약이 이미 `released`인 리뷰 카드도 나눌 수 있습니다. 이때는 리더만 할 수 있고, 옮긴 기준에 걸린 리뷰어 보류는 새 카드로 따라가지 않습니다. 보류된 기준을 옮기지 않고 버리려면 리더가 `moai card finish <card> --head <40hex> --by leader --withdraw <N>=<reason>`을 실행합니다. 이유에는 그 카드의 `USER-DECISION` 노트 번호를 적고, 그 노트에 `withdraw-criteria: <N>` 줄이 있을 때만 보류가 풀립니다. 이 호출은 카드를 닫으므로 남은 열린 기준마다 `--met <N>=<ref>`를 함께 줘야 하고, 다른 보류가 남아 있으면 거절합니다. `card import`로 들어온 노트는 보류를 풀지 못합니다.

`card split`은 카드가 `active`나 `review`가 아니거나, 열린 기준이 없거나, 판정이 보류한 `met` 기준이 있거나, 예약이 `released`인데 `--by`가 `leader`가 아니거나, `met` 기준이 없는데 리스가 살아 있으면 아무것도 옮기지 않고 카드도 만들지 않습니다. 분리가 하게 될 닫기가 거절되는 경우(git이 head를 통합 브랜치 안에서 확인하지 못함, 카드가 HOLD, 랜딩의 판정 검사가 head를 거절)와, 앞서 이 카드에서 분리한 카드가 아직 열린 기준을 모두 담고 있지 않은 경우도 같습니다. 중간에 멈춘 실행 뒤에 다시 실행하면 남은 기준은 두 번째 카드가 아니라 그 실행이 만든 카드로 옮겨 갑니다. `card finish --withdraw`는 `--by`가 `leader`가 아니거나, `--release-hold`나 증거 옵션과 함께 쓰거나, 저장소를 바꾸지 않는 카드이거나, git이 랜딩을 증명하지 못하거나(머지된 PR 링크만으로는 부족), 이유에 그 카드의 `USER-DECISION` 노트 번호가 없거나, 카드가 HOLD이거나 판정 검사가 head를 거절하거나, 리뷰어가 보류한 기준인데 이유가 가리킨 노트에 `card note`의 리더 확인을 거친 `withdraw-criteria: <N>` 줄이 없으면 아무것도 쓰지 않습니다. 그 확인이 기록되기 전에 쓴 노트나 가져온(import) 노트는 아무 보류도 풀지 않으므로 새 노트를 씁니다.

pull request로 머지하는 팀은 그 머지를 카드에 기록합니다. `moai card pr`가 pull request를 연결하고 `moai card done`이 카드를 닫습니다. Azure DevOps를 비롯해 어느 호스트든 머지된 pull request는 `moai card pr <card> --generation <g> --merged-url <url> --merge-commit <sha>`로 기록합니다. 호스트를 호출하지 않으며, 머지 커밋은 통합 브랜치에 들어 있는 이 저장소의 커밋이어야 합니다.

## 레인 상태

`moai card status`는 등록된 레인과 `active`·`review` 카드마다 한 줄을 찍습니다. 예: `agent-saul C-1103 running · 12m · last activity 1m ago · next: submit`. 원격 실행을 기다리면 실행 링크가 붙습니다. 단계는 `done`, `blocked`, `ci`, `local_test`, `merge_wait`, `review_wait`, `running`, `ended`, `not_started`, `idle`, `unknown`입니다. `unknown`은 증거를 읽지 못했거나 없다는 뜻이고 멈췄다는 뜻이 아니며, 읽지 못한 소스 이름이 줄에 나옵니다. 리더의 `DISPATCH <card>` 노트에 예약이 따르지 않았으면 줄에 표시됩니다. 읽기만 합니다. `--watch`는 주기적으로(`--every <초>`) 읽고 레인의 단계, 대기 사유, 카드가 바뀔 때만 다시 찍습니다.

## 장부 주위

- `moai ledger-status` — 장부의 상태, 읽기 전용. 장부 자체는 저장소가 아니라 홈의 MoAI 상태(`~/.moai`)에 있습니다 — GitHub이 장부가 아닌 이유 중 하나입니다.
- `moai ledger-register-plan` / `moai ledger-register-apply` — 장부 만들기를 미리보고, 미리본 것을 그대로 만듭니다.
- `moai ledger-recover-plan` / `moai ledger-recover-apply` — 깨진 장부의 복구를 미리보고, 그 복구만 적용합니다.
- `moai card-import-plan` / `moai card-import-apply` — 호스트의 열린 이슈를 카드로 가져오기를 미리보고, 미리본 세트만 가져옵니다.
- `moai card-summary-plan` / `moai card-summary-apply` — 카드가 이슈에 올릴 요약을 미리보고, 한 번 올립니다.

## 다음은

[Leader and lane sessions](/ko/workflow/team/)이 카드를 세션들에 나눠 주고, [Review and merge](/ko/workflow/review-and-merge/)는 제출을 판정하는 리뷰입니다.
