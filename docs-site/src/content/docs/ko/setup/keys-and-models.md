---
title: 키와 모델
description: GLM 키를 볼트에 저장하고, 실행이 어느 키를 쓰는지 고르고, 업데이트가 바꾼 것을 되돌립니다.
sidebar:
  order: 2
source_blob: "2b0eb7c57a9f6fb4ba736848b08840d817e48141"
---

MoAI는 같은 Claude Code 런처로 GLM(z.ai) 세션을 실행할 수 있습니다. 명령어는 `moai glm`입니다. z.ai에 가입한다면 [레퍼럴 링크](https://z.ai/subscribe?ic=1NDV03BGWU)를 이용할 수 있습니다. 이 레퍼럴 링크와 그로 얻는 레퍼럴 크레딧은 moai-adk 오픈소스 개발에 쓰입니다. z.ai에는 무료 모델(GLM-4.7-Flash, GLM-4.5-Flash)도 있습니다. [z.ai 요금제](https://docs.z.ai/guides/overview/pricing)를 참고하세요.

GLM 키는 이 머신의 moai 전용 키 볼트(`~/.moai/vault`)에 있습니다. 키 이름과 프로젝트 연결은 볼트에만 저장되고 저장소에 커밋되지 않습니다. 어떤 명령어도 키 값이나 길이, 지문을 출력하지 않습니다. 유일한 예외는 `key-helper`로, 터미널에 연결되지 않은 표준 출력으로 Claude Code의 `apiKeyHelper`에 키를 넘깁니다.

키 관련 명령은 `key-set`, `key-use`, `key-which`, `key-list`이고, 여기에 `key-status`와 `key-helper`가 더해집니다. 모두 `moai <명령>`으로 실행합니다.

## 이 페이지에서 다루는 것

- GLM 키를 저장하고 이름 붙이기
- 프로젝트를 이름 붙은 키에 연결하기
- 실행이 어느 키를 쓰는지 보기
- 키를 보여 주지 않고 확인하고, 나열하고, 지우기
- 프로젝트 폴더를 옮기거나 이름을 바꾸면 생기는 일
- 낡은 키 파일 가져오기, 업데이트가 한 키 작업과 모델 저장 되돌리기

## 키 저장

`moai key-set glm`은 GLM 키를 볼트에 저장합니다. 값은 숨긴 프롬프트(`moai key-set glm --prompt`)나 표준 입력(`moai key-set glm < key.txt`)으로 줍니다. 프롬프트는 입력을 숨기므로 입력한 내용이 화면에 보이지 않습니다. `moai key-set glm --shared`는 공유 항목을 저장합니다. 공유 항목은 모든 프로젝트가 함께 쓰는 키로, 자기 키가 없는 실행이 대신 사용합니다.

## 키에 이름 붙이기

`moai key-set glm --name work --prompt`는 키를 `work`라는 이름으로 저장합니다. 이름 붙은 키를 쓰면 한 머신의 프로젝트마다 다른 키를 쓸 수 있습니다.

## 프로젝트 연결

프로젝트 폴더에서 `moai key-use glm work`를 실행하면 그 프로젝트는 `work`로 저장된 키를 씁니다. `moai key-use glm --clear`는 연결을 지웁니다. 저장된 키는 지우지 않습니다.

## 실행이 쓰는 키

`moai key-which glm`은 현재 폴더에서 시작한 `moai glm` 실행이 어느 키를 쓰는지, 그리고 그 출처를 알려 줍니다. 환경 변수 `ANTHROPIC_AUTH_TOKEN`이 가장 먼저입니다. 이 변수가 설정되어 있으면 실행은 그 값을 쓰고 볼트는 읽지 않습니다. 이때 `key-which glm`은 변수 때문에 건너뛴 볼트의 선택, 곧 변수가 없을 때 볼트가 고를 출처와 연결된 이름도 함께 알려 줍니다.

## 고르는 순서

1. 환경 변수 `ANTHROPIC_AUTH_TOKEN`
2. 프로젝트에 연결한 이름(`moai key-use glm`)
3. 프로젝트 자신의 볼트 항목
4. 공유 항목(`moai key-set glm --shared`)

프로젝트에 연결한 이름을 고른 실행은 그 키가 없거나 읽을 수 없으면 멈춥니다. 다른 키로 넘어가지 않습니다. 실행하기 전에 키를 다시 기록하거나 공유 키를 설정하세요.

## 키 확인, 나열, 지우기

`moai key-status glm`은 고르는 순서가 선택한 항목의 상태를, 키는 보여 주지 않고 보고합니다. `key-status glm --shared`는 공유 항목을, `key-status glm --name <name>`은 이름 붙은 항목을 확인합니다. 연결이 있는 프로젝트에서는 답에 연결된 키의 이름이 나오고, 실행이 어느 키를 쓰는지는 `moai key-which glm`을 보라고 안내합니다. `moai key-list glm`은 저장된 이름 붙은 glm 키를 모두 나열하며, 각 키의 항목 상태와 연결된 프로젝트 폴더도 함께 보여 줍니다. 읽을 수 없는 기록은 조용히 건너뛰지 않고 보고합니다. 어느 명령어도 키 값이나 길이, 지문을 보여 주지 않습니다.

`moai key-remove glm`은 지워질 것을 보고만 합니다. `moai key-remove glm --yes`가 지웁니다. `--shared`와 `--name <name>`은 공유 항목이나 이름 붙은 키를 고릅니다. 이름 붙은 키를 지울 때는 그 이름에 연결된 프로젝트도 답에 나열하고, 연결은 그대로 남습니다. 지워진 키에 연결된 프로젝트는 다른 키를 받을 때까지 다음 실행에서 멈춥니다. 볼트의 머신 키와 낡은 키 파일은 건드리지 않습니다.

## 폴더를 옮겼을 때의 경고

볼트는 프로젝트 키와 연결을 프로젝트 이름으로 만든 폴더 아래에 둡니다. 주 프로젝트 폴더의 이름을 바꾸거나 옮기면 가리키는 볼트 폴더가 달라지므로, 실행이 공유 키로 넘어가거나 키를 찾지 못합니다. 이름 앞부분은 같고 16진수가 다른 형제 볼트 폴더에 키나 연결이 있으면 `moai key-which glm`과 런처가 경고합니다. 경고가 뜨는 원인은 둘 중 하나입니다. 그 폴더가 이 폴더의 이전 이름이거나, 이 폴더가 같은 프로젝트의 다른 클론입니다. 경고는 키를 다시 기록하는 명령어를 알려 줍니다. `moai key-use glm <name>`, 또는 공유 키라면 `moai key-set glm --shared`입니다.

## 낡은 키 파일 가져오기

평범한 파일에 둔 키는 두 단계로 볼트에 들어옵니다. `moai key-import-plan glm`은 가져오기를 미리 보여 줍니다. 어느 파일을 어느 목적지 폴더로 옮기는지 나옵니다. 값은 출력하지 않고 아무것도 쓰지 않습니다. `moai key-import-apply --plan-digest <digest> --permission-reference <ref> glm`은 미리 본 파일의 키를 볼트로 복사합니다. 다시 읽은 값이 일치해야 하고, 낡은 파일은 그대로 남습니다. 두 명령어 모두 `--shared`를 붙이면 프로젝트 대신 공유 항목으로 가져옵니다.

## 업데이트가 한 일 되돌리기

두 명령어가 확인을 거친 `moai update` 한 번을 되돌립니다. 각각 그 업데이트가 출력한 receipt id로 시작합니다.

- `moai keys-revert --receipt <keys-id> --permission-reference <ref> ~`는 업데이트가 가져온 볼트 항목을 지우며, 항목이 아직 업데이트가 쓴 내용 그대로일 때만 지웁니다. 그 뒤에 바뀐 항목은 건너뛰고 이름을 알려 줍니다. 원래 키 파일은 절대 만지지 않습니다.
- `moai models-revert --receipt <models-id> --permission-reference <ref> ~`는 런처 설정 파일을 업데이트의 모델 저장이 남긴 대로 되돌립니다. 저장 전의 텍스트를 바이트 단위로 그대로 복원하고, 원래 없었다면 파일 없이 둡니다. 그 뒤에 바뀐 파일은 건드리지 않고 이름을 알려 줍니다.

## GLM 경로에서 되지 않는 것

`moai glm` 세션은 z.ai 게이트웨이를 거쳐 Claude Code에 닿습니다. Claude Code 기능 중 일부는 게이트웨이가 제공하지 않는 것을 필요로 합니다. 그중 몇몇은 Claude Code가 도구를 목록에 그대로 보여 주므로, 목록에 보이는 도구라고 해서 항상 쓸 수 있는 것은 아닙니다. GLM 경로에서 쓸 수 없는 것은 다음과 같습니다.

- 아티팩트 게시
- claude.ai 커넥터
- Code Mode
- advisor
- 웹 페이지 가져오기(web-fetch) 서브에이전트
- 게이트웨이의 WebSearch
- Remote Control
- 채널
- Chrome
- 음성 받아쓰기

Remote Control과 음성 받아쓰기는 claude.ai 신원이 필요한데, GLM 세션에는 그것이 없습니다. 이 목록은 이 페이지의 글로만 관리하고, 실행할 때 확인해 주는 명령어는 없습니다.

## 베타 스위치

런처는 GLM 세션에 `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1`을 설정합니다. 게이트웨이가 거절하는 Anthropic 베타 헤더를 없애는 설정입니다. 같은 스위치가 네 가지도 함께 끕니다.

- 컨텍스트 관리
- 도구 스키마의 베타 필드
- 구조화된 출력의 형식 필드
- MCP 도구 검색

Claude Code 2.1.304 이상은 게이트웨이가 컨텍스트 관리 필드를 거절하면 스스로 그 필드 없이 다시 시도합니다.

## 모델과 effort

세션이 어떤 모델과 effort로 시작하는지는 키 설정이 아니라 런처의 선택입니다. 기본값과 그것을 덮어쓰는 플래그는 [세션](/ko/setup/sessions/)에 있습니다.
