---
title: 키와 모델
description: GLM 키를 볼트에 저장하고, 프로젝트를 키 또는 묶음에 연결하고, 실행이 가져가는 키를 확인하고, 429에 대처하고, 폴더를 옮긴 뒤 다시 기록합니다.
sidebar:
  order: 2
source_blob: "bec0010ef1c18f453099d83ceb4a51c45b9970d9"
---

`moai glm`은 z.ai GLM에서 Claude Code 세션을 실행하며, GLM 세션마다 키가 필요합니다. 키 때문에 막혔다면 이 페이지의 몇 가지 명령어로 해제됩니다. 키를 저장하고(`key-set`), 프로젝트를 키에 연결하고(`key-use`), 실행이 가져가는 키를 확인하고(`key-which`), 저장된 것을 확인하거나 나열합니다(`key-status`, `key-list`). 폴더를 옮긴 경우의 해결책은 아래에 있습니다. z.ai에 가입한다면 [레퍼럴 링크](https://z.ai/subscribe?ic=1NDV03BGWU)를 쓸 수 있고, 그 레퍼럴 크레딧은 moai-adk 오픈소스 개발의 재원이 됩니다. z.ai에는 무료 모델(GLM-4.7-Flash, GLM-4.5-Flash)도 있습니다. [z.ai 요금제](https://docs.z.ai/guides/overview/pricing)를 참고하세요.

GLM 키는 이 머신의 moai 전용 키 볼트(`~/.moai/vault`)에 있습니다. 키 이름과 프로젝트 연결은 볼트에만 저장되며 저장소에 커밋되지 않습니다. 어느 명령어도 키 값, 길이, 지문을 출력하지 않습니다. 유일한 예외는 `key-helper`로, 터미널이 아닌 표준 출력으로 Claude Code의 `apiKeyHelper`에 키를 넘깁니다.

## 키 저장

`moai key-set glm`은 GLM 키를 암호화해서 볼트에 저장합니다. 값은 숨긴 프롬프트(`moai key-set glm --prompt`)나 표준 입력(`moai key-set glm < key.txt`)으로 줍니다. 프롬프트는 echo를 끈 상태로 읽으므로 입력이 화면에 나오지 않고, 스크립트는 표준 입력을 씁니다. `moai key-set glm --shared`는 모든 프로젝트가 함께 쓰는 키, 곧 자기 키가 없는 실행이 대신 쓰는 공유 항목을 저장합니다. `moai key-set glm --name work --prompt`는 키를 `work`라는 이름으로 저장하므로 한 머신의 프로젝트마다 다른 키를 쓸 수 있습니다.

## 프로젝트 연결

프로젝트 폴더에서 `moai key-use glm work`를 실행하면 그 프로젝트는 `work`로 저장된 키를 씁니다. 쉼표로 이은 목록은 묶음이 됩니다. `moai key-use glm a,b`는 새로 시작하는 `moai glm` 실행마다 이 머신에서 켜진 세션이 가장 적은 이름들 가운데 무작위로 하나를 고릅니다. 세기는 머신 전체입니다. 실행마다 host가 도는 동안 세션별 기록을 하나씩 잡고 있으므로 이 머신의 프로젝트가 함께 세어지고, 묶음이 저절로 실행을 나눠 줍니다. 실행 중인 세션은 키를 바꾸지 않습니다 — 고르는 시점은 실행할 때입니다. `moai key-status glm`은 다음 차례 하나 대신 묶인 이름들과 켜진 수, 고르는 방식을 보여 줍니다. 이 업데이트 전에 켜진 세션은 다시 켤 때까지 0으로 세어지므로, 설치 후 켜 둔 GLM 세션을 한 번씩 다시 띄우세요. `moai key-use glm --clear`는 연결을 지우지만 저장된 키는 지우지 않습니다.

## 실행이 쓰는 키

`moai key-which glm`은 현재 폴더에서 시작한 `moai glm` 실행이 어디서 키를 가져오는지 알려 줍니다. 묶음이면 후보와 켜진 수, 고르는 방식을 보여 줍니다. `moai glm --key <name>`은 이번 실행만 나눔을 덮어 씁니다. 정확히 그 이름의 키를 쓰고 다른 실행과 마찬가지로 그 키의 live 기록을 잡습니다(`--key`를 붙인 `moai cc` 실행은 거절됩니다. 이름 붙은 키는 GLM 전용 기능입니다). 실행이 키를 가리키는 순서는 다음과 같습니다(환경 변수는 `--key`보다도 앞섭니다).

1. 환경 변수 `ANTHROPIC_AUTH_TOKEN` — 설정되어 있으면 실행이 그 값을 쓰고 볼트는 읽지 않으며, `key-which glm`은 이 변수가 건너뛴 볼트의 선택도 함께 알려 줍니다
2. 프로젝트에 연결한 이름(`moai key-use glm`)
3. 프로젝트 자신의 볼트 항목
4. 공유 항목(`moai key-set glm --shared`)

프로젝트에 연결한 이름을 고른 실행은 그 키가 없거나 읽을 수 없으면 멈춥니다. 다른 키로 넘어가지 않습니다. 실행하기 전에 키를 다시 기록하거나 공유 키를 설정하세요.

## 실행이 429로 막혔을 때

GLM은 HTTP 429에 안쪽 코드를 붙여 답하고, 그 코드가 처방을 고릅니다. `[1302]`는 잠깐 몰린 요청입니다. 그 시각에 같은 키를 다른 세션이나 요청이 쓰고 있을 뿐 크레딧은 문제가 아니므로, `moai glm`으로 켠 세션은 재시도 감시가 몰림이 가시기를 기다렸다 다시 시도합니다(기다림의 기본 상한은 30분입니다). `[1308]`·`[1310]`은 그 키의 사용량을 다 쓴 것입니다. 5시간 또는 주간·월간 한도이며, 다시 시도로는 풀리지 않고 기다림의 상한이 요청을 끝내면 세션이 안내를 보여 줍니다. 소진된 키를 빼고 다시 묶은 뒤(`moai key-use glm a,c,d`) 세션을 다시 띄우세요. `moai glm -a -r <session id> --name agent-<name> --key <other name>`이 같은 대화를 새 키에서 계속합니다. z.ai의 피크 시간대는 월–금 14:00–18:00 UTC+8이고 초기화 시각도 이 시계를 따릅니다. [z.ai 개발자 문서](https://docs.z.ai/devpack/overview)와 [FAQ](https://docs.z.ai/devpack/faq)에 나옵니다.

`moai glm` 세션은 동시에 도는 서브에이전트와 워크플로 에이전트를 각각 4개로 제한합니다(`CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS`, `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS`). 재시도 감시와 30분 대기 상한도 기본값입니다(`CLAUDE_CODE_RETRY_WATCHDOG`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS`). 네 변수 모두 실행한 셸에 비어 있지 않은 값이 있으면 그 값을 그대로 쓰고 실행할 때 변수 이름을 알려 줍니다. 빈 값은 설정하지 않은 것으로 봅니다. 설정 파일의 `env` 블록에 적은 값은 런처가 넣는 값보다 우선합니다.

## 폴더를 옮겼을 때의 경고

볼트는 프로젝트 키와 연결을 프로젝트 이름으로 만든 폴더 아래에 둡니다. 주 프로젝트 폴더의 이름을 바꾸거나 옮기면 가리키는 볼트 폴더가 달라지므로, 실행이 공유 키로 넘어가거나 키를 찾지 못합니다. 이름 앞부분은 같고 16진수가 다른 형제 볼트 폴더에 키나 연결이 있으면 `moai key-which glm`과 런처가 경고합니다. 그 폴더가 이 폴더의 이전 이름이었을 수도 있고, 이 폴더가 같은 프로젝트의 다른 클론일 수도 있습니다. 키는 `moai key-use glm <name>`으로, 공유 키는 `moai key-set glm --shared`로 다시 기록하세요.

## 확인, 나열, 제거

- `moai key-status glm`은 고르는 순서가 고른 항목의 상태를 키를 보여 주지 않고 보고합니다. 항목이 존재하고 안전하며 복호화된다는 뜻입니다. `key-status glm --shared`는 공유 항목을, `key-status glm --name <name>`은 이름 붙은 항목을 확인합니다.
- `moai key-list glm`은 저장된 이름 붙은 glm 키를 항목 상태와 그 키에 연결된 프로젝트 폴더와 함께 모두 나열합니다. 읽을 수 없는 기록은 조용히 건너뛰지 않고 보고합니다.
- `moai key-remove glm`은 지울 것을 보고만 하고, `moai key-remove glm --yes`가 지웁니다. `--shared`와 `--name <name>`은 공유 항목이나 이름 붙은 키를 고릅니다. 이름 붙은 키를 지워도 그 프로젝트 연결은 그대로 남습니다. 지워진 키에 연결된 프로젝트는 다른 키를 받을 때까지 다음 실행에서 멈춥니다. 볼트의 머신 키와 낡은 키 파일은 건드리지 않습니다.

## 낡은 키 파일 가져오기, 업데이트 되돌리기

평범한 파일에 둔 키는 두 단계로 볼트에 들어옵니다. `moai key-import-plan glm`은 가져오기를 미리 보여 줍니다(어느 파일을 어느 목적지 폴더로 옮기는지). 값은 출력하지 않고 아무것도 쓰지 않습니다. `moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm`은 미리 본 파일의 키를 볼트로 복사합니다. 다시 읽은 값이 일치해야 하고, 낡은 파일은 그대로 남습니다. 두 명령어 모두 `--shared`를 붙이면 프로젝트 항목 대신 공유 항목으로 가져옵니다.

두 명령어가 확인을 거친 `moai update` 한 번을 되돌립니다. 각각 그 업데이트가 출력한 receipt id로 시작합니다. `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~`는 업데이트가 가져온 볼트 항목을 지웁니다. 항목이 아직 업데이트가 쓴 내용 그대로일 때만 지우며, 그 뒤에 바뀐 항목은 건너뛰고 이름을 알려 줍니다. 원래 키 파일은 절대 만지지 않습니다. `moai models-revert --receipt <models-id> --permission-reference <ref> ~`는 런처 설정 파일을 업데이트의 모델 저장이 남긴 그대로 되돌립니다. 바이트 단위 그대로이며 원래 없었다면 파일 없이 둡니다. 그 뒤에 바뀐 파일은 건드리지 않고 이름을 알려 줍니다.

## GLM 경로에서 되지 않는 것

`moai glm` 세션은 z.ai 게이트웨이를 거쳐 Claude Code에 닿고, Claude Code 기능 중 일부는 게이트웨이가 제공하지 않는 것을 필요로 합니다. 그중 몇몇은 Claude Code가 도구 목록에 그대로 보여 주므로, 목록에 보이는 도구라고 항상 쓸 수 있는 것은 아닙니다. GLM 경로에서 쓸 수 없는 것: 아티팩트 게시, claude.ai 커넥터, Code Mode, 어드바이저, 웹 가져오기(web-fetch) 서브에이전트, 게이트웨이의 WebSearch, Remote Control, 채널, Chrome, 음성 받아쓰기. Remote Control과 음성 받아쓰기는 claude.ai 신원이 필요한데 GLM 세션에는 그것이 없습니다. 이 목록은 이 페이지의 텍스트로만 관리하며, 실행할 때 확인해 주는 명령어는 없습니다.

런처는 GLM 세션에 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`을 설정합니다. 게이트웨이가 거절하는 Anthropic 베타 헤더를 없애고, 네 가지도 함께 끕니다. 컨텍스트 관리, 도구 스키마의 베타 필드, 구조화된 출력의 format 필드, MCP 도구 검색입니다. Claude Code 2.1.304 이상은 게이트웨이가 컨텍스트 관리 필드를 거절하면 스스로 그 필드 없이 다시 시도합니다.

세션이 어떤 모델과 effort로 시작하는지는 키 설정이 아니라 런처의 선택입니다. 기본값과 이를 덮어쓰는 플래그는 [세션](/ko/setup/sessions/)에 있습니다.
