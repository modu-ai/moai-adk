---
title: GitHub
description: moai 명령어가 GitHub에서 하는 일. 템플릿, CI 워크플로 파일, 라벨, 릴리스 풀 리퀘스트와 그 audit 상태, Issue 클레임. GitHub는 릴리스와 CI, 릴리스 게이트를 싣고, 카드 장부는 로컬에 있습니다.
sidebar:
  order: 1
source_blob: "90e99eae8bd00758baae4de1eef22c842a861ee7"
---

MoAI에서 GitHub의 역할은 좁습니다. 릴리스와 CI, 릴리스 게이트를 맡는 것입니다. GitHub는 일 장부가 아닙니다. 일 장부는 프로젝트의 로컬 카드 장부입니다([카드](/ko/workflow/cards/) 참고). 카드의 본문, 기준, 노트, 예약이 그 카드의 상태이고, 레인은 `moai card take`로 카드를 가져갑니다.

이 저장소의 GitHub Actions가 검사를 돌리는 때는 릴리스, 릴리스 리허설(`candidate/release-dry-**`), 랜딩 게이트(`candidate/land-**`), 그리고 `work_flow.card_check: actions`일 때 레인의 카드 체크(`candidate/**`, Windows·macOS 보조 실행은 `candidate/os-**`)입니다. 카드 체크와 랜딩 게이트의 브랜치는 실행이 끝나면 지웁니다. 릴리스 때는 사람이 검증된 로컬 팁에서 만든 브랜치 하나, `release/v{head}.{yearweek}.{n}`을 푸시합니다. 릴리스 풀 리퀘스트 하나가 `main`을 대상으로 올라갑니다. 이 풀 리퀘스트는 `audit-gate`와 `check-guard` 두 체크를 시작하고, 커밋을 하나도 쓰지 않은 세션의 독립 리뷰를 받습니다([리뷰와 머지](/ko/workflow/review-and-merge/) 참고). 풀 리퀘스트를 카드나 레인마다 올리지 않고, 통합 브랜치로의 푸시는 GitHub에서 아무것도 실행하지 않습니다. 이 페이지의 명령어들이 다루는 풀 리퀘스트는 바로 그 릴리스 풀 리퀘스트입니다.

이 페이지의 거의 모든 명령어는 읽기 전용이거나 미리보기를 거쳐 씁니다. 읽기는 GET만 씁니다. 쓰기는 plan → apply 쌍으로 나가거나(**plan**은 미리보기를 출력하고 아무것도 쓰지 않습니다. **apply**는 정확히 미리 본 집합을, 미리보기의 다이제스트와 함께만 씁니다) 보내기 전에 의도로 기록됩니다.

## 템플릿, CI 파일, 라벨

이 명령어들은 프로젝트의 파일과 라벨을 씁니다.

- `moai github-plan <PROJECT>`는 프로젝트의 GitHub 템플릿을 표준 입력으로 받은 요청(타입이 정해져 있습니다)으로 미리 보여 줍니다(옵트인은 `github_issues`입니다). `moai github-apply`는 plan 다이제스트와 함께 미리 본 템플릿을 씁니다.
- `moai project-ci-plan <PROJECT>`는 MoAI가 프로젝트에 생성하는 CI 워크플로 파일을 미리 봅니다. 프로젝트 프로파일에 저장된 답과 선언된 체크에서 각 파일을 계획하고, 디스크의 파일과 기록된 베이스라인과 비교합니다. 결과는 created, merged, unchanged, 또는 유지되는 conflict입니다. 월 비용 추정과 plan 다이제스트도 출력합니다. 이전 apply가 썼는데 그 답들이 이제 만들어 내지 않는 파일은 stale로 보이고, 그 경로가 `remove`에 있고 그 뒤로 바뀌지 않았을 때만 지워집니다. `moai project-ci-apply`가 미리 본 것을 씁니다.
- `moai labels-plan <PROJECT>`는 `.github/moai/labels.yml`에서 프로젝트의 GitHub 라벨 동기화를 미리 봅니다. GET으로만 읽고 라벨을 절대 지우지 않습니다. `moai labels-apply`가 미리보기를 적용합니다. `moai labels-check --repo <OWNER/REPO> <PROJECT>`는 그 파일이 선언하는 축 규칙(정확히 하나의 `type:*`, 정확히 하나의 `priority:*`, 한두 개의 `area:*`, 나열되지 않았거나 은퇴한 것 없음)을 깨는 열린 Issue를 보고합니다.

