---
title: 빠른 시작
description: 새로 설치한 뒤 첫 변경이 랜딩되기까지 — 세션을 시작하고, 카드 한 바퀴를 돌리고, 어떤 업데이트 명령이 무엇을 건드리는지 알아둔다.
sidebar:
  order: 0
source_blob: "48de99c6d6cf1b8499f91da15a489e51c4026d18"
---

새로 설치한 뒤 첫 변경이 랜딩되기까지: 세션을 시작하고, 변경 하나를 카드로 한 바퀴 돌리고, 어떤 업데이트 명령이 무엇을 건드리는지 구별해 둔다.

이 페이지 전에 두 가지가 필요하다:

- 바이너리 설치 — [설치](/ko/start/install/)를 본다.
- 프로젝트 설정 — `/moai project`를 실행한다. 절차는 [첫 실행](/ko/start/first-run/)에 있다.

<!-- @cc:later: 런처 옵션 표는 설치된 빌드 4.2650.0-dev+116 기준이다. 더 새 빌드가 옵션을 바꾸거나 세션 이름의 짧은 옵션을 추가하면 그 빌드의 `moai cc --help`로 표를 고친다 -->

## 런처 옵션

프로젝트 폴더에서 `moai cc`를 실행한다(z.ai GLM 세션이면 `moai glm`): 역할 없는 세션 하나가 시작된다. 런처가 받는 옵션:

| 옵션 | 하는 일 |
| --- | --- |
| `-l, --leader` | 조율 창을 시작한다: 세션 `leader-<project name>`, 권한 우회, 첫 입력 `/moai leader` |
| `-a, --agent` | 레인을 시작한다: 비어 있는 `agent-<english name>` 가운데 무작위로 고른 세션(런처 목록의 이름 가운데 이 머신에서 비어 있는 것이 하나도 없을 때만 `agent-<english name>-2`처럼 2부터 9까지 번호를 붙인 이름을 고르고, 그 이름까지 모두 쓸 수 없을 때만 거절한다), 권한 우회, 첫 입력 `/moai agent` |
| `--name <NAME>` | 세션 이름(역할 플래그와 함께 쓰면 이 이름이 자동으로 붙은 이름을 대체한다) |
| `--model <MODEL>` | 메인 모델(기본값 `opus`. Claude Code 2.1.354 이상이면 `claude-opus-5-6`, `claude-sonnet-5-6`도 선택 가능) |
| `--effort <EFFORT>` | Effort(기본값은 `cc`와 `glm` 모두 `medium`) |
| `--key <NAME>` | 이번 실행에만 지정한 이름의 glm 키를 쓴다(볼트에서 읽고, 절대 출력하지 않는다) |
| `--advisor [<MODEL>]` | Claude 호스트의 어드바이저 모델(값을 비워 두면 기본값 `opus`); 사용 크레딧에 청구될 수 있다 |
| `--permissions` | 권한 프롬프트를 유지한다(이 옵션이 없으면 `cc`는 auto 모드로, `glm`은 우회로 시작한다) |
| `-r, --resume [<ID>]` | id나 이름으로 세션을 이어 간다; `-r`만 쓰면 호스트의 고르기 화면을 연다; `-a`와 함께 쓸 때는 값이 그 레인의 `agent-` 이름이 아닌 이상 `--name`을 함께 준다 |
| `-c, --continue` | 현재 폴더에서 가장 최근 대화를 이어 간다 |
| `--dry-run` | 호스트를 시작하는 대신 실행이 돌릴 명령어를 JSON으로 출력한다 |

## 카드 한 바퀴

변경 하나가 카드 한 장을 통과한다 — add부터 랜딩된 커밋까지. 먼저 `/moai project`를 실행한다 — 프로필을 만들고 장부를 등록한다. 그다음, 프로젝트에서:

