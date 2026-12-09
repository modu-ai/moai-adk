---
title: 용어집
description: MoAI의 어휘를 항목마다 한두 줄로 정리합니다. 카드 장부의 단어, 흐름의 단어, 그리고 문서 사이트 자체를 만드는 데 쓰는 도구.
sidebar:
  order: 3
source_blob: "a5a8cf57dc6d29e2531bfeb14ca779cc326f6d5c"
---

아래 용어는 모두 이 가이드의 페이지들이 쓰는 뜻 그대로 풀이했고, 각 항목은 그 용어를 깊이 설명하는 페이지로 연결됩니다. 워크플로 용어는 [동작 방식](/ko/concepts/how-it-works/)과 [Agentic Git Flow](/ko/concepts/agentic-git-flow/)에서 처음 풀이합니다.

- **auditor**: 변경을 쓰지 않은 세션. 제출된 정확한 리비전을 읽고 카드의 수용 기준과 비교해 판단하며, 판정을 직접 기록합니다. 작성자는 자기 변경을 리뷰하지 않습니다. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **bundle**: `moai bundle` 명령어가 READY 헤드에서 조립하는 NeXT-Flow 번들. 헤드를 나열하고 판단하고 하나의 브랜치로 합치며, 푸시하거나 풀 리퀘스트를 여는 동작은 하나도 없습니다. 코드 쪽에는 같은 단어의 다른 뜻이 있습니다. **context bundle**은 읽은 사람이 무엇을 봤는지 증명하는, 다이제스트가 붙은 파일 범위입니다. ([리뷰와 머지](/ko/workflow/review-and-merge/), [코드 인덱스와 검색](/ko/setup/code-map/))
- **card**: 프로젝트 카드 장부의 작업 단위 하나. 본문, 수용 기준, 노트, 예약이 그 상태이고, 닫는 것은 랜딩뿐입니다. ([카드](/ko/workflow/cards/))
- **compare-and-swap (CAS)**: 명령어가 마지막으로 본 자리를 브랜치가 아직 가리킬 때만 브랜치를 움직입니다. 랜딩이 통합 브랜치를 움직이는 유일한 방법이므로, 그 사이에 움직인 팁을 덮어쓰는 일이 없습니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **criterion**: 수용 여부를 판정하는, 검증할 수 있는 문장 하나. 증거와 명령어로만 met으로 표시하며, 문서나 다른 에이전트의 말만으로는 표시하지 않습니다. ([SPEC과 TDD](/ko/workflow/spec-and-tdd/))
- **evidence**: 실행한 명령어와 그 출력, 종료 코드를 다음 사람이 찾을 수 있는 곳에 기록한 것. 체크는 그 명령어를 실행하고 출력을 확인했을 때만 통과로 봅니다. ([동작 방식](/ko/concepts/how-it-works/))
- **Expressive Code**: 이 문서 사이트의 코드 블록 렌더러. 이 렌더러의 플러그인 하나가 모든 코드 펜스를 macOS 터미널 창으로 바꿉니다. ([문서](/ko/workflow/docs/))
- **generation**: 카드 예약이 돌려주는 버전 번호. 카드에 대한 모든 쓰기는 이 번호가 맞아야만 통과합니다. 코드 쪽에서는 같은 단어가 다른 뜻으로 쓰입니다. 인덱스 generation은 코드 맵의 불변 스냅샷 하나입니다. ([카드](/ko/workflow/cards/), [코드 인덱스와 검색](/ko/setup/code-map/))
- **guard**: 통합 브랜치에 대한 예고 없는 변경을 거부하는 체크. git 훅이 브랜치를 쓸 때마다 `moai card guard`를 실행합니다. 게이트를 약화시키는 것은 판정이 FAIL이 될 수 있는 네 가지 이유 중 하나입니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/), [리뷰와 머지](/ko/workflow/review-and-merge/))
- **HeadVer build**: 개발 버전 `{head}.{yearweek}.0-dev+{build}`. 같은 주의 릴리스는 `{head}.{yearweek}.{n}`이고 `{n}`은 `.0`부터입니다. 손으로 정하는 숫자 하나(이 세대는 `4`), 빌드의 ISO 주, 그리고 오르기만 하는 빌드 카운터로 이루어집니다. `moai build-number`가 다음 번호를 내줍니다. ([설치](/ko/start/install/))
- **heavy slot**: 머신 전체에 하나뿐인 락으로, 모든 세션을 통틀어 무거운 작업을 한 번에 하나만 실행하게 합니다. 무거운 명령어는 이 안에서 실행합니다. ([검사](/ko/workflow/verify/))
- **HOLD**: 사용자만 내릴 수 있는 결정을 기다리며 멈춘 상태. 카드에 `LANE-BLOCKED kind=decision` 노트로 기록하고, 결정과 선택지, 기본값을 밝힙니다. ([리더와 레인 세션](/ko/workflow/team/))
- **integration branch (NeXT)**: 끝난 모든 변경이 합류하는 유일한 로컬 브랜치. 이름은 프로젝트가 `.moai/project.yaml`에서 정하고, 기본값은 **NeXT**(New · engineering · eXperience · Together, 곧 사람과 에이전트가 나란히 하나의 제품을 만든다는 뜻)입니다. 움직이는 것은 랜딩 명령어뿐입니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **landing**: 끝나고 리뷰까지 마친 변경 하나를 통합 브랜치에 명령으로 합치는 일. compare-and-swap 한 번으로 이루어지고, 같은 호출에서 카드를 닫습니다. "작업은 병렬로. 랜딩은 한 번." ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **landing batch**: `moai card land-batch`가 함께 랜딩하는, 리뷰를 마친 헤드 2~4개. 합친 결과에 넓은 범위의 체크를 한 번 실행하고, 헤드마다 compare-and-swap을 한 번씩 하며, 실패한 헤드만 빼고 나머지를 랜딩합니다. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **lane**: 자기 워크트리에서 카드를 한 번에 하나씩 수행하는 세션으로, 이름은 `agent-<english name>`입니다. ([리더와 레인 세션](/ko/workflow/team/))
- **leader**: 프로젝트에 등록된 조율 창으로, 세션 이름은 `leader-<project name>`입니다. 레인을 감독하고, 결정을 전달하고, 리뷰를 마친 헤드를 랜딩합니다. ([리더와 레인 세션](/ko/workflow/team/))
- **lease**: 카드 예약이 유지되는 동안의, 시간이 정해진 점유. 만료될 수 있으므로 긴 대기 전에 갱신합니다. ([카드](/ko/workflow/cards/))
- **ledger**: 프로젝트가 자기 카드를 기록하는 로컬 기록으로, `moai card` 명령어가 읽고 씁니다. 곧 카드 장부입니다. GitHub는 릴리스와 CI, 릴리스 게이트를 담당할 뿐 카드 장부가 아닙니다. ([카드](/ko/workflow/cards/))
- **line lease**: 공유 파일의 특정 줄에 대한 짧은 리스, `moai card line-lease`. 카드가 자기 범위에 넣을 수 없는 파일을 쓰는 방법이며, 쓰고 나면 바로 돌려줍니다. ([프로젝트 설정](/ko/workflow/project-setup/))
- **Pele**: 이 문서 사이트가 Mermaid 펜스를 그리는 데 쓰는 다이어그램 도구. 각 페이지를 불러올 때 브라우저 안에서 실행되는 Mermaid-to-SVG 렌더러라서 빌드 시점에 만드는 파일이 없고, 다이어그램이 밝은 테마와 어두운 테마를 따라갑니다. ([문서](/ko/workflow/docs/))
- **READY note**: 레인의 제출 신호로, 첫 줄은 `LANE-READY-INTEGRATION <card> head=<40hex>`입니다. 독립 리뷰를 시작시키는 알림이며, 카드 장부 상태 `ready`가 아닙니다. ([카드](/ko/workflow/cards/))
- **receipt**: 한 단계가 실제로 한 일을 적은 기록. 체크 실행은 모든 명령어와 종료 코드를, apply는 옮기거나 쓴 모든 파일을 기록합니다. revert와 리뷰는 기억이 아니라 이 기록을 읽습니다. ([검사](/ko/workflow/verify/), [Claude Code와 git 설정](/ko/setup/host-settings/))
- **release branch**: 릴리스에 쓰는 유일한 브랜치 형태 `release/v{head}.{yearweek}.{n}`으로, 사람이 검증된 로컬 팁에서 만듭니다. 이 브랜치의 푸시가 CI를 실행하는 유일한 경우이고, 풀 리퀘스트는 `v4`로 가는 릴리스용 하나뿐이고, 카드마다 열지 않습니다. ([GitHub](/ko/reference/github/))
- **shared file**: 카드 둘 이상이 써야 할 수 있는 파일로, 프로젝트 프로파일에 이름이 올라 있습니다. 카드는 이 파일을 자기 범위에 넣지 않고 라인 리스로만 씁니다. ([프로젝트 설정](/ko/workflow/project-setup/))
- **SPEC**: 카드 하나가 구현할 설계로, `.moai/specs/<SPEC-ID>/spec.md`에 쓰며 수용 기준마다 verify 명령어가 하나 있습니다. 모든 카드가 아니라 위험한 변경(tier 2)을 위해 씁니다. ([SPEC과 TDD](/ko/workflow/spec-and-tdd/))
- **staleness (blob-based)**: 번역이 영어 원문과 맞는지, 낡았는지 판정하는 방법. 시간이 아니라 내용의 git blob id로 판정합니다. 내용이 바뀌면 모든 번역이 한꺼번에 낡은 것이 되고, 내용을 바꾸지 않는 touch는 아무것도 낡게 만들지 않습니다. ([문서](/ko/workflow/docs/))
- **tier 2**: 리뷰의 하한 목록(floor list)에 든 경로를 바꾸는 변경, 또는 삭제나 권한, 게이트, HOME을 건드리는 변경의 위험 등급. 사용자가 승인한 SPEC과 전체 리뷰를 거칩니다. ([SPEC과 TDD](/ko/workflow/spec-and-tdd/))
- **trailer**: 커밋 메시지 안의 신원 줄(`Moai-Spec`, `Moai-Session`). `moai trailers`가 출력하고 `moai trailer-check`가 검사하며, 손으로 입력하지 않습니다. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **verdict**: 리뷰하는 쪽이 리비전에 대해 기록한 판단. pass이거나 fail이며, fail은 네 가지 이유로만 냅니다. 기준과 다른 동작, 데이터 손실, 보안 문제, 약해진 게이트입니다. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **worktree**: git이 메인 체크아웃 옆에 따로 두는 체크아웃. 모든 변경은 자기 워크트리에서 준비하며, 프로젝트의 `.claude/worktrees/` 아래에 있습니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/), [워크트리](/ko/setup/worktrees/))
- **write scope**: 카드 예약이 해당 세션에 변경을 허용한 경로. 세션이 쓰기 전에 `moai card check`가 모든 쓰기를 이 범위와 대조해 통과 여부를 정합니다. ([카드](/ko/workflow/cards/))
