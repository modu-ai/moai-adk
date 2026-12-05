---
title: 문제 진단
description: 설정 검사부터 관찰 기록까지, MoAI 설정의 문제를 진단하는 읽기 전용 명령어를 모은 페이지입니다.
sidebar:
  order: 1
source_blob: "7ea786406d00b50004aebba5c777ffc12ce6b834"
---

워크플로의 한 단계가 오동작할 때 첫 질문은 문제가 어느 층에서 생겼는지입니다. MoAI는 자기가 스스로 설치하지 않은 Claude Code 설정을 읽고, 이 페이지의 진단 명령어는 **읽기 전용**입니다(들여다보고 보고하며, 아무것도 쓰지 않습니다). 그래서 진단이 무엇을 나쁘게 만들 수는 없습니다. 예외는 같은 문제가 반복될 때의 `improve-apply`와 `improve-revert` 둘입니다. 교훈을 쓰는 이 명령어들은 게이트와 한도 아래에서만 씁니다. 명령어는 층별로 나뉩니다. 설정 검사(`doctor`, `claude-doctor`)는 호스트를 보고, `check-tree`는 프로젝트가 추적하는 폴더를 보고, `identity`, `baseline-inventory`, `snapshot-describe`는 지금 어디에 있는지 무엇이 바뀌었는지를 말해 주고, `improve-*` 가족은 프로젝트가 이미 관찰한 문제를 교훈으로 바꿉니다.

![문제가 생길 수 있는 네 층과 각 층을 읽는 명령어, 1에서 4로 좁히는 순서](../../../../assets/a-diagnose-layers.png)

*네 층과, 문제를 좁혀 가는 1에서 4의 순서.*

## MoAI가 이상하게 동작할 때

원인이 어느 층에 있는지 모를 때는 다음 순서로 좁혀 보세요. `moai doctor`부터 시작합니다:

1. `moai doctor`: 설정의 MoAI 층은 건전한가?
2. `moai claude-doctor`: Claude Code는 실제로 여러분의 지침 파일을 읽는가?
3. `moai check-tree`: 추적되는 MoAI 폴더 자체에 잘못된 것이 있는가?
4. `moai identity`: 이 폴더는 정말 어느 클론이고 어느 워크트리인가?

| 명령어 | 답을 얻으려고 돌리는 것 |
| --- | --- |
| `doctor` | 이 Claude Code 설정의 MoAI 층은 건전한가? |
| `claude-doctor` | 여기서 시작한 세션은 여러분의 AGENTS.md를 읽는가? |
| `check-tree` | 추적되는 MoAI 폴더가 있어서는 안 되는 것을 실고 있는가? |
| `identity` | 이 경로가 어디에 속하는지: 어느 클론, 어느 워크트리, 어느 상태 루트? |
| `baseline-inventory` | 이 체크아웃의 베이스라인 사실은 무엇인가, 타입이 정해진 JSON으로? |
| `snapshot-describe` | 이 프로젝트의 HEAD와 추적 변경은 지금 무엇인가? |
| `improve-signals` | 이 프로젝트가 실제로 관찰한 문제는 무엇인가, 세어진 클래스로? |
| `improve-note` | 관찰한 문제 하나를 더 기록하는 방법은? |
| `improve-plan` | 교훈 항목이 프로젝트 스킬이나 에이전트 파일에서 무엇을 바꾸는가? |
| `improve-eval` | 기록된 실행이 프로젝트의 평가 케이스를 통과하는가? |
| `improve-apply` | 저장해 둔 교훈 계획을 게이트와 한도 아래에서 적용하는 방법은? |
| `improve-revert` | 적용된 교훈 라운드 하나를 리시트로 되돌리는 방법은? |

## Claude Code 설정이 의심스러울 때

