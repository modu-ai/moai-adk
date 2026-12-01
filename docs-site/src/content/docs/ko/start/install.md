---
title: 설치
description: 릴리스에서 또는 소스에서 MoAI ADK를 설치하고, 설치를 확인하고, 상태가 어디에 사는지 봅니다.
sidebar:
  order: 1
source_blob: "8b6c7bbad7a1edd4a06f1bfd93628ae2893ac07f"
---

MoAI는 `moai`라는 이름의 명령어 하나를 설치합니다. 이 페이지는 무엇이 필요한지, 설치하는 두 가지 방법, 설치를 확인하는 방법, 그리고 MoAI가 상태를 어디에 두는지를 다룹니다.

## 필요한 것

- **Git** — MoAI의 흐름은 git 저장소 안에서 동작합니다.
- **Claude Code 설치** — MoAI는 세션을 Claude Code에서 시작하며, Claude Code는 직접 설치하고 로그인합니다. z.ai GLM은 같은 런처(`moai glm`)를 통해 돌아갑니다.
- **[rustup](https://rustup.rs/)** — 소스에서 빌드할 때만 필요합니다. 툴체인 버전은 저장소의 `rust-toolchain.toml`에 고정되어 있습니다.

지원 플랫폼: Apple 실리콘 macOS, Linux x86_64, Windows x86_64. Intel macOS와 Linux arm64는 지원하지 않습니다 — 설치 스크립트는 무엇이든 내려받거나 쓰기 전에 "Unsupported platform" 메시지로 멈춥니다.

## 릴리스에서 설치

```sh
curl -fsSL https://adk.mo.ai.kr/install.sh | sh
```

Windows(PowerShell)에서는:

```powershell
irm https://adk.mo.ai.kr/install.ps1 | iex
```

Rust 릴리스는 아직 공개되지 않았으므로, 글을 쓰는 시점에 이 주소들은 Go 판의 설치 스크립트를 내어 줍니다. Rust 릴리스가 공개되기 전까지는 소스에서 빌드하세요(다음 절). 스크립트는 버전을 고정하는 `--version <V>`와 릴리스 후보(prerelease)도 받아들이는 `--channel rc`를 받습니다. 어느 스크립트도 PATH나 셸 프로파일을 고치지 않습니다: 실행 뒤에 `moai` 명령어가 PATH에 없으면 추가할 줄을 출력하고, 여러분이 직접 추가합니다.

## 소스에서 빌드

필요한 것: Git과 rustup. 빌드는 `moai`라는 이름의 바이너리 하나를 만듭니다.

```sh
git clone https://github.com/modu-ai/moai-adk.git
cd moai-adk
git checkout v2026.11.0
cargo build --release --locked
./target/release/moai --version
```

마지막 줄은 `moai 2026.11.0-rc.1 (rust)`를 출력해야 합니다. 만들어진 바이너리를 PATH가 닿는 곳에 두거나, 그때까지는 경로로 직접 실행하세요.

## 설치 확인

```sh
moai --version
```

첫 줄은 `moai <version> (rust)` 형태입니다 — 예: `moai 2026.11.0-rc.1 (rust)`. `(rust)`로 끝나는 것이 이 세대를, 같은 이름의 명령어를 설치하는 MoAI의 Go 판과 구별해 줍니다. 다른 `moai`가 PATH에서 먼저 잡히거나 아무것도 설치되어 있지 않으면, 스킬은 잘못된 바이너리로 실행하는 대신 멈추고 그 사실을 말합니다.

`moai install-inspect`는 설치된 MoAI 바이너리들을 보여 줍니다: 이 머신의 어느 자리에 어느 버전이 있는지, 어느 사용자 상태 폴더를 쓰는지입니다.

## moai update가 설치하는 것

`moai update`는 발견한 Claude Code에 `moai` 스킬(워크플로를 돌리기 위해 Claude Code가 읽어 들이는 지침 패키지)과 기본 에이전트(워크플로가 단계를 넘겨주는 보조 세션)를 설치합니다. 무엇을 쓰려는지 보여 준 다음에 묻고, 예라고 답해야만 씁니다. 호스트 설정 파일 안의 MoAI 절도 그 쓰기의 일부입니다. 이미 모두 설치되어 최신이면 그렇게 말합니다. 갱신 명령어와 복구 도구는 [업데이트와 복구](/ko/setup/update/)에 있습니다.

## 상태가 사는 곳

**상태**는 MoAI가 기록과 설정을 두는 폴더입니다. 일반 `moai` 명령어는 프로젝트 상태를 프로젝트의 `.moai/` 폴더에, 사용자 상태를 홈의 `.moai/` 폴더(`~/.moai/`)에 둡니다. 릴리스 설치는 각 버전을 `~/.moai/versions/<version>/bin/moai`에 두고 `moai` 명령어를 `~/.moai/path`에서 링크하므로, 여러 버전이 나란히 있을 수 있고 갱신은 링크 하나만 갈아끼웁니다. 관리 파일을 쓰게 되는 명령어 — 호스트 설정, 훅(호스트가 정해진 시점에 실행하는 작은 스크립트), 스킬 사본 — 는 먼저 쓰기 계획을 보여 주고 여러분이 확인한 계획만 적용합니다.

## 설치 보조 명령어

- `moai install-inspect` — 설치된 MoAI 바이너리를 보여 줍니다.
- `moai bin-names-plan` — 이 빌드의 버전 폴더 안의 `moai` 파일을 미리 봅니다. 이름이 바뀌기 전에 설치된 버전은 `moai-cli`라는 파일 이름을 유지합니다. 플랜은 이 빌드의 폴더가 어느 이름을 가지는지 알려 주고, `moai bin-names-apply`가 미리 본 `moai` 링크를 만들어 두 이름이 같은 바이너리를 가리키게 합니다. 이 빌드 자신의 버전 폴더만 건드립니다 — PATH, 셸 파일, 머신의 다른 `moai`는 절대 쓰지 않습니다.
- `moai build-number` — 다음 설치 빌드 번호를 나눠 줍니다. 개발 빌드는 `{head}.{yearweek}.{build}`로 버전을 매기고, 이 명령어는 `~/.moai/projects/` 아래 로그에 락을 걸고 다음 번호를 덧붙이므로 두 빌드가 같은 번호를 가져가는 일이 없습니다.

## 세션 시작

`moai cc`는 Claude Code 세션을 시작하고 `moai glm`은 z.ai GLM 세션을 시작합니다. 런처는 `--model`, `--effort`, `--name`, `--permissions` 같은 옵션을 받고, `--dry-run`은 아무것도 시작하지 않고 시작할 명령어를 JSON으로 출력합니다. 전체 옵션 목록과 세션 역할은 [세션](/ko/setup/sessions/)에, 첫 세션의 순서는 [첫 실행](/ko/start/first-run/)에 있습니다.
