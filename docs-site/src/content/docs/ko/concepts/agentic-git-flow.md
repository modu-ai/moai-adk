---
title: Agentic Git Flow
description: Work in parallel. Land once. 원칙과 역할, 브랜치, 카드 하나의 흐름, 릴리스가 머신을 떠나는 방법.
sidebar:
  order: 2
source_blob: "222d6fc17d3b6177556a29e36778c97795debb8e"
---

Work in parallel. Land once. MoAI의 흐름은 **Agentic Git Flow**이고, 제품 파일 안에서는 *NeXT-Flow*라고 부른다(`skills/moai/references/flows/next-flow.md`). **NeXT**(New · engineering · eXperience · Together)는 **통합 브랜치**의 기본 이름이기도 하다 — 끝난 모든 변경이 합류하는 유일한 로컬 브랜치이고, 이름은 프로젝트가 `.moai/project.yaml`에 정한다.

## 혼자일 때와 팀일 때

NeXT-Flow는 개발자 한 사람의 흐름이다. 각각 격리된 에이전트 세션이 병렬로 일한다. 팀은 그 위에서 일한다.

| 층 | 하는 일 | 공유하는 것 |
| --- | --- | --- |
| 개인: NeXT-Flow | 카드, 워크트리, 로컬 통합 브랜치 랜딩 | 카드 장부는 공유하지 않음 |
| 팀: GitHub Flow 또는 git-flow | 그 브랜치에서 `main`으로 pull request, 사람의 리뷰, 머지 | SPEC, 코드, pull request 리뷰 |

### 혼자일 때

이 페이지의 내용은 혼자 일할 때의 흐름이다. 카드, 워크트리, 로컬 통합 브랜치 랜딩이다. GitHub은 릴리스 때 쓰고, 워크플로가 있으면 랜딩 검사에, 켜 두었으면 카드 체크에도 쓴다.

### 팀일 때

개인 통합 브랜치에서 `main`으로 pull request를 열고(git-flow를 쓰는 팀은 팀의 통합 브랜치로), 사람이 리뷰하고, 머지한다. 먼저 브랜치가 원격에 있어야 하므로 기본으로 꺼져 있는 `remote_copy` 설정을 켠다. 팀이 공유하는 것은 SPEC(`.moai/specs`), 코드, pull request 리뷰다. 카드 장부는 개인 로컬 도구라 공유하지 않는다.

## 원칙

- **병렬로 일한다.** 모든 변경은 **카드**(프로젝트 로컬 장부의 작업 단위 하나) 하나이고, 에이전트 세션 하나 — **레인** — 가 프로젝트의 `.claude/worktrees/` 아래 자기 **워크트리**(git이 메인 체크아웃 옆에 함께 두는 별도 체크아웃)에서, 통합 팁에서 자른 자기 브랜치로 일한다. 기본 체크아웃에서 구현하는 일은 없다.
- **한 번 랜딩한다.** MoAI는 통합 브랜치를 랜딩 명령의 compare-and-swap — **CAS**: 브랜치가 명령이 마지막으로 본 자리를 아직 가리킬 때만 움직인다 — 로만 움직인다. 다시 실행해도 그 헤드가 이미 팁 안에 있음을 확인하고, 두 번 움직이지 않는다. 랜딩 한 번이 같은 호출에서 카드를 닫는다.
- **팁을 쫓지 않는다.** **팁**(브랜치가 지금 가리키는 커밋)은 다른 카드가 랜딩되면서 움직인다. 레인은 쫓지 않는다. 새 팁을 머지하지 않고, 리베이스하지 않고, 체크를 다시 돌리지 않는다. 움직인 팁의 처리는 랜딩하는 세션이 랜딩에서 정확히 한 번 한다.
- **랜딩 전에 증거.** 리비전은 자기 체크 결과 — 정확히 그 리비전에서 실행한 명령과 종료 코드 — 를 갖춰야 랜딩된다. tier 2 변경(삭제·권한·게이트·HOME)은 변경을 쓰지 않은 세션의 통과 **판정**(감사자가 기록한 판단)도 있어야 한다. tier 0·1 변경은 카드 체크 통과와 테스트 약화 검사 통과로 랜딩하고, 그런 체크가 없거나 테스트를 약하게 만들었으면 리뷰를 기다린다. 랜딩 명령 자체도, 그 헤드에서 SPEC 체크나 카드 기준이 통과하지 않으면 그 헤드를 거부한다.
- **보호된 팁.** git `reference-transaction` 훅이 `moai card guard`를 실행해, 기본 모드인 `enforce`에서는 통합 브랜치의 다른 모든 변경을 거부한다 — 이름으로의 생성, 이동, 삭제, 이름 바꾸기까지(`git branch -C`는 훅을 부르지 않아서 다음 랜딩이 drift로 알린다). 이때 브랜치는 랜딩 명령으로 움직이거나, 전혀 움직이지 않는다. 다른 도구나 사람도 이 브랜치에 커밋하는 프로젝트는 `moai card guard-mode`로 `warn`이나 `allow`를 켤 수 있다([가드 모드](/ko/setup/host-settings/)).
- **GitHub은 장부가 아니다.** 카드와 노트와 예약은 프로젝트의 로컬 장부에 산다. GitHub은 릴리스와 CI와 릴리스 게이트를 나르고, NeXT-Flow 자체의 다른 것은 아무것도 나르지 않는다. 팀의 pull request는 그 위의 층이다.

