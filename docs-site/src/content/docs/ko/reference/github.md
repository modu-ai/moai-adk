---
title: GitHub
description: GitHub 템플릿, CI 워크플로 파일, 라벨, 클레임, 머지 트레인, 감사 상태 — GitHub는 릴리스와 CI, 게이트를 실고, 작업 레저는 로컬에 남습니다.
sidebar:
  order: 1
source_blob: "53d96fb2b70f99532faf3517eb721bee480dd98e"
---

MoAI에서 GitHub의 역할은 좁습니다. 릴리스와 CI, 릴리스 게이트를 실는 것입니다. 작업 자체는 그곳에서 추적되지 않습니다 — 작업 레저는 프로젝트의 로컬 카드입니다([카드](/ko/workflow/cards/) 참고). 이 저장소 자신의 배치가 그 분업을 보여 줍니다. 보호 브랜치 룰셋이 무엇이든 머지되기 전에 상태 검사를 갖춘 풀 리퀘스트를 요구하고, `moai/audit` 상태 — `forge-audit-status`가 정확한 커밋에 올립니다 — 는 감사된 헤드가 자기 게이트를 통과했음을 기록합니다. 레인은 레저의 카드를 수행하고, GitHub는 풀 리퀘스트에서만 변경을 봅니다.

이 페이지의 거의 모든 명령어는 읽기 전용이거나 미리보기와 함께 씁니다. 읽기는 GET만 쓰고, 쓰기는 plan → apply 쌍으로 나가거나(**plan**은 미리보기를 출력하고 아무것도 쓰지 않습니다. **apply**는 정확히 미리 본 집합을, 미리보기의 다이제스트와 함께만 씁니다) 보내기 전에 의도로 기록됩니다.

## 템플릿, CI 파일, 라벨

- `moai github-plan <PROJECT>`는 프로젝트의 GitHub 템플릿을 표준 입력의 타입이 정해진 요청에서 미리 봅니다(`github_issues`가 옵트인합니다). `moai github-apply`는 plan 다이제스트와 함께 미리 본 템플릿을 씁니다.
- `moai project-ci-plan <PROJECT>`는 MoAI가 생성하는 CI 워크플로 파일을 미리 봅니다. 프로젝트 프로파일에 저장된 답과 선언된 검사에서 각 파일을 계획하고, 디스크의 파일과 기록된 베이스라인과 비교합니다 — created, merged, unchanged, 또는 유지되는 conflict — 그리고 월 비용 추정과 plan 다이제스트를 출력합니다. 이전 apply가 썼는데 그 답들이 이제 만들어 내지 않는 파일은 stale로 보이고, 그 경로가 `remove`에 있고 그 뒤로 바뀌지 않았을 때만 지워집니다. `moai project-ci-apply`가 미리 본 것을 씁니다.
- `moai labels-plan <PROJECT>`는 `.github/moai/labels.yml`에서 프로젝트의 GitHub 라벨 동기화를 미리 봅니다. GET으로만 읽고 라벨을 절대 지우지 않습니다. `moai labels-apply`가 미리보기를 적용하고, `moai labels-check --repo <OWNER/REPO> <PROJECT>`는 그 파일이 선언하는 축 규칙 — 정확히 하나의 `type:*`, 정확히 하나의 `priority:*`, 한두 개의 `area:*`, 나열되지 않았거나 은퇴한 것 없음 — 을 깨는 열린 Issue를 보고합니다.

## 클레임: 이슈 하나, 작업자 하나

**클레임**은 세션이 예약한 작업입니다. 카드 예약의 GitHub 쪽 쌍둥이로, 두 레인이 하나의 Issue를 동시에 수행하는 일이 없습니다. 쥔 사람이 정확히 하나의 클레임 코멘트를 올리고, 그 뒤의 모든 단계가 그것에 대해 검증합니다:

- `moai claim-acquire <PROJECT>`가 작업을 클레임합니다. 같은 호스트 저널 직렬화 뒤에서 정확히 하나의 클레임 코멘트를 올려 재시도가 두 번 올리지 못하게 하고, 작업 키와 함께 기록을 남깁니다.
- `moai claim-verify <PROJECT>`는 커밋이나 푸시 전에 클레임 소유권을 다시 검증합니다. 플래그로(`--issue N --comment ID --lane NAME`) 또는 `--hook`와 함께 호스트의 PreToolUse 검사로, 그 거부는 exit 2로 끝납니다. 클레임을 검증할 수 없는 커밋은 일어나지 않습니다.
- `moai claim-timeout-check`는 다른 레인이 클레임을 시간 초과로 인수하기 전에 세 인수 조건을 검사합니다. 쥔 사람의 리스가 만료됐는지, 클레임을 이름 대는 요청자의 코멘트가 1800초 동안 답 없이 지났는지, 쥔 사람이 7200초 동안 활동이 없었는지. 셋 다 성립하면 각 조건의 증거와 인계 줄을 실어 `met`을 출력합니다. 실패한 읽기는 `uncertain`이고, 아무것도 올리지 않습니다.
- `moai claim-expired <PROJECT>`는 리스가 끝난 열린 클레임을 가장 오래 만료된 것부터 나열합니다. 나열일 뿐입니다. 인수에는 여전히 시간 초과 검사와 인계 줄이 필요합니다.
- `moai claim-show --task <TASK>`는 현재 클레임 기록을 보여 주고, `moai claim-release --task <TASK> --epoch <EPOCH>`는 활성 클레임을 cancelled로 닫고, `moai claim-handoff`는 명시적인 리더 인계로 클레임을 `handed_off`로 닫기 전에 생존 탐지와 워크트리 증거를 거치며, `moai claim-link`는 활성 클레임을 여러분이 실제로 일하는 워크트리와 브랜치에 가리키게 합니다 — 경로와 브랜치는 git에서 읽고 절대 타이핑하지 않습니다 — 그래서 훅 검사가 그곳의 커밋들을 지켜 줍니다.
- `moai audit-claim-stale <PROJECT>`는 닫힌 풀 리퀘스트에 남은 감사 예약을 나열합니다 — 그 헤드에 대한 판정 줄 없이 `moai-audit-claim:` 줄을 아직 실고 있는 최종 헤드 — 그래서 낡은 예약이 조용히 잊히는 대신 보입니다.