`moai doctor`는 Claude Code 설정의 **moai 층**을 진단합니다. moai 층은 MoAI가 설치하고 관리하는 부분으로, Claude Code 자신과는 다른 부분입니다. Claude 설정 폴더와, MoAI가 쓰는 기능에 대한 Claude Code 버전, 로그인 근원과 그것을 이기는 API 키, 설정 파일 안의 관리 락과 인바운드 메시지 값, 호스트의 능력을 검사합니다. 스스로 검사할 수 없는 것은 Claude Code 검사로 이름 대고 대신 돌리라고 말합니다. 변수 이름과 상태만 출력하고 비밀 값은 절대 출력하지 않습니다. 옵션이 둘 있습니다. `--auth-status`는 `claude auth status`를 한 번 더 실행하고, `--table`은 능력 표 전체(호스트와 기능마다 문서 줄과 함께)를 출력합니다.

`moai claude-doctor <PROJECT>`는 더 좁은 질문 하나에 답합니다. 그 프로젝트에서 시작한 세션이 여러분의 `AGENTS.md`를 읽는가. 호스트가 어디선가 몰래 골라 올릴 수 있는 지침 파일입니다. "AGENTS.md를 고쳤는데 아무것도 안 바뀌었다"의 검사가 바로 이것입니다.

## `.moai/` 폴더를 커밋하기 전

`moai check-tree <PROJECT>`는 추적되는 MoAI 폴더가 실은 것에 대해 경고합니다. 프로젝트의 `.moai/`와 `.moai-cli/` 폴더 아래에서 git이 추적하는 파일을 읽습니다(현재 세대와 이전 세대의 상태 폴더입니다. [파일과 폴더](/ko/reference/files/) 참고). 그리고 다섯 가지에 경고합니다. 1 MiB를 넘는 파일, `/Users/<name>` 같은 개인 경로를 실은 텍스트, 세션 UUID, 자격 증명처럼 이름 지어진 파일, 무작위 대신 사람이 골라 넣은 프로젝트 id. 경로와 개수나 크기는 이름 대지만, 일치한 텍스트는 절대 이름 대지 않으며, 언제나 답합니다. 게이트가 아니라 경고 단계입니다. 카드를 임포트하거나 상태를 이곳저곳 복사한 뒤에, 그 폴더들에서 무엇이든 커밋하기 전에 돌리세요.

## 어느 체크아웃이 바뀌었는지 모를 때

이 폴더가 어느 클론·워크트리인지, 무엇이 바뀌었는지는 `moai identity`, `moai baseline-inventory`, `moai snapshot-describe`가 답합니다. 각각 표준 출력으로 타입이 정해진 JSON을 출력하고 아무것도 쓰지 않습니다:

- `moai identity <PATH>`는 경로가 클론 안에서 어디에 속하는지 보여 줍니다. 어느 클론이나 워크트리에 속하는지, 그와 함께 오는 상태 루트들이 무엇인지. "이것이 기본 체크아웃인가, 카드 워크트리인가?"의 답입니다.
- `moai baseline-inventory <PROJECT>`는 체크아웃의 베이스라인 사실(비교가 출발하는 기록된 상태)을 나열합니다. `--go-baseline-commit`과 함께면 Go 세대 베이스라인 커밋의 `.claude` 트리도 비교합니다(`ls-tree`로만 읽습니다).
- `moai snapshot-describe <PROJECT>`는 프로젝트의 HEAD 커밋과 추적 변경의 다이제스트를 기술합니다. "내 아래에서 무엇이 바뀌었나"의 짧은 답입니다.

## 같은 문제가 반복될 때

`improve-*` 가족은 프로젝트가 이미 관찰한 문제를 읽어 프로젝트 자신의 스킬과 에이전트 파일의 교훈으로 바꿉니다. 관찰된 사실만 읽습니다. 에이전트 자신의 주장도, 다른 도구의 기억도 절대 아닙니다.

