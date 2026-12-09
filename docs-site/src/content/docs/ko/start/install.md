---
title: 설치
description: 오늘은 소스에서 MoAI ADK v4를 빌드하는 방법, 첫 v4 릴리스 이후 설치 스크립트가 하는 일, 설치 확인 방법, 상태가 놓이는 곳을 설명합니다.
sidebar:
  order: 1
source_blob: "db89dba1e86cc05add23de3079b2e2d5e99d6893"
---

MoAI는 `moai`라는 이름의 명령어 하나를 설치합니다. 이 페이지는 그 명령어를 얻는 방법, 설치를 확인하는 방법, MoAI가 상태를 어디에 두는지를 설명합니다.

Claude Code가 필요합니다. MoAI 세션은 Claude Code에서 시작하며, Claude Code는 직접 설치하고 로그인해야 합니다. z.ai GLM은 같은 런처(`moai glm`)로 실행합니다.

지원 플랫폼은 Apple 실리콘 macOS, Linux x86_64, Windows x86_64입니다. Intel macOS와 Linux arm64는 지원하지 않으며, 설치 스크립트는 이 플랫폼에서 내려받기나 쓰기를 하기 전에 "Unsupported platform" 메시지를 출력하고 멈춥니다. 릴리스에서 Claude Code가 스킬을 불러오는 과정을 처음부터 끝까지 확인하는 테스트는 아직 실행하지 않았으므로(`not_run`), 이 플랫폼 목록은 보증이 아니라 대상 목록으로 읽어 주세요.

## 오늘의 설치: 소스에서 빌드

