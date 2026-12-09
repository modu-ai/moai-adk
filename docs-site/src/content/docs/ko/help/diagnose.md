---
title: 문제 진단
description: 설정 검사, 추적 폴더 경고, 클론 정체, 문제가 가르쳐 주는 교훈으로 MoAI 설정의 문제를 찾습니다.
sidebar:
  order: 1
source_blob: "2f1f02f09239c1df9dd790d99b7415ef2ebae39c"
---

워크플로의 한 단계가 이상하게 동작할 때 첫 질문은 문제가 어느 층에 있는지입니다. MoAI는 자기가 설치하지 않은 Claude Code 설정을 읽습니다. 이 페이지의 명령어는 층별로 나뉩니다. 설정 검사(`doctor`, `claude-doctor`)는 호스트를 보고, `check-tree`는 프로젝트가 추적하는 폴더를 보고, `identity`, `baseline-inventory`, `snapshot-describe`는 지금 어디에 있는지와 무엇이 바뀌었는지를 알려 주며, `improve-*` 계열은 프로젝트가 이미 관찰한 문제를 교훈으로 바꿉니다.

이 명령어 대부분은 들여다보고 보고만 하므로, 진단이 상황을 더 나쁘게 만들 수 없습니다. 파일을 쓰는 명령어는 셋이고, 모두 게이트를 통과해야만 씁니다. `improve-note`는 노트 파일에 한 줄을 덧붙이고, `improve-apply`와 `improve-revert`는 프로젝트의 스킬이나 에이전트 파일을 바꾸거나 되돌립니다.

![문제가 생길 수 있는 네 층과 각 층을 읽는 명령어, 1에서 4로 좁히는 순서](../../../../assets/a-diagnose-layers.png)

*네 층과, 문제를 좁혀 가는 순서.*

## 무언가 고장 났을 때

다음 순서로 실행하세요. 각 단계가 문제가 있는 층을 좁힙니다.

1. `moai doctor`: 설정의 MoAI 층은 건전한가?
2. `moai claude-doctor`: Claude Code는 실제로 여러분의 지침 파일을 읽는가?
3. `moai check-tree`: 추적되는 MoAI 폴더 자체에 잘못된 것이 있는가?
4. `moai identity`: 이 폴더는 정말 어느 클론이고 어느 워크트리인가?

| 명령어 | 답을 얻으려고 실행하는 것 |
| --- | --- |
| `doctor` | 이 Claude Code 설정의 MoAI 층은 건전한가? |
| `claude-doctor` | 여기서 시작한 세션은 여러분의 AGENTS.md를 읽는가? |
| `check-tree` | 추적되는 MoAI 폴더에 있어서는 안 되는 것이 들어 있는가? |
| `identity` | 이 경로는 어디에 속하는가? 어느 클론, 어느 워크트리, 어느 상태 루트인가? |
| `baseline-inventory` | 이 체크아웃의 베이스라인 사실은 무엇인가? (타입이 정해진 JSON) |
| `snapshot-describe` | 이 프로젝트의 HEAD와 추적 변경은 지금 무엇인가? |
| `improve-signals` | 이 프로젝트가 실제로 관찰한 문제는 무엇인가? (개수를 센 클래스) |
| `improve-note` | 관찰한 문제 하나를 더 기록하려면 어떻게 하는가? |
| `improve-plan` | 교훈 항목은 프로젝트 스킬이나 에이전트 파일에서 무엇을 바꾸는가? |
| `improve-eval` | 기록된 실행이 프로젝트의 평가 케이스를 통과하는가? |
| `improve-apply` | 저장해 둔 교훈 plan은 게이트와 한도 아래에서 어떻게 적용하는가? |
| `improve-revert` | 적용된 교훈 라운드 하나는 receipt로 어떻게 되돌리는가? |

## 설정 검사