## 릴리스 풀 리퀘스트와 audit 상태

- `moai audit-gate`는 같은 이름의 CI 작업이 내리는 판정입니다. 풀 리퀘스트의 판정 댓글을 읽고 `pass`, `fail`, `missing`을 출력합니다. 같은 리뷰어가 나중에 PASS를 올리지 않은 FAIL은 모든 티어에서 `fail`입니다. 티어 1과 2에서 `missing`은 정확히 이 헤드에 대한 PASS가 없다는 뜻입니다. PASS는 `Moai-Session:` 작성자가 아닌 리뷰어 레인이 올려야 합니다. 멤버가 쓴 댓글만 인정합니다. `--pr`을 주면 GitHub에서 풀 리퀘스트를 읽습니다(GET만). 아무것도 올리지 않습니다.
- `moai release-audit-summary <PROJECT>`는 로컬 git 이력과 카드 장부를 읽고 `audit-gate`가 읽는 댓글 하나를 출력합니다. `base..head`의 first-parent 커밋마다 한 줄이며, 오래된 것부터 나열합니다. 줄에는 그 커밋이 닫은 카드의 판정(`PASS`), 나중의 랜딩이 흡수한 커밋(`ABS`), 통과한 판정이 없는 모든 커밋(`NONE`, `FAIL`)이 적힙니다. 기본 실행은 출력만 합니다. `--post`는 댓글을 한 번 올리며, `--pr`, `--repo`, 같은 실행의 `plan_digest`, `--permission-reference`가 모두 있을 때만 됩니다.
- `moai forge-audit-status`는 정확한 SHA에 `moai/audit` 커밋 상태를 올립니다. 이 저장소에서는 `audit-gate` 작업이 게이트의 판정으로 그 상태를 직접 올립니다. 통과하면 success, 아니면 failure입니다.

## 카드와 Issue

- `moai card-import-plan --from <FROM> --repo <REPO> <PROJECT>`는 호스트 프로젝트의 열린 이슈를 로컬 카드 장부의 카드로 바꾸는 일을 미리 봅니다. GET 요청만 보내고 아무것도 쓰지 않습니다. `moai card-import-apply`는 호스트가 지금 돌려주는 이슈가 미리보기의 `plan_digest`와 여전히 같을 때만 그것들을 draft 카드로 씁니다. 예약되는 것도, 호스트에서 닫히거나 바뀌는 이슈도 없습니다.
- `moai card-summary-plan --card <CARD> --to <TO> <PROJECT>`는 카드가 그 이슈나 풀 리퀘스트에 올릴 정확한 텍스트를 `plan_digest`와 함께 보여 줍니다. 로컬 카드 장부만 읽습니다. `moai card-summary-apply`는 그 텍스트를 한 번 올립니다. 멤버의 댓글이 이미 그 카드의 마커를 갖고 있으면 아무것도 올리지 않고 `already_posted`로 답합니다. 이 명령어들 가운데 호스트에 쓰는 것은 이것 하나뿐입니다.

## Issue 클레임과 Issue 큐

이 명령어들은 GitHub Issue와 그 댓글을 다룹니다. MoAI 자체의 흐름에서는 작업을 예약하는 데 쓰이지 않습니다. 카드는 `moai card take`로 예약합니다.