공개된 v4 릴리스는 아직 없습니다. 공개된 최신 릴리스는 여전히 Go 판인 `v3.1.2`입니다(2026-12-07에 확인). 첫 v4 릴리스 전까지 MoAI v4는 Git, [rustup](https://rustup.rs/), `cargo build --release --locked`로 소스에서 빌드합니다. 절차는 저장소 v4 브랜치의 `CONTRIBUTING.md`, "Build and install the binary from source" 절에 있습니다. 빌드는 `moai`라는 이름의 바이너리 하나를 만듭니다. 이 바이너리를 PATH에 두거나 경로로 직접 실행하세요.

## 릴리스에서 설치 (첫 v4 릴리스 이후)

저장소의 `install/` 폴더에 설치 스크립트가 둘 있습니다.

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

Windows(PowerShell)에서는 다음과 같습니다.

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

첫 v4 릴리스 전까지 이 두 주소는 여전히 Go 판의 스크립트를 내어 주므로, v4를 얻으려고 실행하지 마세요. 주소가 가리키는 파일이 교체된 뒤에는 스크립트가 다음을 합니다.

- `moai-adk-v<version>`이라는 이름의 릴리스에서 `moai-<target>.tar.xz`(Windows는 `.zip`)와 `.sha256` 파일을 내려받고 다이제스트를 확인합니다. 다이제스트가 없거나 다르면 임시 폴더 밖에는 아무것도 쓰지 않은 상태에서 설치를 멈춥니다.
- 바이너리를 `~/.moai/versions/<version>/bin/moai`에 두고 `moai` 명령어를 `~/.moai/path`에서 링크하므로, 여러 버전이 나란히 있을 수 있고 업그레이드는 링크 하나만 교체합니다.
- PATH나 셸 프로파일을 절대 고치지 않습니다. 실행 뒤에 `moai` 명령어가 PATH에 없으면 추가할 줄을 출력하며, 추가는 직접 합니다.
- 발견한 Claude Code에 `moai` 스킬과 기본 에이전트를 설치할지 제안합니다. 무엇을 쓸지 보여 주고 먼저 묻습니다.

옵션: `--version <V>`는 버전을 고정하고, `--install-dir <D>`는 `moai` 링크가 놓일 폴더를 정합니다. `--language <code>`는 대화 언어를 정하고, `--yes`는 질문 없이 스킬과 에이전트 설치에 동의합니다. 전체 목록은 `install/README.md`에 있습니다.

## 설치 확인

```sh
moai --version
```

첫 줄은 `moai <version> (rust)` 형태입니다. 개발 빌드는 예를 들어 `moai 4.2650.0-dev+105 (rust)`를 출력합니다. 버전은 HeadVer를 따릅니다. `4`는 세대이고, `{yearweek}`는 빌드한 날의 ISO 주 연도와 주 번호를 네 자리로 쓴 값입니다(2026년 50주는 `2650`). 개발 빌드는 `4.<yearweek>.0-dev+<빌드 번호>`입니다. 릴리스는 `4.<yearweek>.<n>`이며, 한 주의 릴리스는 `.0`부터 번호를 매깁니다. Cargo 패키지 버전은 `4.0.0`이고 `moai --version`의 둘째 줄에 나옵니다. 끝의 `(rust)`로 이 세대와, 같은 이름의 명령어를 설치하는 MoAI의 Go 판을 구별합니다. 다른 `moai`가 PATH에서 먼저 잡히거나 아무것도 설치되어 있지 않으면, 스킬은 잘못된 바이너리로 실행하는 대신 멈추고 그 사실을 알립니다.

`moai install-inspect`는 설치된 MoAI 바이너리를 보여 줍니다. 이 머신의 어디에 어느 버전이 있는지, 어느 사용자 상태 폴더를 쓰는지 알 수 있습니다.

## moai update가 설치하는 것

`moai update`는 발견한 Claude Code에 `moai` 스킬(Claude Code가 워크플로를 실행하려고 불러오는 지침 패키지)과 기본 에이전트(워크플로가 단계를 넘겨주는 보조 세션)를 설치합니다. 쓰기 전에 무엇을 쓸지 보여 주고 묻습니다. 예라고 답해야만 씁니다. 호스트 설정 파일 안의 MoAI 섹션도 이 쓰기에 포함됩니다. 이미 모두 설치되어 있고 최신이면 그렇다고 알려 줍니다. 갱신 명령어와 복구 도구는 [업데이트와 복구](/ko/setup/update/)에 있습니다.

터미널에서는 설치 스크립트와 `moai update`가 MoAI 개선에 참여할지 한 번 묻고, 설치나 업데이트가 정상적으로 끝나면 마지막에 공식 문서 주소(https://adk.mo.ai.kr)와 GitHub star 요청이 나옵니다. 두 가지 모두 [업데이트와 복구](/ko/setup/update/#설치나-업데이트가-끝날-때)에 설명합니다.

## 상태가 놓이는 곳

**상태**는 MoAI가 기록과 설정을 두는 폴더입니다. 일반 `moai` 명령어는 프로젝트 상태를 프로젝트의 `.moai/` 폴더에, 사용자 상태를 홈의 `.moai/` 폴더(`~/.moai/`)에 둡니다. 관리 파일(호스트 설정, 훅, 스킬 사본. 훅은 호스트가 정해진 시점에 실행하는 작은 스크립트)을 쓰려는 명령어는 먼저 쓰기 계획을 보여 주고, 확인한 계획만 적용합니다.

Go 판도 같은 이름의 폴더를 쓸 수 있습니다. v4는 `.moai/` 폴더 안의 마커 파일을 읽어 누구의 폴더인지 판단하고, Go 판 파일이 들어 있는 폴더에 쓰려는 일반 v4 명령어는 실행을 거부하고 아무것도 쓰지 않습니다. 그런 폴더를 옮기는 방법은 [v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/)에 있습니다.

## 설치 보조 명령어

- `moai install-inspect`: 설치된 MoAI 바이너리를 보여 줍니다.
- `moai build-number`: 다음 설치 빌드 번호를 발급합니다. 개발 빌드는 `{head}.{yearweek}.0-dev+{build}`로 버전을 매깁니다. `moai build-number next`는 이전에 기록한 어떤 번호보다 큰 새 번호 하나를 기록하므로 두 빌드가 같은 번호를 쓰는 일이 없고, `moai build-number show`는 아무것도 쓰지 않고 번호를 읽습니다.

## 세션 시작

`moai cc`는 Claude Code 세션을 시작하고 `moai glm`은 z.ai GLM 세션을 시작합니다. 런처는 `--model`, `--effort`, `--name`, `--permissions` 같은 옵션을 받고, `--dry-run`은 아무것도 시작하지 않고 시작할 명령어를 JSON으로 출력합니다. 전체 옵션 목록과 세션 역할은 [세션](/ko/setup/sessions/)에, 첫 세션의 순서는 [첫 실행](/ko/start/first-run/)에 있습니다.