## 역할

네 역할이 한 랜딩을 나눈다. **리더** — 프로젝트에 등록된 조율 창 — 는 레인을 감독하고, 결정을 전하고, 조건을 갖춘 제출 헤드를 랜딩한다. 랜딩 명령이 받는 세션이 바로 그것이다(`--by leader`). **에이전트**(레인이라고도 부른다)는 자기 워크트리에서 카드를 한 번에 하나씩 일하는, 자기 변경의 작성자다. 커밋하고 제출하며, 푸시하지 않고, pull request를 열지 않고, 움직인 팁을 머지하지 않는다. **감사자**는 변경을 쓰지 않은 세션이다. 제출된 정확히 그 리비전을 읽기 전용으로 읽고, 카드 기준과 대조해 판단하고, 판정을 스스로 기록한다. **랜딩 엔진**은 `moai card land` 명령이다. 통합 브랜치의 compare-and-swap 한 번, 같은 호출에서 카드가 닫힌다. 감사를 거치는 변경은 작성자, 감사자, 랜딩하는 세션이 서로 다른 세 세션이다.

세션은 `moai cc`나 `moai glm`으로 시작한다. `-l`은 리더 창을 시작하고, 이름은 `leader-<project name>`이다. `-a`는 레인을 시작하고, 이름은 `agent-<english name>`이다. 평범한 세션은 `/moai leader`나 `/moai agent`를 입력해 역할에 들어간다. 이 둘은 모드를 정하고 지침 텍스트를 받지 않는다 — 지침은 다른 세션의 메시지로 온다.

## 브랜치와 레퍼런스

| 레퍼런스 또는 폴더 | 역할 | 움직이는 것 |
| --- | --- | --- |
| `NeXT`(로컬, 기본 이름) | 통합 브랜치 | `moai card land`, `land-batch`, `land-queue` — `enforce`에서 보호됨 |
| `spec/<slug>-<yyyymmdd>` | 통합 팁에서 자른 작업 브랜치. SPEC을 가진 카드용(SPEC 없는 카드는 레인이 이름 붙인 브랜치를 쓴다) | 카드의 예약을 쥔 레인 |
| `.claude/worktrees/<name>` | 그 카드의 레인 워크트리 | 예약을 위해 만들어지고, 손으로 지우지 않는다 |
| `release/v{head}.{yearweek}.{n}` | 유일한 릴리스 브랜치 형태. 검증된 로컬 팁에서 푸시 | 사람. 진짜 릴리스를 위해 |
| `main`(원격) | 릴리스 pull request의 베이스 | 통합 소유자. 그 pull request를 머지하여 |