`moai doctor`는 Claude Code 설정의 **moai 층**을 진단합니다. moai 층은 MoAI가 설치하고 관리하는 부분이며, Claude Code 자신과는 다릅니다. Claude 설정 폴더, MoAI가 쓰는 기능에 대한 Claude Code 버전, 로그인 출처와 그것을 덮어쓰는 API 키, 설정 파일의 관리 락과 인바운드 메시지 값, 호스트의 능력을 검사합니다. 스스로 검사할 수 없는 것은 대신 실행해야 할 Claude Code 검사의 이름을 알려 줍니다. 변수 이름과 상태만 출력하고 비밀 값은 절대 출력하지 않습니다. 옵션이 둘 있습니다. `--auth-status`는 `claude auth status`를 한 번 더 실행하고, `--table`은 호스트와 기능마다 문서 줄이 붙은 능력 표 전체를 출력합니다.

`moai claude-doctor <PROJECT>`는 더 좁은 질문 하나에 답합니다. 그 프로젝트에서 시작한 세션이 여러분의 `AGENTS.md`를 읽는가 하는 것입니다. 호스트가 알리지 않고 다른 곳에서 골라 올 수 있는 지침 파일입니다. "AGENTS.md를 고쳤는데 아무것도 안 바뀌었다"를 확인하는 검사입니다.

## 추적되는 폴더

`moai check-tree <PROJECT>`는 추적되는 MoAI 폴더에 든 것에 대해 경고합니다. 프로젝트의 `.moai/` 폴더 아래에서 git이 추적하는 파일을 읽고, 프로젝트에 이전 폴더인 `.moai-cli/`가 아직 있으면 그 아래도 읽습니다([파일과 폴더](/ko/reference/files/) 참고). 다섯 가지에 경고합니다. 1 MiB를 넘는 파일, `/Users/<name>`이나 `/home/<name>` 같은 개인 경로가 든 텍스트, 세션 UUID, 이름이 자격 증명처럼 보이는 파일, 무작위 id 대신 사람이 고른 프로젝트 id입니다. 경로와 개수, 크기는 알려 주지만 일치한 텍스트는 절대 알려 주지 않습니다. 언제나 답을 냅니다. 게이트가 아니라 경고 단계입니다. 카드를 임포트하거나 상태를 복사한 뒤, 그 폴더의 무엇이든 커밋하기 전에 실행하세요.

## 지금 어디에 있는가

세 명령어가 "이 체크아웃은 무엇이고 무엇이 바뀌었는가"에 답합니다. 각각 표준 출력으로 타입이 정해진 JSON을 출력하고 아무것도 쓰지 않습니다.

- `moai identity <PATH>`는 경로가 클론 안에서 어디에 속하는지 보여 줍니다. 어느 클론이나 워크트리에 속하는지, 그 클론이 함께 쓰는 상태 루트가 무엇인지입니다. "이것이 기본 체크아웃인가, 카드 워크트리인가?"에 답합니다.
- `moai baseline-inventory <PROJECT>`는 체크아웃의 베이스라인 사실, 곧 비교가 출발하는 기록된 상태를 나열합니다. `--go-baseline-commit`을 함께 주면 Go 세대 베이스라인 커밋의 `.claude` 트리도 비교합니다(`ls-tree`로만 읽습니다).
- `moai snapshot-describe <PROJECT>`는 프로젝트의 HEAD 커밋과 추적 변경의 다이제스트를 설명합니다. "내 아래에서 무엇이 바뀌었나"에 대한 짧은 답입니다.

## 문제를 교훈으로

`improve-*` 계열은 프로젝트가 이미 관찰한 문제를 읽어서, 프로젝트 자신의 스킬과 에이전트 파일에 쓸 교훈으로 바꿉니다. 관찰된 사실만 읽습니다. 에이전트 자신의 주장(READY, DONE, CANDIDATE, MERGE-READY 노트)도, 다른 도구의 기억도 읽지 않습니다.

