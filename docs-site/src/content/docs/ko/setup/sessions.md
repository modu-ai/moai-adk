---
title: 세션
description: moai cc와 moai glm으로 세션을 시작하고, 리더와 레인 역할, 런처 기본값, 사용 한도를 다룹니다.
sidebar:
  order: 1
source_blob: "74bd43a71b6ce788544429f58d13459d7cb60aa4"
---

MoAI는 Claude Code 안에서 계획 → 구현 → 실제 검증 → 위험한 변경에 대한 다른 세션의 독립 리뷰 → 랜딩을 하나의 흐름으로 잇습니다. **세션**은 프로젝트 폴더에서의 Claude Code 대화 하나입니다. `moai cc`로 시작하며, `moai glm`은 z.ai GLM에서 시작합니다(같은 Claude Code를 GLM에 연결한 것). GLM에는 환경 변수나 moai 볼트의 키가 필요합니다([키와 모델](/ko/setup/keys-and-models/) 참고). 세션은 두 역할 중 하나를 맡습니다. **리더**는 감독하고 중계하고 랜딩하고, **레인**은 자기 워크트리에서 카드 한 장을 수행합니다. 리뷰를 거치는 변경은 작성자, 리뷰어, 랜딩 담당이 서로 다른 세 세션입니다.

## 역할을 맡는 두 가지 방법

```mermaid
flowchart TB
    plain["moai cc 또는 moai glm<br/>역할 없는 일반 세션"] --> inside["그 안에서 /moai leader<br/>또는 /moai agent 입력"]
    inside --> role["역할이 정해짐.<br/>작업은 메시지로 도착"]
    launch["실행할 때 역할 지정:<br/>moai cc -l, moai cc -a,<br/>moai glm -l, moai glm -a"] --> role
```

세션은 역할 없이 시작하며, 두 가지 방법 중 하나로 역할을 맡습니다.

- **일반 세션 안에서.** `/moai leader` 또는 `/moai agent`를 메시지로 입력합니다. 이 명령어는 모드만 설정하고 지시 텍스트는 받지 않으며, 작업은 그 뒤에 세션 간 메시지로 도착합니다([리더와 레인 세션](/ko/workflow/team/) 참고).
- **실행할 때.** `moai cc -l`은 조율 창을, `moai cc -a`는 레인을 시작합니다(`moai glm`도 같습니다). 역할 실행은 세션에 이름을 붙이고, `--permissions`를 주지 않으면 권한 우회(`--dangerously-skip-permissions`)로 시작하며, 호스트에 첫 입력을 건넵니다. `-l`에는 `/moai leader`, `-a`에는 `/moai agent`입니다. 리더는 기본 체크아웃에 있어야 하고, 프로필이 통합 브랜치를 적었다면 그 브랜치에 있어야 합니다. 링크 워크트리나 다른 브랜치에서 `-l`을 실행하면 이름을 잡거나 파일을 쓰기 전에 복구 순서와 함께 거절합니다. 리더 등록과 갱신도 같은 이유로, 그리고 세션이 카드를 쥐고 있을 때도 거절합니다.

일반 실행은 첫 프롬프트 인자를 추가로 받지만 지금은 이를 받는 호스트가 없고, 역할 실행은 첫 입력을 직접 건네므로 둘을 함께 쓸 수 없습니다.

## 런처 기본값

저장된 값이 없고 `--model`이나 `--effort` 플래그도 없을 때의 기본값입니다.

| 실행 | 모델 | Effort |
| --- | --- | --- |
| `cc` 또는 `glm`, 일반 또는 `-l` | `opus` | `medium` |
| `cc`에 `-a` | `claude-sonnet-5-5` | `high` |
| `glm`에 `-a` | `glm-5.3-flash` | `max` |

GLM에서 별칭 `opus`와 `fable`은 `glm-5.4[1m]`을, `sonnet`과 `haiku`는 `glm-5.3-flash`를 가리킵니다. z.ai는 `medium` 추론 effort를 받아 `high`로 실행합니다(z.ai 문서 기준, "Auto-converted"). 실제로 더 가벼운 실행을 원하면 `--effort low`를 넘기세요. 명시한 플래그는 표보다 우선하고, `moai update`가 저장한 선택도 표보다 우선하며, 플래그는 저장된 선택보다 우선합니다. `moai cc -a --dry-run`은 실행이 돌릴 명령어를 호스트를 시작하지 않고 JSON으로 출력합니다(`--dry-run`, 별칭 `--print-command`).