통합 브랜치의 원격 사본은 기본으로 꺼져 있다. 프로젝트가 켜면, 랜딩 명령이 랜딩마다 통합 브랜치를 푸시한다. fast-forward만. 갈라진 원격은 그대로 두고, 그 때문에 랜딩이 막히지는 않는다. 랜딩을 멈출 수 있는 원격 검사는 브랜치를 옮기기 전에 도는 랜딩 게이트뿐이다([리뷰와 머지](/ko/workflow/review-and-merge/)).

## 카드 하나의 경로

```mermaid
flowchart TD
    ready["Card ready<br/>criteria written in the ledger"] --> take["Take<br/>reservation, generation, lease"]
    take --> tree["Worktree<br/>own branch, own checkout"]
    tree --> impl["Implement<br/>smallest change inside the write scope"]
    impl --> verify["Verify<br/>the checks the change can break"]
    verify --> submit["Submit<br/>head and base, READY note"]
    submit -->|tier 2| audit["Independent audit<br/>verdict PASS or FAIL"]
    submit -->|tier 0 or 1| land
    audit --> land["Land<br/>NeXT moves once, card closes"]
    land --> next["Next card"]
```

1. **카드 준비.** `moai card next`가 본문과 기준이 쓰인 카드를 다음으로 지목한다.
2. **가져가기.** `moai card take`가 카드를 예약한다 — **예약**(장부에 기록된, 레인이 쥔 카드에 대한 소유 주장) — 그리고 **세대**(그 예약의 버전 번호)를 돌려준다. 소유는 예약 그것이고, 리스로 잡혀 있으며, 로컬 파일이나 메시지가 절대 아니다. 모든 쓰기는 먼저 게이트를 지난다. `moai card check <card> --generation <g> --path <path>`가 그 경로를 허용해야 한다.
3. **워크트리.** 레인은 `.claude/worktrees/<name>`에서, 통합 팁에서 자른 자기 브랜치로 일한다.
4. **구현.** 과제를 해내는 가장 작은 변경. 카드의 쓰기 범위(예약이 레인에게 바꿀 수 있게 허용한 경로) 안에서. 버그 수정은 보고된 이유로 실패하는 테스트로 시작한다.
5. **검증.** `moai check affected`가 그 변경이 깨뜨릴 수 있는 체크를 골라 돌린다. 제출은 `moai check affected --card`의 요약을 나른다. 각 단계의 종료 코드와 함께.
6. **제출.** `moai card submit`이 두 가지를 넘긴다. 헤드 커밋과, 그 체크가 돌아간 베이스. 레인의 노트는 `LANE-READY-INTEGRATION`으로 시작한다. **READY 노트**는 레인의 제출 신호이고, 리뷰가 필요하면 이 노트로 시작한다 — 장부 상태 `ready`가 아니다. 노트는 통지이고, 장부가 진실이다.
7. **감사.** tier 2 변경, 그리고 테스트를 약하게 만들었거나 통과한 카드 체크가 없는 헤드는 변경을 쓰지 않은 세션이 그 정확한 헤드를 읽고, `moai card verdict`로 판정을 스스로 기록한다. PASS, 또는 기준과 다른 동작·데이터 손실·보안 문제·약해진 게이트에 대한 FAIL.
8. **랜딩.** 리더가 `moai card land <card> --head <40hex> --by leader`를 실행한다. 조건을 갖춘 헤드 2~8개는 `moai card land-batch`가 조인을 한 번 체크하고 각 헤드를 자기 compare-and-swap으로 랜딩하며, `moai card land-queue --by leader`는 리뷰 중인 카드에서 조건을 갖춘 것을 골라 이런 배치로 랜딩한다. 그 사이 움직인 팁은 랜딩에서 한 번의 머지가 된다(FAQ 참고).
9. **다음 카드.** 레인이 돌려 주고 다음 카드를 가져간다. 끝난 카드는 절대 재사용하지 않는다.

이 경로에서 pull request는 열지 않는다. 카드 단위로도, 레인 단위로도.

## 릴리스

