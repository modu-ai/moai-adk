# MoAI ADK

[English](README.md) · **한국어** · [日本語](README.ja.md) · [中文](README.zh.md)

MoAI ADK는 Claude Code 안에서 하나의 공통 `moai` 스킬로 같은 작업 흐름(읽기 → 계획 → 실행 → 검증 → 리뷰 → 동기화)을 돌리고, 로컬 카드(`moai card`)를 카드 장부로 쓰는 오픈소스 개발 도구입니다. 버전 4는 Rust로 다시 만든 세대입니다.

> **상태: 개발 중이며 v4 릴리스는 아직 없습니다.** 이 저장소에는 Rust 세대(v4, 명령 `moai`)가 있습니다. 버전 형식은 `4.<yearweek>.<n>`이고, 이 세대의 릴리스는 아직 게시되지 않았습니다. 지금 게시된 최신 릴리스는 [`main`](https://github.com/modu-ai/moai-adk/tree/main) 브랜치의 Go 3.x 세대입니다(`v3.1.2`, [릴리스 목록](https://github.com/modu-ai/moai-adk/releases)).

## 누구를 위한 것인가

Claude Code로, 또는 같은 런처로 쓰는 z.ai GLM으로 개발하면서, 모든 변경에 검증 기록과 독립 리뷰를 남긴 뒤에 랜딩하고 싶은 개인과 팀을 위한 도구입니다.

## 동작 방식

```mermaid
flowchart TD
    I["SPEC과 카드<br/>설계와 범위"] --> C["카드 가져오기"]
    C --> W["자기 워크트리"]
    W --> R["구현"]
    R --> V["검증: 체크를 실행하고<br/>종료 코드를 기록"]
    V --> A["다른 세션의<br/>독립 리뷰"]
    A --> L["로컬 통합 브랜치에<br/>한 번만 랜딩"]
    L --> P["릴리스 때만: 릴리스 브랜치 하나,<br/>v4로 가는 풀 리퀘스트 하나"]
```

- **카드 하나에 세션 하나.** SPEC이 설계이고, 카드와 카드의 노트가 상태입니다.
- **관측하지 않은 주장은 없다.** 명령을 실제로 실행하고 출력을 읽은 체크만 통과로 셉니다. 실행하지 않은 체크는 통과가 아니라 `not_run`으로 보고합니다.
- **독립 리뷰.** 작성자가 아닌 세션이 정확한 head 커밋을 리뷰하고 판정을 기록합니다. 변경은 체크 결과와 통과 판정이 있어야만 로컬 통합 브랜치에 랜딩되고, 랜딩은 한 번만 일어납니다.
- **GitHub는 릴리스에만 씁니다.** 풀 리퀘스트와 CI는 릴리스 때만 있습니다. 릴리스 브랜치 `release/v{head}.{yearweek}.{n}` 하나, Linux·macOS·Windows에서 테스트와 빌드를 하는 CI 실행 한 번, 그리고 `v4`로 가는 릴리스 풀 리퀘스트 하나입니다.

호스트가 읽는 작업 흐름 원문은 [skills/moai/](skills/moai/SKILL.md)에 있습니다.

## 상태와 호환

| 항목 | v4 (Rust) | Go 3.x (`main` 브랜치) |
| --- | --- | --- |
| 언어 | Rust | Go |
| 명령 | `moai` | `moai` |
| 버전 | `4.<yearweek>.<n>` (릴리스 아직 없음) | 최신 릴리스 `v3.1.2` |
| 상태 폴더 | `.moai/`(새 프로젝트. 이전 빌드로 시작한 프로젝트는 `.moai-cli/`를 그대로 씀), `~/.moai/`(사용자. Go 세대 파일이 있거나 옮기기가 중간에 멈췄거나 쓸 수 없는 상태면 쓰기를 거절함) | `.moai/`, `~/.moai/` |
| 호스트 진입 | Claude Code의 `/moai <요청>`. `moai glm`은 같은 세션을 z.ai GLM에서 시작 | Claude Code의 `/moai` 명령 |

두 세대는 서로를 업데이트하지 않습니다. 둘 다 `.moai`라는 폴더를 쓸 수 있으므로, v4는 그 폴더에 무엇이든 바꾸기 전에 안의 마커 파일을 읽어 누구의 폴더인지 가립니다. 두 세대 모두 명령 이름이 `moai`이므로 `moai --version`으로 구별합니다. v4의 첫 줄은 `(rust)`로 끝나고 HeadVer 빌드 버전을 보여 줍니다. 개발 빌드는 예를 들어 `moai 4.2650.0-dev+105 (rust)`입니다.

버전은 [HeadVer](https://github.com/line/headver)를 따릅니다. `4`는 세대이고 `<yearweek>`는 빌드한 날의 ISO 주차입니다(`2650`은 2026년 50주). 개발 빌드는 `4.<yearweek>.0-dev+<빌드 번호>`입니다. 한 주의 릴리스는 `.0`부터 번호를 붙이고(`4.2650.0`, 다음은 `4.2650.1`), 각각 `release/v4.<yearweek>.<n>` 브랜치에서 만듭니다. Cargo 패키지 버전은 `4.0.0`이며 `moai --version`의 둘째 줄에 나옵니다.

**지원 플랫폼:** Apple silicon의 macOS(`aarch64-apple-darwin`), Linux x86_64(`x86_64-unknown-linux-gnu`), Windows x86_64(`x86_64-pc-windows-msvc`)입니다. Intel macOS와 Linux arm64는 지원하지 않으며, 설치 스크립트는 "Unsupported platform" 메시지를 내고 멈춥니다. CI는 릴리스 때만 돌고, 그때 세 플랫폼 모두에서 테스트하고 빌드합니다.

목표는 이 플랫폼들에서 쓰는 Claude Code입니다. 이것은 목표이지 지원 보증이 아닙니다. 호스트가 스킬을 읽는 종단 간 테스트는 아직 돌리지 않았습니다(`not_run`).

이 프로젝트의 문서는 이 저장소의 `docs-site/` 안 Astro 사이트입니다. `npm --prefix docs-site run build`로 빌드합니다. 공식 문서 주소는 https://adk.mo.ai.kr 이며, 첫 v4 릴리스 전까지는 Go 3.x 문서가 보입니다.

## 설치

### 릴리스로 설치 (v4 릴리스는 아직 없음)

트리에는 설치 스크립트 두 개가 있습니다. `install/install.sh`(macOS, Linux)와 `install/install.ps1`(Windows)입니다. 주소는 `https://adk.mo.ai.kr/install.sh`와 `https://adk.mo.ai.kr/install.ps1`이고, 한 줄 명령은 다음과 같습니다.

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

v4 릴리스는 아직 없습니다(2026-12-07에 `gh release list`가 보여 준 것은 Go 3.x 릴리스뿐입니다). 그래서 첫 릴리스가 게시되기 전까지 이 주소들은 Go 판 스크립트를 내려 줍니다. 스크립트가 하는 일과 옵션은 [install/README.md](install/README.md)에 있습니다.

### 이 머신에 이미 v3가 있을 때

PATH의 첫 `moai`가 v3이면 설치 스크립트가 질문을 두 번 하고, 질문마다 예라고 답하면 하게 될 일을 보여 줍니다. 첫 질문에 예라고 답하면 그 파일로 돌고 있는 v3 프로세스를 종료합니다(SIGTERM만 쓰며 SIGKILL은 쓰지 않습니다). 두 번째 질문에 예라고 답하면 Go 세대 `~/.moai`를 백업으로 옮기고 스킬과 에이전트를 설치합니다. 마지막으로 v3 파일을 그 폴더 안에서 `moai.v3-backup-<UTC>`로 바꿉니다. 지우는 것은 없고 이름 바꾸기를 되돌리는 한 줄 명령을 출력합니다. 아니요, 터미널 없음, 쓸 수 없는 폴더에서는 그 단계에서 아무것도 바꾸지 않고 정확한 명령만 출력합니다. Windows에서 `install.ps1`은 프로세스를 종료하지 않고 단계 순서도 다르며, 아직 Windows에서 실행해 보지 않았습니다. 자세한 내용은 아래 페이지에 있습니다. 단계와 다른 경로(v3 `moai update`)는 [v3.x에서 v4.x로 마이그레이션](https://adk.mo.ai.kr/ko/start/migrate-from-go/)에 있습니다.

### 소스에서 설치

지금 v4를 쓰려면 소스에서 빌드해야 합니다. 절차는 [CONTRIBUTING](CONTRIBUTING.md#build-and-install-the-binary-from-source)에 있습니다.

### z.ai GLM으로 비용 줄이기

> 💡 **z.ai GLM 추천**: [이 레퍼럴 링크](https://z.ai/subscribe?ic=1NDV03BGWU)로 z.ai에 가입하면 보너스 토큰을 받습니다. 이 레퍼럴 링크와 그로 얻는 레퍼럴 크레딧은 moai-adk 오픈소스 개발에 쓰입니다. 무료 모델(GLM-4.7-Flash, GLM-4.5-Flash)도 있으니 [z.ai 요금제](https://docs.z.ai/guides/overview/pricing)를 참고하세요.

## 첫 실행

설치 스크립트는 끝에 다음 단계를 이 순서로 출력합니다.

1. `moai update`는 MoAI 스킬과 에이전트를 설치합니다(무엇을 쓰는지 보여 주고 나서 묻습니다). 이 단계는 스킬이 아직 설치되지 않았을 때만 출력됩니다.
2. 프로젝트 폴더를 만들고 그 안으로 들어갑니다: `mkdir my-project && cd my-project`(Windows 스크립트는 `New-Item -ItemType Directory my-project; Set-Location my-project`를 출력합니다).
3. 그 폴더에서 `moai cc`(또는 `moai glm`, `-l`은 리더, `-a`는 에이전트를 시작합니다)로 세션을 시작한 뒤, 세션 안에서 `/moai project`로 프로젝트를 설정합니다.

그다음에는 프로젝트 루트에서 연 Claude Code 세션에 첫 요청을 자연어로 할 수 있습니다: `/moai 이 프로젝트를 읽고 설정해 줘`.

이 첫 실행 단계와 요청은 **아직 종단 간으로 테스트하지 않았습니다**(`not_run`, 테스트할 v4 릴리스가 아직 없습니다).

`moai --help`는 직접 쓰는 명령을 보여 줍니다. 스킬이 부르는 부품까지 모든 명령을 보려면 `help` 명령에 `--all` 옵션을 줍니다.

터미널에서 스킬과 에이전트까지 갖춰진 설치가 끝나거나, `moai update`가 최신 상태 또는 전부 적용으로 끝나면 마지막에 공식 문서 주소(https://adk.mo.ai.kr)와 GitHub star 안내가 나옵니다. 파이프 출력과 `--json` 출력에는 이 안내가 없습니다.

## MoAI 개선에 참여하기 (선택)

터미널에서는 설치 스크립트와 `moai update`가 참여할지 한 번 묻습니다(Enter는 예). 이때 보내는 것은 없습니다. 참여한 사용자의 터미널에서 `moai` 자체가 비정상 종료하면 가린 이슈 초안을 보여 줍니다. 초안에는 버전, 운영체제, 명령 이름, 소스 위치, 그리고 값·경로·이름을 가린 오류 한 줄이 들어갑니다. 그다음 보낼지 묻고, 기본값은 아니오입니다. 예라고 답하면 사용자의 `gh` 계정으로 공개 저장소 github.com/modu-ai/moai-adk에 올립니다. 로그인한 `gh`가 없으면 초안과 새 이슈 주소만 보여 줍니다. 같은 오류는 두 번 묻지 않습니다. CI, 파이프, Claude Code 세션에서는 묻지 않으며, `--yes`로 실행한 설치도 묻지 않습니다.

```sh
moai participation        # 지금 답 보기
moai participation off    # 참여 끄기 (`on`은 다시 참여)
```

## 사실 정리

- 이름: MoAI ADK (Agentic Development Kit)
- 저장소: https://github.com/modu-ai/moai-adk
- 라이선스: Apache-2.0 ([LICENSE](LICENSE))
- 구현 언어: Rust, 실행 파일 이름 `moai`
- 버전 형식: `4.<yearweek>.<n>` (HeadVer, v4 릴리스 아직 없음)
- 호스트: Claude Code, 같은 런처로 쓰는 z.ai GLM
- 플랫폼: macOS arm64, Linux x86_64, Windows x86_64
- 카드 장부: 로컬 카드(`moai card`)
- 릴리스: 브랜치 `release/v{head}.{yearweek}.{n}` 하나와 `v4`로 가는 풀 리퀘스트 하나. 머지 게이트는 `moai/audit` 커밋 상태이고, `audit-gate`가 풀 리퀘스트 head의 독립 리뷰를 읽어 올립니다
- 이전 세대: `main` 브랜치의 Go `moai` 3.x
- 웹사이트: https://adk.mo.ai.kr (첫 v4 릴리스 전까지는 Go 3.x 세대 문서)

## 자주 묻는 질문

**v4는 Go 3.x와 무엇이 다른가요?**
v4는 Rust로 새로 만든 세대이고, Claude Code용 공통 `moai` 스킬 하나를 둡니다. 카드 장부는 GitHub Issues가 아니라 로컬 카드이고, GitHub는 릴리스에만 씁니다. 상태는 `.moai/`와 `~/.moai/`에 둡니다. `~/.moai/`에 Go 3.x 파일이 있거나 옮기기가 중간에 멈췄거나 쓸 수 없는 상태면, 거기에 쓰려는 평범한 v4 명령은 거절하고 아무것도 쓰지 않으므로 Go 3.x 설정을 건드리지 않습니다.

**지금 바로 쓸 수 있나요?**
소스에서 빌드하고 코드와 문서를 읽을 수는 있습니다. v4 릴리스는 아직 없고 호스트 종단 간 테스트도 돌리지 않았습니다. 일상 작업에는 지금도 `main`의 Go 3.x가 안정적인 선택입니다.

**어떤 호스트가 필요한가요?**
직접 설치하는 Claude Code가 필요합니다. z.ai GLM은 같은 런처에서 `moai glm`으로 씁니다.

**내 홈 폴더의 파일을 바꾸나요?**
v4는 사용자 상태를 `~/.moai/`에 둡니다. 그 폴더에 Go 세대 파일이 있거나 옮기기가 중간에 멈췄거나 쓸 수 없는 상태면, 거기에 쓰려는 평범한 v4 명령은 거절하고 아무것도 쓰지 않습니다. 관리 파일을 만들거나 적용하는 명령(예: 프로젝트 설정, 호스트 설정, 훅, 스킬 복사)은 plan → apply 짝으로 나뉩니다. plan 단계는 아무것도 쓰지 않고, apply 단계는 plan 다이제스트가 없으면 실행을 거부합니다. 호스트의 스킬 폴더에 스킬을 설치하는 일도 이런 명시적 apply 단계 중 하나입니다. 참여 여부 답은 `~/.moai/config/participation.yaml`에 둡니다.

**어떻게 기여하나요?**
[CONTRIBUTING.md](CONTRIBUTING.md)를 읽어 주세요(영어). 메인테이너의 내부 카드·리뷰 절차를 따를 필요는 없습니다. 외부 풀 리퀘스트에는 메인테이너가 그 절차를 대신 처리합니다.

## 기여, 지원, 보안

- 기여하기: [CONTRIBUTING.md](CONTRIBUTING.md)
- 질문과 도움: [SUPPORT.md](SUPPORT.md)
- 취약점 비공개 신고: [SECURITY.md](SECURITY.md)
- 행동 강령: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) ([한국어 번역](https://www.contributor-covenant.org/ko/version/3/0/code_of_conduct/))

## Anthropic·Claude Code와의 관계

- MoAI ADK는 사용자가 직접 설치한 Claude Code를 실행합니다. Claude Code는 사용자의 Claude 계정이나 GLM 같은 다른 공급자에 연결해 씁니다.
- MoAI ADK는 Anthropic 제품이 아닙니다. Anthropic이 만들거나 보증한 도구가 아니며, Anthropic과 제휴 관계도 없습니다.
- Claude Code나 Anthropic의 이름과 로고를 자체 이름이나 로고로 쓰지 않습니다.
- Claude Code 실행 파일을 바꾸지 않고, Anthropic이 배포한 그대로 실행합니다.
- Claude 계정 자격 증명이나 세션 토큰을 요구하거나 저장하거나 전달하지 않습니다. 로그인은 Claude Code가 맡습니다. GLM 키처럼 사용자가 고른 공급자 키는 moai의 자체 키 보관소에 둡니다(`moai key-set glm`). `key-use`는 프로젝트를 이름 붙은 키에 묶고, `key-which`는 실행이 어느 키를 쓰는지 보여 주며, `key-list`는 저장된 키와 묶인 프로젝트를 보여 줍니다.

## 라이선스

Apache License 2.0. [LICENSE](LICENSE)를 보세요.