이 한 바퀴는 카드 흐름 NeXT-Flow를 전제로 한다 — `moai card submit`은 통합 브랜치를 프로필의 `work_flow`에서 읽으므로, 다른 흐름이면 카드를 넘기기를 거절한다. `/moai project`가 git 워크 플로를 물으면 NeXT-Flow(여러 AI 에이전트가 동시에 작업할 때의 흐름)를 고르고, 이미 설정된 프로필은 `.moai/project.yaml`에서 `work_flow.flow`를 `next-flow`로 바꾼다.

```sh
moai card add --title "Add a greeting module" --ac "The module prints a greeting" --scope src/
moai card ready C-1
moai card take C-1 --worktree .claude/worktrees/first-change --branch card/first-change
moai card check C-1 --generation 1 --path src/greeting.rs
# 파일을 고치고, 브랜치에서 커밋한다
moai card criterion C-1 1 --generation 1 --met --evidence "test run"
moai card submit C-1 --generation 1
# 위험한 변경은 독립 리뷰가 판정하고, 리더가 랜딩한다
```

[카드](/ko/workflow/cards/)가 이 명령들 사이의 카드 상태를 설명한다.

## 혼자일 때와 팀일 때

위의 한 바퀴가 NeXT-Flow이고, 격리된 병렬 에이전트 세션을 위한 개발자 한 사람의 흐름이다. 팀은 그 위에서 일한다.

| 층 | 하는 일 | 공유하는 것 |
| --- | --- | --- |
| 개인: NeXT-Flow | 카드, 워크트리, 로컬 통합 브랜치 랜딩 | 카드 장부는 공유하지 않음 |
| 팀: GitHub Flow 또는 git-flow | 그 브랜치에서 `main`으로 pull request, 사람의 리뷰, 머지 | SPEC, 코드, pull request 리뷰 |

카드 장부는 공유하지 않는다. git-flow를 쓰는 팀은 팀의 통합 브랜치로 pull request를 열고, 열려면 기본으로 꺼져 있는 `remote_copy` 설정이 필요하다. [Agentic Git Flow](/ko/concepts/agentic-git-flow/)를 본다.

## 업데이트와 프로젝트

MoAI를 최신으로 유지하는 명령은 세 개고, 건드리는 계층이 다르다:

| 명령 | 실행되는 곳 | 건드리는 것 | 실행 시점 |
| --- | --- | --- | --- |
| `moai update` | 터미널 | 사용자 계층: 설치된 스킬과 에이전트, HOME 아래의 전역 지시 파일. 지금 `moai` 바이너리에 함께 온 패키지로 갱신한다 | 새 머신, 또는 새 릴리스를 설치한 뒤 |
| `/moai project` | 세션 안 | 이 프로젝트의 사실: 인터뷰가 `.moai/project.yaml`과 `CLAUDE.md`의 관리 절에 기록한다 | 프로젝트마다 한 번, 프로젝트의 도구가 바뀌면 다시 |
| `/moai update` | 세션 안 | 이 프로젝트의 MoAI 관리 파일과 설정, 이전 세대 상태가 있으면 그것까지 | 새 버전 뒤, `/moai project`를 이미 실행한 프로젝트에서 |

`moai update`는 `moai` 바이너리를 내려받지 않는다. 새 릴리스로 올리려면 [설치 스크립트](/ko/start/install/)를 다시 실행한 다음 `moai update`를 실행한다.

무엇이 바뀌고 무엇이 그대로인가: 직접 쓴 파일과 프로젝트 자체의 데이터는 그대로다. 모든 쓰기는 미리 보기를 보여 주고 확인을 받은 뒤에만 적용되며, 되돌릴 복구 명령도 있다.

## 다음으로 갈 곳

- [설치](/ko/start/install/) — 바이너리와 Claude Code가 머신에 자리를 잡는 법
- [동작 방식](/ko/concepts/how-it-works/) — 나머지 문서가 쓰는 용어
- [카드](/ko/workflow/cards/) — 카드 상태와 전체 흐름
