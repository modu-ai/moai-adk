---
title: 세션
description: moai cc와 moai glm으로 세션을 시작하고 이름을 붙이는 방법, 런처 기본값, 사용 한도.
sidebar:
  order: 1
source_blob: "685f9ca36198027198e044752618c28e44f40b7b"
---

MoAI는 워크플로를 **세션**(프로젝트 폴더에서 작업하는 Claude Code 대화 하나) 안에서 실행합니다. 세션을 시작하는 런처 명령어는 둘입니다. `moai cc`는 Claude Code에서 세션을 시작하고, `moai glm`은 z.ai GLM에서 시작합니다(같은 Claude Code를 GLM에 연결한 것). GLM에는 환경 변수나 키 파일에 프로바이더 키가 필요합니다([키와 모델](/ko/setup/keys-and-models/) 참고). 이 페이지는 실행 옵션, 세션이 역할을 맡는 두 가지 방법, 세션 이름, 사용 한도 확인 방법을 설명합니다.

## 역할을 맡는 두 가지 방법

```mermaid
flowchart TB
    plain["moai cc 또는 moai glm<br/>역할 없는 일반 세션"] --> inside["그 안에서 /moai leader<br/>또는 /moai agent 입력"]
    inside --> role["역할이 정해짐.<br/>작업은 메시지로 도착"]
    launch["실행할 때 역할 지정:<br/>moai cc -l, moai cc -a,<br/>moai glm -l, moai glm -a"] --> role
```

세션은 **역할 없이** 시작합니다. **역할**은 **리더**(감독하고, 중계하고, 랜딩하는 조율 창) 또는 **레인**(자기 워크트리에서 카드 한 장을 수행하는 세션)입니다. 한 변경의 작성자, 리뷰어, 랜딩 담당은 서로 다른 세 세션입니다. 역할은 두 가지 방법 중 하나로 맡습니다.

- **일반 세션 안에서.** `/moai leader` 또는 `/moai agent`를 메시지로 입력합니다. 이 명령어는 모드만 설정하고 지시 텍스트를 받지 않습니다. 작업 자체는 그 뒤에 세션 간 메시지로 도착합니다([리더와 레인 세션](/ko/workflow/team/) 참고).
- **실행할 때.** `moai cc -l`(또는 `moai glm -l`)은 조율 창을 시작하고, `moai cc -a`(또는 `moai glm -a`)는 레인을 시작합니다. 역할 실행은 세션에 이름을 붙이고, `--permissions`를 주지 않으면 권한 우회(`--dangerously-skip-permissions`)로 시작하며, 호스트에 첫 입력을 건넵니다. `-l`에는 `/moai leader`, `-a`에는 `/moai agent`입니다.

일반 실행은 첫 프롬프트 인자를 추가로 받지만, 지금은 이를 받는 호스트가 없습니다(Claude 호스트는 인자가 전달되지 않았다는 안내를 받습니다). 역할 실행은 호스트에 첫 입력을 직접 건네므로 둘을 함께 쓸 수 없습니다.

## 런처 기본값

저장된 값이 없고 `--model`과 `--effort`도 주지 않았을 때입니다.

| 실행 | 모델 | Effort |
| --- | --- | --- |
| `cc` 또는 `glm`, 일반 실행 또는 `-l` | `opus` | `medium` |
| `cc`에 `-a` | `claude-sonnet-5-5` | `high` |
| `glm`에 `-a` | `glm-5.3-flash` | `max` |

GLM에서 별칭 `opus`는 `glm-5.4[1m]`을 가리킵니다. 그래서 `moai glm -l`은 `--model opus --effort medium`을 넘겨 그 GLM 모델을 effort `medium`으로 실행합니다. z.ai는 처리하면서 `medium`을 `high`로 바꿉니다(z.ai 자체 문서 기준, 2026-11-30에 확인). 실제로 더 가벼운 실행을 원하면 `--effort low`를 넘기세요. 명시한 `--model`이나 `--effort`가 기본값보다 우선하고, `moai update`가 저장한 선택도 우선합니다. 플래그나 저장된 선택은 언제나 기본값을 이깁니다.

기본값은 런처 안에 있으므로 따로 설정할 것이 없습니다. 아무것도 시작하지 않고 실행이 돌릴 명령어를 보려면 다음을 실행합니다.

```sh
moai cc -a --dry-run
```

`--dry-run`(별칭 `--print-command`)은 호스트를 시작하는 대신 조립된 명령어를 JSON으로 출력합니다.

## 그 밖의 실행 옵션