## 큐와 머지 트레인

`moai queue-free <PROJECT>`는 레인이 가져갈 수 있는 열린 카드를 나열합니다. GitHub에서 GET으로만 읽습니다. 모든 열린 Issue는 하나의 버킷에 들어갑니다 — `free`, `expired`, `unjudged`, `reserved`, `claimed`, `held`, `epics`, `blocked` — 그리고 `startable_count`는 레인이 지금 시작할 수 있는 작업만 셉니다. 그래서 만료된 클레임과 본문이 HOLD라고 말하는 카드는 따로 나열됩니다. `moai queue-query <PROJECT>`는 머지 트레인 — 랜딩을 기다리는 헤드들의 순서 있는 줄 — 을 리더가 고정해 둔 Issue 코멘트에서 읽습니다.

`moai close-check --repo <OWNER/REPO> <ISSUE>`는 Issue가 닫힐 수 있는지 답합니다. 첫 줄이 `CLOSE-TABLE #<n>`인 가장 최근 코멘트가, 모든 행이 met이고 뒤에 증거가 붙은 기준 표를 실고 있어야 하고, 그 Issue를 청구한 열린 풀 리퀘스트가 없어야 합니다. 판정은 `close`, `keep_open`, `no_table`, `already_closed`, `uncertain`입니다. GraphQL 요청 한 번, 쓰는 것은 없습니다.

## 시각과 대기

`moai card-times`는 표준 입력의 요청에서 카드 1개부터 50개까지와 그들의 풀 리퀘스트 서버 시각을 읽습니다. 카드마다 디스패치 시각들, 첫 클레임, `pr-wait:` 줄들이고, 풀 리퀘스트마다 열림, ready가 됨, 큐에 들어감, CI가 돌았음, 감사 예약과 판정, 수리와 머지의 시각입니다. 각 단계는 `observed`(서버 시각), `absent`, `unknown` 중 하나이고, 양 끝이 관찰됐을 때만 구간에 길이가 생기므로 흐름 시간 측정이 정직하게 유지됩니다. `moai wait --repo <OWNER/REPO> <KIND>`는 GitHub에서 조건이 성립할 때까지 기다립니다 — `ci`(한 헤드의 모든 워크플로 실행이 끝남), `comment`(새 코멘트, 접두사 줄을 곁들일 수 있음), `pr`(풀 리퀘스트가 헤드를 떠나거나 닫힘) — 조건부 요청으로 하나씩 폴링하고, 시간 초과에 `matched: false`로 답합니다.

## 풀 리퀘스트

`moai pr-body-render <PROJECT>`는 클레임의 풀 리퀘스트 본문을 그립니다. 참조와 정확한 SHA들, 체크 리시트, 작업 표식이므로 PR 본문이 재타이핑이 아니라 기록에서 조립됩니다. `moai pr-confirm <PROJECT>`는 풀 리퀘스트의 확인을 기록합니다. `pr_create` 의도를 확인하고 클레임 기록을 `pr_ready`로 옮깁니다.

## 외부 쓰기

추측해서는 안 되는 GitHub 쓰기는 보내기 주위에서 기록됩니다. `moai effect-intend`는 보내기 전에 의도를 기록합니다(페이로드 다이제스트 포함). `moai effect-confirm`은 쓰기가 돌아오면 확인하고 불확실하다고 표시할 수도 있습니다. `moai effects-reconcile`은 불확실한 것들을 안정 표식으로 리모트와 대조합니다. 읽기만 하고, 다시 만들지는 않습니다. 외부로 나가는 것은 기록 없이는 없고, 확신을 위해 두 번 보내는 일도 없습니다.

## 포지 도우미

**포지**는 호스팅 저장소 쪽 — 여기서는 GitHub — 의 MoAI 이름입니다. 네 명령어가 그것을 직접 다룹니다. `moai forge-read <PROJECT>`는 Issue와 코멘트를 작업으로 읽습니다(GET만. 그 poll 상태는 `<PROJECT>/.moai-cli/forge/poll-state.json`, 이전 세대의 폴더에 삽니다. [파일과 폴더](/ko/reference/files/) 참고). `moai forge-links-probe <PROJECT>`는 하나의 Issue에 대해 sub-issue와 의존성 API가 답하는지 들여보고 링크를 계획합니다 — API 쓰기 의도, 또는 `Parent:`/`Blocked-By:` 본문 줄. `moai forge-report`는 한 실행의 보고서 코멘트 하나를 그 Issue에 만들거나 갱신합니다. 큰 출력은 본문 대신 artifact 참조로 갑니다. 그리고 `moai forge-audit-status`는 `moai/audit` 커밋 상태를 정확한 SHA에 올립니다 — 릴리스 게이트가 요구하는 상태입니다.

## 다음으로 볼 곳

[카드](/ko/workflow/cards/)는 이 명령어들이 Issue에 비추는 로컬 레저이고, [리뷰와 머지](/ko/workflow/review-and-merge/)는 `forge-audit-status`가 올리는 판정의 감사 라운드입니다.