NeXT-Flow 자체에서 작업은 릴리스 전까지 내 컴퓨터에 머문다. 랜딩 게이트와 카드 체크의 `candidate/**` 브랜치는 검사용으로만 푸시되고, 실행이 끝나면 지워진다. 릴리스 때는 사람이 브랜치 하나를 푸시한다. `release/v{head}.{yearweek}.{n}` — 검증된 로컬 팁에서 만든 것. 유일한 릴리스 브랜치 형태다. `{head}`는 세대 번호 `4`(추적되는 `HEADVER` 파일)이고, `{yearweek}`는 푸시의 UTC 날짜의 ISO 주를 네 자리로 쓴 값이고, `n`은 그 주의 릴리스를 0부터 센다.

그 한 번의 푸시가 릴리스 검사를 돌린다. 계획, Linux·macOS·Windows의 체크 집합, 같은 세 개의 릴리스 빌드, 그리고 `ci`라는 이름의 하나로 묶인 체크. 릴리스 워크플로는 아무것도 게시하지 않고, 릴리스 자산을 올리지도 않는다. v3 형식 아카이브와 그 `checksums.txt`를 워크플로 아티팩트로 둔다. 태그 `moai-adk-v{head}.{yearweek}.{n}`를 푸시하고 릴리스를 게시하는 것은 사람의 단계다.

릴리스 pull request 하나가 `main`으로 간다. 두 체크만 돈다 — `audit-gate`와 `check-guard` — 그리고 그 커밋을 하나도 쓰지 않은 세션의 독립 리뷰. `main`으로 가는 pull request는 어느 것이든 같은 두 체크를 시작하고, 통합 브랜치로의 푸시는 GitHub에서 아무것도 돌리지 않는다. 릴리스 말고 이 저장소의 GitHub Actions가 도는 때는 릴리스 리허설(`candidate/release-dry-**`), 랜딩 게이트(`candidate/land-**`), 그리고 `work_flow.card_check: actions`일 때 레인의 카드 체크(`candidate/**`, Windows·macOS 보조 실행은 `candidate/os-**`)다. 이 밖에 `main`에서 빌드 캐시를 데우는 워크플로와 손으로 실행하는 워크플로 몇 개가 있다. 첫 v4 릴리스 v4.2650.0은 게시되어 있다.

## 자주 묻는 질문

**일하는 동안 팁이 움직였다. 이제 어떻게 하나?**
일하는 동안에는 아무것도. 베이스에서 계속 간다. 머지하지 않고, 리베이스하지 않는다. 랜딩에서는 랜딩 명령이 `stale_base`로 거부하고 아무것도 바꾸지 않는다. 그러면 `moai card land-queue`가 헤드를 팁 위로 합치고 — 팁이 첫 부모 — 그 머지를 랜딩한다. 충돌하면 통합 담당 레인이 자기 워크트리에서 풀고, 리더는 그 결과를 리뷰를 거친 뒤 랜딩한다. 움직인 팁이 필요로 하는 조인은 이 머지 하나뿐이다.

**누가 통합 브랜치를 움직일 수 있나?**
손으로는 아무도. 리더 세션이 부른 랜딩 명령(`moai card land`, `land-batch`, `land-queue`)만이 `NeXT`를 움직인다. 기본 모드인 `enforce`에서는 보호 훅이 다른 모든 변경을 거부한다. 그것을 겨냥한 푸시나 리셋까지.

**작성자가 변경을 감사할 수 있나?**
아니요. 작성자는 자기 작업에 판정을 기록하지 않고, 감사를 거치는 변경은 작성자, 감사자, 랜딩하는 세션이 서로 다른 세 세션이다.

**READY 노트와 상태 `ready`는 무엇이 다른가?**
READY 노트(`LANE-READY-INTEGRATION <card> head=<40hex>`)는 레인의 제출 신호이고, 리뷰가 필요하면 이 노트로 시작한다. 장부 상태 `ready`는 카드를 가져갈 수 있음을 뜻하는 카드 상태다. 노트는 통지이고, 장부가 진실이다.

**다음:** 리더 하나와 레인 둘을 설정하고(`moai cc -l`, `moai cc -a` 두 번) 카드 하나가 랜딩되는 것을 본다.