- `--name <NAME>`: 세션 이름입니다. 기본은 없습니다. `-l`은 세션 이름을 `leader-<project name>`으로 정하고, `-a`는 비어 있는 `agent-<english name>` 이름 중 무작위로 하나를 가져갑니다. 역할 플래그와 함께 명시한 `--name`은 그 이름을 대체하며, 같은 방식으로 이 머신에서 보유됩니다.
- `--permissions`: 권한 프롬프트를 유지합니다. 권한 플래그를 전혀 넘기지 않으므로 호스트는 자기 설정이 고른 모드로 시작합니다. 이 옵션이 없으면 실행은 호스트의 모드로 시작합니다. `cc`는 auto 모드(`--permission-mode auto`), `glm`은 우회입니다. 사용자 설정 `launcher.role_access`가 모든 실행에 `auto`, `full`, `prompt` 중 하나를 정합니다.
- `--advisor [<MODEL>]`: Claude 호스트에서 **어드바이저**(세션이 어려운 추론을 위해 부를 수 있는 두 번째 모델)를 붙입니다. `fable`, `opus`, `sonnet` 또는 전체 `claude-*` id이며, 모델을 생략하면 `opus`입니다. 기본은 없고(`-a`와 함께일 때도 마찬가지), 사용자 설정 `launcher.advisor`로 켤 수 있습니다. 사용 크레딧에 청구될 수 있습니다. `--no-advisor`는 설정이 켜져 있어도 어드바이저를 넘기지 않습니다.
- `-r`, `--resume [<id>]`: id나 이름으로 세션을 이어 갑니다. 값을 빼면 Claude Code가 세션 고르기 화면을 엽니다. `-c`, `--continue`: 현재 폴더의 가장 최근 대화를 이어 갑니다. 둘을 함께 주면 거절합니다. `moai glm -a -r agent-ruth`는 `agent-ruth` 레인의 대화를 이어 갑니다. 레인을 이으려면 레인 이름이 필요해서, 레인 이름이 아닌 값(세션 id)과 값 없는 `-r`, `-c`는 `moai glm -a -r <값> --name agent-<이름>`으로 다시 치라는 안내와 함께 거절합니다. 리더는 `moai cc -l -r <id>`로 이어 가고 이름은 `leader-<프로젝트 이름>` 그대로입니다. 다른 세션이 그 이름을 쥐고 있으면 실행을 거절하고 이유를 알려 줍니다.
- 이어 간 세션에는 `/moai agent`나 `/moai leader` 첫 입력을 다시 보내지 않습니다. 대화가 이미 역할을 담고 있기 때문입니다. `-a`나 `-l`과 함께 쓰면 권한 모드, 모델, effort, 어드바이저, 키 helper를 새 실행과 같게 고릅니다. 역할 플래그 없이 `-r`이나 `-c`만 주면 호스트 자신의 권한 모드로 시작하고 bypass를 주지 않습니다. `--dry-run`은 재개 플래그가 든 명령줄을 JSON `argv`로 보여 줍니다.

## 세션 이름과 레지스트리

이름은 머신 전체에서 보유됩니다. HOME 수준의 락 덕분에, 모든 프로젝트를 통틀어 이 머신의 다른 어떤 세션도 쓰지 않는 이름이 보장됩니다. `-l` 또는 `-a` 세션을 시작하면 그 이름을 가져가고, 일반 `--name` 세션도 같은 방식으로 이름을 보유합니다. 리더는 `leader-<project>`(예: `leader-myproject`), 레인은 `agent-<name>`으로 이름이 붙습니다. 락 뒤에 있는 명령어는 다음과 같습니다.

- `moai session-register --names`: 읽기 전용입니다. 런처가 쓰는 프로젝트 이름, 이 프로젝트의 리더 세션 이름, 에이전트 이름 접두사를 출력합니다(예: `leader-myproject`와 `agent-`).
- `moai session-register --name agent-<name> .`: 이 세션을 레인 이름으로 클론의 레지스트리(어느 세션이 어느 이름을 보유하는지 클론별로 적은 기록)에 등록합니다. 살아 있는 다른 세션이 보유한 이름은 거부됩니다. 항목에는 기본 네 시간의 리스가 붙으며, 카드를 가져갈 때와 깨어날 때마다 갱신하고(첫 응답의 `--instance` 사용), 레인이 끝나면 `--release`로 이름을 반납합니다. `--mode leader|agent`는 상태 줄 태그에 쓸 세션 모드를 기록하며, 갱신할 때마다 다시 넘깁니다.
- `moai session-register --show --name agent-<name> .`: 현재 보유자, 리스 종료 시각, 호스트 세션을 출력하거나 `free`를 출력합니다. `--list`는 레지스트리의 모든 항목을 나열합니다.
- `moai session-register --lane-check <name>`: 읽기 전용입니다. 목록에 있는 세션 이름이 이 클론의 레인인지 알려 줍니다. 리더는 레인에 메시지를 보내기 전에 이 명령어를 실행합니다.
- `moai session-current`: 이 세션 자신의 id(환경에 있는 호스트 세션 id)를 출력하고, 없으면 `null`을 출력합니다. 파일을 읽거나 쓰지 않습니다.

`moai session`은 호환성을 위해 남겨 둔 레거시 런처입니다. `cc`와 `glm`을 쓰세요. Claude만 실행하고, `--name`이 필요하며, `--role leader|agent`(기본 `agent`)와 같은 모델, effort, 어드바이저 플래그를 받습니다.

## 사용 한도

`moai usage-limit <HOME>`은 사용 한도에 얼마나 가까운지 보고합니다. Claude Code 상태 줄이 캐시에 보관하는 사용 기록을 읽으며(명령어의 `TMPDIR`이 상태 줄의 `TMPDIR`과 같을 때만 동작합니다), `ok`, `near`(사용 창 하나가 90% 이상), `reached`, `unknown` 중 하나로 답하고, `near`와 `reached`에는 `renew_until`(리셋 시각에 15분을 더한 값)을 함께 줍니다. 아무것도 쓰지 않습니다.

```sh
moai usage-limit ~
```

GLM 사용 한도 때문에 멈춘 레인은 `moai lane-limit-resume`이 보고합니다([리더와 레인 세션](/ko/workflow/team/) 참고).

## 다음으로 갈 곳

[첫 실행](/ko/start/first-run/)은 첫 세션의 순서이고, [리더와 레인 세션](/ko/workflow/team/)은 두 역할이 매일 하는 일이며, [키와 모델](/ko/setup/keys-and-models/)은 GLM 키를 얻는 곳입니다.