`claude-opus-5-6`과 `claude-sonnet-5-6`도 모델로 고를 수 있습니다. `--model`로 넘기거나 `moai update`에서 선택합니다. Claude Code 2.1.354 이상이 필요하고, 위의 기본값은 그대로입니다.

## 그 밖의 실행 옵션

- `--name <NAME>`: 세션 이름입니다. 기본은 없습니다. `-l`은 `leader-<project name>`으로 이름 붙이고, `-a`는 비어 있는 `agent-<english name>`을 무작위로 가져가고, 런처 목록의 이름 가운데 이 머신에서 비어 있는 것이 하나도 없을 때만 `agent-<english name>-2`처럼 번호(2부터 9까지)를 붙인 이름을 가져가며, 그 이름까지 모두 쓸 수 없을 때만 거절합니다. 역할 플래그와 함께 명시한 `--name`은 그 이름들을 대체하며, 같은 방식으로 이 머신에서 보유됩니다.
- `--permissions`: 권한 프롬프트를 유지합니다. 권한 플래그를 전혀 넘기지 않으므로 호스트는 자기 설정이 고른 모드로 시작합니다. 이 옵션이 없으면 일반 실행은 호스트별 모드로 시작합니다. `cc`는 auto 모드, `glm`은 우회이며, 역할 실행(`-l`, `-a`)은 우회로 시작합니다. 사용자 설정 `launcher.role_access`가 일반 실행에 `auto`, `full`, `prompt`를 정합니다(`moai update`가 터미널에서 `auto`나 `full`을 한 번 묻습니다). `moai glm`은 auto 모드를 쓰지 않으므로 저장된 `auto`는 그곳에서 우회이고, 역할 실행(`-l`, `-a`)은 이 값을 무시합니다.
- `--advisor [<MODEL>]`: Claude 호스트에서 어려운 추론을 돕는 두 번째 모델입니다. `fable`, `opus`, `sonnet` 또는 전체 `claude-*` id이며, 생략하면 `opus`입니다. 기본은 없고 `-a`일 때도 없으며, 설정 `launcher.advisor`로 켜고 `--no-advisor`가 이를 덮어씁니다. 사용 크레딧에 청구될 수 있습니다.
- `--alias-model`(glm 전용): 네 모델 별칭(`opus`, `sonnet`, `haiku`, `fable`)을 모두 이 실행의 모델로 맞춥니다. `model: opus`를 선언한 하위 에이전트도 레인과 같은 모델로 실행돼요. 모델은 `--model`이고, 없으면 저장된 launcher 모델, 그것도 없으면 역할 기본 모델입니다. `moai cc`는 거절합니다. `moai update`에서 설정 `launcher.glm_alias_model`로 저장하면 모든 실행에 적용되고, 설정이 없으면 기본표가 그대로 적용돼요.
- `--autocompact <SIZE>`: `-l`이나 `-a` 실행의 자동 압축 창입니다. 100000부터 1000000까지의 토큰 수이거나 `400k`, `1M` 같은 표기입니다. 주지 않으면 `moai cc`는 창을 넘기지 않아 호스트가 정하고, `moai glm`은 실행할 때마다 1000000으로 둡니다. 역할 없는 실행은 이 옵션을 무시합니다.
- `--color <WHEN>`: `auto`, `always`, `never` 가운데 하나입니다. `moai --color never cc`처럼 명령 앞에 씁니다.
- `-r`, `--resume [<id>]`: id나 이름으로 세션을 이어 갑니다. 값 없는 `-r`은 호스트의 고르기 화면을 엽니다. `-c`, `--continue`는 이 폴더의 가장 최근 대화를 이어 가고, 둘을 함께 주면 거절합니다. 레인은 `moai glm -a -r agent-ruth`로 자기 대화를 이어 가며, 레인 이름이 아닌 값, 그리고 `-a`와 함께 쓴 값 없는 `-r`이나 `-c`는 다시 입력할 정확한 명령어와 함께 거절됩니다. 리더는 기본 체크아웃에서 `moai cc -l -r <id>`로 이어 갑니다.
- `--key <NAME>`: 이번 실행을 정확히 그 이름의 glm 키 하나로 돌립니다. 연결한 목록은 이번 실행에서만 무시되고, 이 세션도 다른 실행처럼 그 키의 켜진 세션으로 세어집니다. 환경에 `ANTHROPIC_AUTH_TOKEN`이 빈 값이 아니게 설정되어 있으면 그 값이 먼저입니다. 그때는 `--key`도 연결한 목록도 쓰지 않고, 세션은 어느 키의 켜진 세션으로도 세지 않습니다. `--key` 없이 실행하면, 묶음이 연결된 프로젝트는 이 머신에서 켜진 세션이 가장 적은 키 가운데 무작위로 하나를 고릅니다. 429로 막힌 레인이 다른 키에서 다시 이어 가는 방법: `moai glm -a -r agent-<name> --key <other key>`가 같은 대화를 새 키에서 계속합니다. 코드의 뜻은 [키와 모델](/ko/setup/keys-and-models/)에 설명되어 있습니다.
- 이어 간 세션에는 `/moai agent`나 `/moai leader`를 다시 보내지 않습니다. 대화가 이미 역할을 담고 있기 때문입니다. 모드, effort, 어드바이저, 키 helper는 새 실행과 같게 고르며, `--dry-run`은 재개 명령어도 보여 줍니다.

