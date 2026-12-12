---
title: 설치
description: moai 바이너리를 얻는다 — 오늘은 소스에서 빌드, 첫 v4 릴리스 뒤에는 설치 스크립트 — 이어서 설치를 확인하고 상태가 놓이는 곳을 본다.
sidebar:
  order: 1
source_blob: "1920713609b65cfcf4349effd6ad446bc3d3c569"
---

MoAI는 `moai`라는 이름의 명령 하나를 설치한다. Claude Code 설치도 필요하다. MoAI는 세션을 Claude Code에서 시작하며, Claude Code는 직접 설치하고 로그인한다. z.ai GLM은 같은 런처(`moai glm`)로 돌린다.

## 오늘의 설치: 소스에서 빌드

공개된 v4 릴리스는 아직 없다. 공개된 최신 릴리스는 여전히 Go 판 `v3.1.2`다(`gh release list`, 2026-12-09에 읽음. `v3.1.3`은 Draft 릴리스로만 존재한다). 첫 v4 릴리스 전까지는 Git과 [rustup](https://rustup.rs/)으로 소스에서 빌드한다. 절차는 v4 브랜치의 `CONTRIBUTING.md`, "Build and install the binary from source" 절에 있다 — 저장소([github.com/modu-ai/moai-adk](https://github.com/modu-ai/moai-adk))를 클론하고, `v4`를 체크아웃하고, `cargo build --release --locked`을 실행한다.

빌드는 `moai`라는 이름의 바이너리 하나를 만든다. PATH에 두거나 경로로 직접 실행한다.

대상은 Apple 실리콘 macOS, Linux x86_64, Windows x86_64다. Intel macOS와 Linux arm64는 지원하지 않는다 — 설치 스크립트는 이 두 플랫폼에서 내려받기나 쓰기 전에 "Unsupported platform" 메시지로 멈춘다. 릴리스에서 Claude Code가 스킬을 불러오는 종단 간 테스트는 아직 실행된 적이 없다(`not_run`). 그러므로 이 목록은 보증이 아니라 대상 목록으로 읽는다.

## 릴리스에서 설치 (첫 v4 릴리스 이후)

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

Windows(PowerShell):

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

오늘 이 두 주소는 아직 Go 판의 설치 스크립트를 내어 준다(첫 주소 뒤의 파일은 "MoAI-ADK Go Edition Installer"로 열린다. 2026-12-09에 읽음). 그러므로 v4를 얻으려고 실행하지 않는다. 주소 뒤의 파일들이 교체되면, 스크립트는 이렇게 동작한다.

- 릴리스 아카이브와 그 체크섬을 내려받아 다이제스트를 검사한다. 다이제스트가 없거나 다르면 임시 폴더 밖에는 아무것도 쓰지 않은 채 설치가 멈춘다.
- 바이너리를 `~/.moai/versions/<version>/bin/moai`에 두고 `moai` 명령을 `~/.moai/path`에서 링크한다. 버전이 나란히 놓이고, 업그레이드는 링크 하나만 교체한다.
- PATH나 셸 프로파일을 절대 고치지 않는다. 실행 뒤에 `moai`가 PATH에 없으면 추가할 줄을 출력하고, 추가는 직접 한다.
- 발견한 Claude Code에 `moai` 스킬과 기본 에이전트를 설치할지 제안한다. 무엇을 쓸지 보여 주고 먼저 묻는다.

옵션: `--version <V>`는 버전을 고정하고, `--install-dir <D>`는 링크의 폴더를 정하고, `--language <code>`는 대화 언어를 정하고, `--yes`는 질문에 답한다. 전체 목록은 `install/README.md`에 있다.

## 설치 확인

```sh
moai --version
```

첫 줄은 `moai <version> (rust)` 형태다. 예: `moai 4.2650.0-dev+110 (rust)`. 버전은 HeadVer를 따른다. `4`는 세대이고, `{yearweek}`는 빌드 UTC 날짜의 ISO 주를 네 자리로 쓴 값이다. 개발 빌드는 `4.<yearweek>.<serial>-dev+<build>`(`<serial>`은 그 주의 다음 릴리스 번호이고 아직 없으면 0), 릴리스는 `4.<yearweek>.<n>`이고, `n`은 헤드와 주마다 `.0`부터 센다. 끝의 `(rust)`가 이 세대를 Go 판과 구별한다. Go 판은 같은 이름의 명령을 설치한다.

`moai install-inspect`는 설치된 MoAI 바이너리를 나열한다. 이 머신의 어느 자리에 어느 버전이 있는지.

## `moai update`

`moai update`는 발견한 Claude Code에 `moai` 스킬과 기본 에이전트를 설치한다. 쓰려는 것을 먼저 보여 주고 묻는다. 예라고 답해야만 쓴다. 터미널에서는 MoAI 개선에 참여할지도 한 번 묻고, 설치나 업데이트가 끝나면 문서 주소(https://adk.mo.ai.kr)와 GitHub star 요청으로 닫는다. 자세한 것과 복구 명령은 [업데이트](/ko/setup/update/)에 있다.

## 상태가 놓이는 곳

프로젝트 상태는 프로젝트의 `.moai/` 폴더에, 사용자 상태는 `~/.moai/`에 둔다. 관리 파일(호스트 설정, 훅, 스킬 사본)을 쓰려는 명령은 먼저 쓰기 계획을 보여 준다. 일반 v4 명령은 Go 세대 마커 파일이 들어 있는 `.moai/` 폴더에 쓰려고 하면 거부하고 아무것도 쓰지 않는다. 그런 폴더를 옮기는 방법은 [v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/)이 다룬다.

## 세션 시작

`moai cc`는 Claude Code 세션을 시작하고, `moai glm`은 z.ai GLM 세션을 시작한다. 실행 옵션은 [세션](/ko/setup/sessions/)에, 첫 세션의 순서는 [첫 실행](/ko/start/first-run/)에 있다.