`moai improve-signals <PROJECT>`는 프로젝트의 관찰된 문제를 세어진 **클래스**(한 종류의 문제를 함께 세어 둔 것)로 읽습니다. 카드 레저의 감사 FAIL 노트와 `LANE-BLOCKED … kind=<kind>` 노트, `flaky: <test>` 제목의 카드와 그 재발 노트, 프로젝트 `improve/notes.jsonl`의 줄들입니다. 각 사실은 신호이고, 한 문제의 신호들이 개수와 처음과 마지막 시각, 최대 다섯 예를 실은 클래스가 됩니다. 한 번 본 클래스는 `observed_once`, 두 번 이상이면 `candidate`입니다. 아무것도 쓰지 않고 아무것도 제안하지 않습니다.

`moai improve-note --kind <KIND> --key <KEY> --text <TEXT>`는 관찰된 문제 하나를 그 노트 파일에 덧붙이고, 없으면 만듭니다. kind는 `correction`, `failure`, `false_claim` 중 하나이고, key는 노트가 다루는 주제나 명령어이며, 비밀 모양의 단어는 `[redacted]`로 쓰입니다. 경로 중에 링크나 평범한 파일이 아닌 것이 있으면 따라가지 않고 거부합니다.

`moai improve-plan --target <TARGET> <PROJECT>`는 프로젝트 스킬이나 에이전트 파일 하나(프로젝트의 생성 매니페스트가 소유한 파일입니다. [프로젝트 설정](/ko/workflow/project-setup/) 참고)의 교훈을 계획합니다. 교훈 항목 한 개에서 세 개가 그 파일에 무엇을 할지 보여 줍니다. 오래된 sha-256과 새 sha-256, 항목 줄들, apply 단계가 묶일 `plan_digest`. 게이트를 실패하는 제안(이 파일에 허용되지 않음, 테스트를 약화시킴, 생성된 베이스라인에서 흘러나옴, 비밀 모양, 예산 초과)은 실패 이유를 모두 실어 거부되고, 아무것도 쓰지 않습니다.

`moai improve-eval`은 기록된 실행을 프로젝트의 평가 케이스와 비교해 판정합니다. `--results` 없이는 케이스를 sha-256 값과 `eval_digest`와 함께 나열하고, `--results`와 그 다이제스트와 함께면 각 케이스의 기록된 이전과 이후 실행을 검사해 판정 하나를 출력합니다. `accept`, `reject`, `needs_human`, `blocked`. 아무것도 실행하지 않고 아무것도 쓰지 않습니다.

`moai improve-apply`는 저장해 둔 improve-plan 답(1개에서 3개)을 표준 입력으로 받아 그 라운드를 적용합니다. `--plan-digest`가 첫 계획의 다이제스트와 일치해야 하고, 대상 파일이 계획이 읽은 그 바이트여야 하며(다르면 `stale_plan`이나 `conflict`), 계획의 게이트와 한도(하루 한 라운드, 라운드당 제안 3개, 제안당 항목 3개와 20줄, 한 대상은 7일에 한 번)를 다시 통과해야 합니다. 성공하면 이전 바이트를 실은 리시트를 남기고, 거부는 아무것도 쓰지 않습니다. `moai improve-revert --receipt <id>`는 그 리시트로 적용 하나를 정확히 되돌립니다. 적용 뒤에 사람이 고친 파일은 그대로 두고 이름을 댑니다.

## 다음으로 볼 곳

[파일과 폴더](/ko/reference/files/)는 이 명령어들이 읽는 상태 폴더의 배치이고, [검사](/ko/workflow/verify/)는 문제를 찾은 뒤 변경을 검증하는 방법이며, [명령어](/ko/reference/commands/)는 그룹별 전체 명령어를 나열합니다. `worktree-report`와 `install-inspect`도 그 안에 있습니다. 갱신이 중단된 뒤의 복구는 [업데이트와 복구](/ko/setup/update/)가, 카드 리스의 갱신과 재개는 [카드](/ko/workflow/cards/)가 다룹니다.
