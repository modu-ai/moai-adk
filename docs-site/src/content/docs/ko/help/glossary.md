---
title: 용어집
description: MoAI의 어휘, 항목마다 한두 줄 — 레저의 단어들, 흐름의 단어들, 그리고 문서 사이트 자신이 만들어진 도구들.
sidebar:
  order: 3
source_blob: "81f3c291b20f281c72aa8e27d6dd690d92dd7694"
---

아래의 모든 용어는 이 가이드의 페이지들이 그것을 쓰는 방식 그대로 풀려 있고, 각 항목이 깊이 설명하는 페이지로 연결됩니다. 워크플로 단어들이 처음 나오는 곳, 풀이와 함께,는 [동작 방식](/ko/concepts/how-it-works/)과 [Agentic Git Flow](/ko/concepts/agentic-git-flow/)입니다.

- **auditor** — 변경을 쓰지 않은 세션. 제출된 정확한 리비전을 읽고, 카드의 수용 기준과 비교해 판단하고, 판정을 직접 기록합니다. 작성자는 절대 감사하지 않습니다. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **bundle** — `moai bundle` 명령어가 READY 헤드들에서 조립하는 NeXT-Flow 번들: 한 번의 랜딩 라운드가 고려하는 제출된 헤드들의 집합. 코드 쪽에서는 또 다른 단어입니다. **context bundle**, 읽는 사람이 무엇을 봤는지 증명하는 다이제스트와 함께의 파일 범위. ([리뷰와 머지](/ko/workflow/review-and-merge/), [코드 인덱스와 검색](/ko/setup/code-map/))
- **card** — 프로젝트 레저의 작업 단위 하나. 본문, 수용 기준, 노트, 예약이 그 상태이고, 닫는 것은 랜딩뿐입니다. ([카드](/ko/workflow/cards/))
- **compare-and-swap (CAS)** — 명령어가 마지막에 본 자리를 브랜치가 아직 가리킬 때만 브랜치가 움직입니다. 랜딩이 통합 브랜치를 움직이는 유일한 방법이어서, 움직인 팁이 덮어쓰이는 일이 없습니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **criterion** — 수용을 판정하는 검증 가능한 문장 하나. 증거로만, 명령어로 met으로 표시되지, 문서나 다른 에이전트의 말로는 결코 아닙니다. ([SPEC과 TDD](/ko/workflow/spec-and-tdd/))
- **evidence** — 실행된 명령어와 그 출력, 종료 코드를 다음에 읽는 사람이 찾을 수 있는 곳에 기록해 둔 것. 검사는 그 명령어가 실행되고 그 출력이 확인됐을 때만 통과한 것으로 셉니다. ([동작 방식](/ko/concepts/how-it-works/))
- **Expressive Code** — 이 문서 사이트의 코드 블록 렌더러. 그 플러그인 하나가 모든 코드 펜스를 macOS 터미널 창으로 바꿉니다. ([문서](/ko/workflow/docs/))
- **generation** — 카드 예약이 돌려주는 버전 번호. 카드의 모든 쓰기가 이것으로 게이트됩니다. 코드 쪽에서는 같은 단어, 다른 의미입니다. 인덱스 세대, 코드 맵의 불변 스냅샷 하나. ([카드](/ko/workflow/cards/), [코드 인덱스와 검색](/ko/setup/code-map/))
- **guard** — 통합 브랜치에 대한 알리지 않은 변경을 거부하는 검사. git 훅이 브랜치 쓰기마다 `moai card guard`를 실행합니다. 가드를 약화시키는 것은 판정이 FAIL이 될 수 있는 네 가지 원인 중 하나입니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/), [리뷰와 머지](/ko/workflow/review-and-merge/))
- **HeadVer build** — 개발 버전 `{head}.{yearweek}.{build}`: 손으로 매기는 숫자 하나, 빌드의 ISO 주, 그리고 오르기만 하는 빌드 카운터. `moai build-number`가 다음 번호를 나눠 줍니다. ([설치](/ko/start/install/))
- **heavy slot** — 머신 전체의 락 하나로, 머신의 모든 세션을 통틀어 무거운 작업을 한 번에 하나만 돌게 합니다. 무거운 명령어는 그 안에서 실행됩니다. ([검사](/ko/workflow/verify/))
- **HOLD** — 사용자만 내릴 수 있는 결정을 기다리는 멈춘 상태. 카드에 `LANE-BLOCKED kind=decision` 노트로 기록되며, 결정과 선택지, 기본값을 이름 댑니다. ([리더와 레인 세션](/ko/workflow/team/))
- **integration branch (NeXT)** — 끝난 모든 변경이 합류하는 유일한 브랜치. 이름은 **NeXT**: New · engineering · eXperience · Together — 사람과 에이전트가 나란히 하나의 제품을 만든다는 뜻. 움직이는 것은 랜딩 명령어뿐입니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **landing** — 끝나고 감사까지 마친 변경 하나를 통합 브랜치로 명령으로 합치는 것. compare-and-swap 한 번, 같은 호출에서 카드를 닫습니다. “작업은 병렬로. 랜딩은 한 번.” ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **landing engine** — `moai card land` 명령어 자체를 하나의 역할로 셉니다. 하나의 변경에서 작성자와 감사자, 랜더는 서로 다른 세션 셋입니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/))
- **lane** — 자기 워크트리에서 카드를 한 번에 하나씩 수행하는 세션으로, `agent-<english name>` 이름입니다. ([리더와 레인 세션](/ko/workflow/team/))
- **leader** — 프로젝트에 등록된 조율 창, 세션 `leader-<project name>`. 레인을 감독하고, 결정을 전하고, 감사된 헤드를 랜딩합니다. ([리더와 레인 세션](/ko/workflow/team/))
- **lease** — 카드 예약이 그 아래에서 유지되는 시간이 정해진 홀드. 만료될 수 있고, 긴 대기 전에 갱신됩니다. ([카드](/ko/workflow/cards/))
- **ledger** — 프로젝트가 자기 카드를 기록해 둔 로컬 기록이고, `moai card` 명령어가 읽고 씁니다. 작업 레저입니다. GitHub는 릴리스와 CI, 릴리스 게이트를 실을 뿐, 이것이 아닙니다. ([카드](/ko/workflow/cards/))
- **line lease** — 공유 파일의 특정 줄에 대한 짧은 리스, `moai card line-lease`. 쓰기 범위가 그 파일을 쥐지 못할 때 카드가 그것을 쓰는 방법이고, 쓰기 직후에 돌려줍니다. ([프로젝트 설정](/ko/workflow/project-setup/))
- **Pele** — 이 문서 사이트가 Mermaid 펜스를 그리는 도구. 각 페이지가 읽혀질 때 브라우저 안에서 돌아가는 Mermaid-to-SVG 렌더러로, 그래서 그림이 빌드 시점 파일 없이 밝은 테마와 어두운 테마를 따라갑니다. ([문서](/ko/workflow/docs/))
- **READY note** — 레인의 제출 신호로, 첫 줄은 `LANE-READY-INTEGRATION <card> head=<40hex>`. 독립 리뷰를 시작하며, 알림이지 레저 상태 `ready`가 아닙니다. ([카드](/ko/workflow/cards/))
- **receipt** — 한 단계가 실제로 한 일을 쓰는 기록. 검사 실행은 명령어마다 종료 코드를, apply는 옮겨지거나 발행된 파일마다 기록을 남깁니다. revert와 감사는 기억이 아니라 리시트를 읽습니다. ([검사](/ko/workflow/verify/), [Claude Code와 git 설정](/ko/setup/host-settings/))
- **shared file** — 두 카드 이상이 쓰고 싶어 할 수 있는 파일로, 프로젝트 프로파일에 이름이 남습니다. 카드는 절대 자기 범위에 넣지 않고 라인 리스로만 씁니다. ([프로젝트 설정](/ko/workflow/project-setup/))
- **SPEC** — 카드 하나가 구현할 설계로, `.moai/specs/<SPEC-ID>/spec.md`에 쓰이며 수용 기준마다 verify 명령어 하나를 실습니다. 위험한 변경(tier 2)을 위해 쓰이지, 모든 카드를 위해 쓰이지는 않습니다. ([SPEC과 TDD](/ko/workflow/spec-and-tdd/))
- **staleness (blob-based)** — 번역이 영어 원문에 대해 최신인지 낡았는지 판정하는 방법. 시간이 아니라 내용의 git blob id로 판정합니다. 내용 변화는 모든 번역을 한꺼번에 낡게 만들고, 내용이 변하지 않는 손길은 아무것도 낡게 만들지 않습니다. ([문서](/ko/workflow/docs/))
- **trailer** — 커밋 메시지 안의 신원 줄(`Moai-Spec`, `Moai-Session`). `moai trailers`가 출력하고 `moai trailer-check`가 검사하며, 손으로 입력하지 않습니다. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **verdict** — 감사자가 리비전에 대해 기록한 판단. pass이거나, 네 가지 원인만의 fail — 기준과 다른 동작, 데이터 손실, 보안 문제, 약해진 가드. ([리뷰와 머지](/ko/workflow/review-and-merge/))
- **worktree** — git이 메인 체크아웃 옆에 함께 두는 별도 체크아웃. 모든 변경은 자기 것에서 준비되고, 프로젝트의 `.claude/worktrees/` 아래에 있습니다. ([Agentic Git Flow](/ko/concepts/agentic-git-flow/), [워크트리](/ko/setup/worktrees/))
- **write scope** — 카드의 예약이 자기 세션에게 바꾸도록 허용한 경로. 모든 쓰기는 세션이 쓰기 전에 `moai card check`가 이것에 대해 게이트합니다. ([카드](/ko/workflow/cards/))
