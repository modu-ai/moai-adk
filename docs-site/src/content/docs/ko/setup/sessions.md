---
title: 세션
description: moai cc와 moai glm으로 세션을 시작하고 이름을 붙이고, 런처 기본값과 사용 한도.
sidebar:
  order: 1
source_blob: "7b4f86bde20fa8363bfb8d84abb9961e4a1247ca"
---

MoAI는 워크플로를 **세션**(여러분의 프로젝트 폴더에서 작업하는 Claude Code 대화 하나) 안에서 돌립니다. 런처 명령어가 둘 있습니다. `moai cc`는 Claude Code에서 세션을 시작하고, `moai glm`은 z.ai GLM 위에서 — 같은 Claude Code를 GLM에 가리켜 — 시작합니다. GLM은 환경이나 키 파일에 프로바이더 키가 필요합니다([키와 모델](/ko/setup/keys-and-models/) 참고). 이 페이지는 실행 옵션, 세션이 역할을 취하는 두 가지 방법, 세션 이름, 사용 한도 확인법을 다룹니다.

## 역할에 이르는 두 길

```mermaid
flowchart TB
    plain["moai cc 또는 moai glm<br/>역할 없는 평범한 세션"] --> inside["그 안에서 /moai leader 또는<br/>/moai agent를 입력"]
    inside --> role["역할이 설정됨.<br/>작업은 메시지로 도착"]
    launch["실행 때 역할:<br/>moai cc -l, moai cc -a,<br/>moai glm -l, moai glm -a"] --> role
```

세션은 **역할 없이** 시작합니다. **역할** — **리더**(감독하고 랜딩하는 조율 창)나 **레인**(카드 한 장을 수행하는 세션) — 는 두 가지 방법 중 하나로 들어갑니다:

- **평범한 세션 안에서.** `/moai leader`나 `/moai agent`를 메시지로 입력합니다. 이 명령어들은 모드를 설정할 뿐 지시 텍스트를 받지 않습니다. 작업 자체는 그 뒤에 세션 간 메시지로 도착합니다([리더와 레인 세션](/ko/workflow/team/) 참고).
- **실행 때.** `moai cc -l`(또는 `moai glm -l`)은 조율 창을 시작하고, `moai cc -a`(또는 `moai glm -a`)는 레인을 시작합니다. 역할 실행은 세션에 이름을 붙이고, `--permissions`가 주어지지 않으면 권한 우회(`--dangerously-skip-permissions`)로 시작하며, 호스트에 첫 입력을 건네줍니다. `-l`에는 `/moai leader`, `-a`에는 `/moai agent`입니다.

평범한 실행은 첫 프롬프트 인자를 추가로 받아들이지만, 오늘 그것을 받는 호스트는 없습니다(Claude 호스트는 넘겨지지 않았다는 말을 듣습니다). 역할 실행은 호스트에 첫 입력을 직접 건네주므로 둘을 겹쳐 쓸 수는 없습니다.

## 런처 기본값

아무것도 저장되지 않았고 `--model`도 `--effort`도 주어지지 않았을 때:

| 실행 | 모델 | Effort |
| --- | --- | --- |
| `cc` 또는 `glm`, 평범하거나 `-l`과 함께 | `opus` | `medium` |
| `cc`에 `-a` | `claude-sonnet-5-5` | `high` |
| `glm`에 `-a` | `glm-5.3-flash` | `max` |

GLM에서 별명 `opus`는 `glm-5.4[1m]`을 대신합니다. 그래서 `moai glm -l`은 `--model opus --effort medium`을 넘겨 그 GLM 모델을 effort `medium`으로 돌립니다 — z.ai가 처리하면서 `medium`을 `high`로 바꿉니다(z.ai 자신의 문서 기준, 2026-11-30 읽음). 실제로 더 가벼운 실행을 원하면 `--effort low`를 넘기세요. 명시적인 `--model`이나 `--effort`가 기본값을 이기고, `moai update`가 저장한 선택 역시 이깁니다. 플래그나 저장된 선택은 언제나 기본값을 이깁니다.

기본값은 런처 안에 있습니다. 설정할 것이 없습니다. 아무것도 시작하지 않고 실행이 돌릴 명령어를 보려면:

```sh
moai cc -a --dry-run
```

`--dry-run`(별명 `--print-command`)은 호스트를 시작하는 대신 조립된 명령어를 JSON으로 출력합니다.

## 그 밖의 실행 옵션