- `moai claim-acquire <PROJECT>`는 Issue에 클레임 댓글 하나를 달아 작업을 클레임하고 기록합니다. `moai claim-verify <PROJECT>`는 커밋이나 푸시 전에 클레임을 다시 검증합니다. 플래그(`--issue N --comment ID --lane NAME`)로 쓰거나, `--hook`으로 호스트의 PreToolUse 검사로 씁니다. 거부하면 종료 코드 2로 끝납니다.
- `moai claim-show --task <TASK>`는 현재 클레임 기록을 보여 줍니다. `moai claim-release`는 활성 클레임을 cancelled로 닫습니다. `moai claim-handoff`는 리더가 명시적으로 인계하는 명령어입니다. `moai claim-link`는 클레임 기록이 지금 일하는 워크트리와 브랜치를 가리키게 합니다. 경로와 브랜치는 git에서 읽습니다.
- `moai claim-expired <PROJECT>`는 리스가 끝난 열린 클레임을 나열합니다. `moai claim-timeout-check`는 다른 레인이 타임아웃으로 클레임을 넘겨받기 전에 성립해야 하는 세 조건을 검사하며, 아무것도 올리지 않습니다. `moai audit-claim-stale <PROJECT>`는 닫힌 풀 리퀘스트에 남은 리뷰 예약을 나열합니다.
- `moai queue-free <PROJECT>`는 레인이 가져갈 수 있는 열린 카드를 GitHub에서 GET으로만 읽어 나열합니다. 열린 Issue는 모두 다음 버킷 중 하나에 들어갑니다. `free`, `expired`, `unjudged`, `reserved`, `claimed`, `held`, `epics`, `blocked`입니다. `moai queue-query <PROJECT>`는 리더가 고정한 Issue 댓글에서 머지 트레인을 읽습니다.
- `moai close-check --repo <OWNER/REPO> <ISSUE>`는 가장 최근의 `CLOSE-TABLE #<n>` 댓글을 바탕으로 Issue를 닫아도 되는지 답합니다. 답은 `close`, `keep_open`, `no_table`, `already_closed`, `uncertain`입니다. 아무것도 쓰지 않습니다.

## 시간, 대기, 풀 리퀘스트 본문

`moai card-times`는 표준 입력의 요청에서 카드 1~50개와 그 풀 리퀘스트의 서버 시각을 읽습니다. 각 단계는 `observed`(서버 시각), `absent`, `unknown` 중 하나이고, 구간은 양 끝이 모두 observed일 때만 길이를 가집니다. `moai wait --repo <OWNER/REPO> <KIND>`는 GitHub에서 조건이 성립할 때까지 기다립니다. 조건은 `ci`(헤드의 모든 워크플로 실행이 끝남), `comment`(새 댓글, 선택적으로 접두 줄 포함), `pr`(풀 리퀘스트가 그 헤드를 벗어났거나 닫힘)입니다. 시간 초과 시 `matched: false`로 답합니다. `moai pr-body-render <PROJECT>`는 클레임의 풀 리퀘스트 본문을 렌더링합니다. refs, 정확한 SHA, 체크 receipt, 작업 마커가 들어갑니다. `moai pr-confirm <PROJECT>`는 풀 리퀘스트의 확인 응답을 기록합니다. `pr_create` 의도를 확정하고 클레임 기록을 `pr_ready`로 옮깁니다.

## 외부 쓰기

결과를 추측해서는 안 되는 GitHub 쓰기는 보내기 전후에 기록됩니다. `moai effect-intend`는 보내기 전에 의도를 기록합니다. `moai effect-confirm`은 쓰기가 돌아온 뒤 그것을 확정하거나 uncertain으로 표시합니다. `moai effects-reconcile`은 uncertain인 것들을 안정적인 마커로 원격과 맞춰 봅니다. GET만 쓰고 쓰기를 다시 만들지 않습니다.

## forge 도우미

**forge**는 호스팅되는 저장소 쪽, 여기서는 GitHub을 가리키는 MoAI의 이름입니다. `moai forge-read <PROJECT>`는 Issue와 댓글을 작업으로 읽습니다(GET만). `moai forge-links-probe <PROJECT>`는 서브 이슈와 의존성 API가 한 Issue에 답하는지 살피고 링크를 계획합니다. API 쓰기 의도이거나 `Parent:`와 `Blocked-By:` 본문 줄입니다. `moai forge-report`는 한 실행의 Issue에 그 실행의 보고 댓글 하나를 만들거나 갱신합니다. 큰 출력은 본문에 싣지 않고 아티팩트 참조로 대신합니다.