`moai improve-signals <PROJECT>`는 프로젝트의 관찰된 문제를 개수를 센 **클래스**(한 종류의 문제를 묶어서 센 것)로 읽습니다. 읽는 사실은 카드 장부의 리뷰 FAIL 노트와 `LANE-BLOCKED … kind=<kind>` 노트, `flaky: <test>`라는 제목의 카드와 그 재발 노트, 프로젝트의 `improve/notes.jsonl` 줄입니다. 각 사실은 신호이고, 한 문제의 신호가 모여 개수, 처음과 마지막 시각, 최대 다섯 개의 예를 가진 클래스가 됩니다. 한 번 본 클래스는 `observed_once`, 두 번 이상 본 클래스는 `candidate`입니다. 아무것도 쓰지 않고 아무것도 제안하지 않습니다. 카드 장부나 노트 파일이 없는 프로젝트는 각각 `absent`로 보고합니다.

`moai improve-note --kind <KIND> --key <KEY> --text <TEXT>`는 관찰된 문제 하나를 그 노트 파일에 덧붙이고, 폴더와 파일이 없으면 만듭니다. kind는 `correction`, `failure`, `false_claim` 중 하나입니다. key는 노트가 다루는 주제나 명령어로 80자 이하이고, text는 200자 이하입니다. 비밀 정보처럼 보이는 단어는 `[redacted]`로 바꿔 씁니다. 경로 중에 링크나 일반 파일이 아닌 것이 있으면 따라가지 않고 거부합니다.

`moai improve-plan --target <TARGET> <PROJECT>`는 프로젝트 스킬이나 에이전트 파일 하나(프로젝트의 생성 매니페스트가 소유한 파일입니다. [프로젝트 설정](/ko/workflow/project-setup/) 참고)에 쓸 교훈을 계획합니다. 교훈 항목 한 개에서 세 개가 그 파일에 무엇을 할지 보여 줍니다. 이전과 새 sha-256, 항목 줄, 파일이 아직 생성된 베이스라인과 같은지, apply 단계가 묶일 `plan_digest`입니다. 게이트(`not_allowed`, `test_weakening`, `items`, `drift`, `secret`, `front_matter`, `budget`)를 통과하지 못하는 제안은 실패한 이유를 모두 적어 거부하고, 아무것도 쓰지 않습니다.

`moai improve-eval`은 기록된 실행을 프로젝트의 평가 케이스와 비교해 판정합니다. `--results` 없이는 케이스를 sha-256 값과 `eval_digest`와 함께 나열합니다. `--results`와 그 다이제스트를 함께 주면 각 케이스의 기록된 이전과 이후 실행을 검사해 판정 하나(`accept`, `reject`, `needs_human`, `blocked`)를 출력합니다. 아무것도 실행하지 않고 아무것도 쓰지 않습니다.

`moai improve-apply`는 저장해 둔 `improve-plan` 답 한 개에서 세 개를 표준 입력으로 읽어 여러분이 고른 라운드를 적용합니다. `--plan-digest`가 첫 plan과 일치해야 합니다. 모든 대상은 plan이 읽은 바이트 그대로여야 하고(달라졌으면 `stale_plan`이나 `conflict`로 답합니다), plan의 게이트와 한도를 다시 검사합니다. 한도는 하루에 한 라운드, 라운드당 제안 세 개, 제안당 항목 세 개와 추가 스무 줄, 대상 하나는 7일에 한 번 바꾸는 것입니다. 성공하면 이전 바이트를 담은 receipt를 남기고, 거부는 아무것도 쓰지 않습니다. `moai improve-revert --receipt <ID>`는 그 receipt로 적용된 라운드 하나를 되돌립니다. 적용 뒤에 사람이 고친 파일은 건너뛰고 이름을 알려 줍니다.

## 다음으로 볼 곳

[파일과 폴더](/ko/reference/files/)는 이 명령어들이 읽는 상태 폴더의 배치를, [검사](/ko/workflow/verify/)는 문제를 찾은 뒤 변경을 검증하는 방법을, [명령어](/ko/reference/commands/)는 그룹별 전체 명령어를 안내합니다. `worktree-report`와 `install-inspect`도 명령어 페이지에 있습니다.