- `--name <NAME>` — 세션 이름. 기본은 없습니다. `-l`은 세션을 `leader-<project name>`으로 이름 짓고, `-a`는 빈 `agent-<english name>` 이름들 가운데 하나를 골라 가져갑니다. 역할 플래그와 함께 주어진 명시적인 `--name`은 그 이름들을 대체하고 같은 방식으로 이 머신에 유지됩니다.
- `--permissions` — 권한 프롬프트를 유지합니다. 어떤 권한 플래그도 넘기지 않으므로 호스트가 자기 설정이 고른 모드로 시작합니다. 이것이 없으면 실행은 호스트의 모드로 시작합니다. `cc`는 auto 모드(`--permission-mode auto`), `glm`은 우회입니다. 사용자 설정 `launcher.role_access`가 모든 실행에 `auto`, `full`, `prompt`를 정합니다.
- `--advisor [<MODEL>]` — Claude 호스트에서 **어드바이저**(어려운 추론을 위해 세션이 부를 수 있는 두 번째 모델)를 붙입니다. `fable`, `opus`, `sonnet` 또는 온전한 `claude-*` id이고, 모델을 생략하면 `opus`입니다. 기본은 없습니다 — `-a`와 함께일 때도 — 그리고 사용자 설정 `launcher.advisor`가 켤 수 있습니다. 사용 크레딧에 청구될 수 있습니다. `--no-advisor`는 설정이 켜더라도 어드바이저를 넘기지 않습니다.

## 세션 이름과 레지스트리

이름은 머신 단위로 유지됩니다. HOME 수준 락이, 프로젝트를 통틀어, 이 머신의 어떤 세션도 쥐지 않은 이름을 보장합니다. `-l`이나 `-a` 세션을 시작하면 이름을 가져가고, 평범한 `--name` 세션도 같은 방식으로 이름을 유지합니다. 락 뒤의 명령어들:

- `moai session-register --names` — 읽기 전용. 런처가 쓰는 프로젝트 이름과 이 프로젝트의 리더 세션 이름, 에이전트 이름 접두사를 출력합니다(예: `myproject-leader`, `myproject-agent-`).
- `moai session-register --name agent-8 .` — 이 세션을 레인 이름으로 클론의 레지스트리(어느 세션이 어느 이름을 쥐는지의 클론별 기록)에 등록합니다. 살아 있는 다른 세션이 쥔 이름은 거부됩니다. 항목은 기본 네 시간의 리스를 실고, 가져갈 때와 깨어날 때마다 갱신합니다(첫 답의 `--instance`를 씁니다). 레인이 끝나면 `--release`로 이름을 내어 줍니다. `--mode leader|agent`는 상태 줄 태그용 세션 모드를 기록합니다 — 갱신 때마다 다시 넘기세요.
- `moai session-register --show --name agent-1 .` — 현재 쥔 사람과 리스 끝, 호스트 세션을 출력하거나 `free`를 말합니다. `--list`는 레지스트리의 모든 항목을 나열합니다.
- `moai session-current` — 이 세션 자신의 id(환경의 호스트 세션 id)를 출력하거나, 없으면 `null`을 말합니다. 파일을 읽거나 쓰지 않습니다.

`moai session`은 호환을 위해 남겨 둔 레거시 런처입니다 — `cc`와 `glm`을 쓰세요. Claude만 돌리고, `--name`이 필요하고, `--role leader|agent`(기본 `agent`)와 같은 모델, effort, 어드바이저 플래그를 받습니다.

## 사용 한도

`moai usage-limit <HOME>`은 사용 한도가 얼마나 가까운지 보고합니다. Claude Code 상태 줄이 캐시에 두는 사용 기록을 읽습니다(명령어의 `TMPDIR`이 상태 줄의 것과 같을 때만 동작합니다). `ok`, `near`(사용 창이 90% 이상), `reached`, `unknown` 중 하나와, `near`와 `reached`에 대해서는 `renew_until`(리셋 + 15분)로 답합니다. 아무것도 쓰지 않습니다.

```sh
moai usage-limit ~
```

GLM 사용 한도가 멈춰 세운 레인은 `moai lane-limit-resume`이 보고합니다 — [리더와 레인 세션](/ko/workflow/team/) 참고.

## 다음으로 볼 곳

[첫 실행](/ko/start/first-run/)은 첫 세션의 순서이고, [리더와 레인 세션](/ko/workflow/team/)은 두 역할이 하루 종일 하는 일이며, [키와 모델](/ko/setup/keys-and-models/)은 GLM 키가 오는 곳입니다.