## 세션 이름과 레지스트리

이름은 머신 전체에서 보유됩니다. HOME 수준의 락이, 이 머신의 어느 프로젝트에서도 다른 세션이 보유하지 않은 이름만 가져가게 합니다. `-l` 또는 `-a` 세션을 시작하면 이름을 가져가고, 일반 `--name` 세션도 같은 방식으로 이름을 보유합니다. 이 락 뒤에 있는 명령어는 다음과 같습니다.

- `moai session-register --names`: 읽기 전용입니다. 런처가 쓰는 프로젝트 이름, 리더 세션 이름, 이 프로젝트의 에이전트 이름 접두사를 출력합니다.
- `moai session-register --name agent-<name> .`: 이 세션을 레인 이름으로 클론의 레지스트리에 등록합니다. 살아 있는 다른 세션이 보유한 이름은 거부됩니다. 항목에는 네 시간 리스가 붙습니다. 카드를 가져갈 때와 깨어날 때마다 갱신하고(이 명령어의 첫 응답에 나온 `--instance` 사용), 레인이 끝나면 `--release`로 이름을 반납하며, 갱신할 때마다 `--mode leader|agent`로 모드를 기록합니다.
- `moai session-register --show --name agent-<name> .`: 현재 보유자, 리스 종료 시각, 호스트 세션을 출력하고, 없으면 `free`를 출력합니다. `--list`는 모든 항목을 나열합니다.
- `moai session-register --lane-check <name>`: 읽기 전용입니다. 이름이 이 클론의 레인인지 알려 줍니다. 리더는 레인에 메시지를 보내기 전에 실행합니다.
- `moai session-register --await-rename .`: 호스트의 세션 목록에서 이 세션의 이름이 `agent-`로 시작할 때까지 기다린 뒤 `agent` 모드로 등록합니다. `/moai agent`가 이 명령어를 실행해 두므로 `/rename` 뒤에 따로 입력할 것이 없습니다. 대기 시간(`--wait-secs`, 기본 14400초)이 끝나거나 세션이 사라지면 `no_rename`으로 응답하고 아무것도 쓰지 않습니다.
- `moai session-current`: 이 세션 자신의 호스트 세션 id를 출력하고, 설정된 것이 없으면 `null`을 출력합니다.

`moai session`은 호환성을 위해 남겨 둔 레거시 런처입니다. Claude 전용이고 `--name`이 필요하며, `--role leader|agent`(기본 `agent`)와 같은 모델, effort, 어드바이저 플래그를 받습니다. `cc`와 `glm`을 쓰세요.

## 사용 한도

`moai usage-limit ~`는 사용 한도에 얼마나 가까운지 보고합니다. `ok`, `near`(사용 창 하나가 90% 이상), `reached`, `unknown` 중 하나이며, `near`와 `reached`에는 `renew_until`(리셋 시각 더하기 15분)이 함께 나옵니다. Claude Code 상태 줄이 캐시에 보관하는 기록을 읽으므로(명령어의 `TMPDIR`이 상태 줄의 `TMPDIR`과 같을 때만 동작합니다) 아무것도 쓰지 않습니다. GLM 사용 한도 때문에 멈춘 레인은 `moai lane-limit-resume`이 보고합니다([리더와 레인 세션](/ko/workflow/team/) 참고).

## 다음으로 갈 곳

[첫 실행](/ko/start/first-run/)은 첫 세션의 순서를, [리더와 레인 세션](/ko/workflow/team/)은 두 역할이 매일 하는 일을, [키와 모델](/ko/setup/keys-and-models/)은 GLM 키가 오는 곳을 설명합니다.
