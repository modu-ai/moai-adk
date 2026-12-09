---
title: Claude Code와 git 설정
description: MoAI가 Claude Code 설정, git 훅, HOME에 쓰는 관리 대상 조각입니다. 각 조각은 plan으로 미리 보고, plan에서 적용하고, 되돌릴 수 있습니다.
sidebar:
  order: 3
source_blob: "a162fb6519188a6e96e6130cf2ea91122ce1a76c"
---

MoAI는 호스트 설정을 조용히 고치지 않습니다. 프로젝트나 HOME에 설치하는 모든 것(설정 키, **훅**(호스트가 정해진 시점에 실행하는 작은 명령어), git 훅, `~/.claude`의 라우팅 규칙과 출력 스타일)은 관리 대상 조각이고, 모든 관리 대상 조각은 같은 방식으로 움직입니다. **plan**은 쓰기를 미리 보여 주기만 하고 아무것도 쓰지 않습니다. **apply**는 미리 본 내용 그대로, 미리보기의 다이제스트나 토큰이 있을 때만 씁니다. **revert**는 apply 한 번을 그 **receipt**(apply가 무엇을 발행했는지 남기는 기록)로 되돌립니다.

```mermaid
flowchart TD
    plan["plan 명령어<br/>모든 쓰기를 미리 보고<br/>아무것도 쓰지 않음"] --> apply["apply 명령어<br/>미리 본 집합만 씀<br/>plan 다이제스트나 토큰과 함께"]
    apply --> revert["revert 명령어<br/>apply 하나를 되돌림<br/>receipt로"]
```

조각은 쓰는 위치로 나뉩니다. 프로젝트 조각은 프로젝트의 `.claude/settings.json`과 `.git/hooks/`에, HOME 조각은 `~/.claude/`에 들어갑니다. 대부분의 apply는 `--permission-reference`를 받습니다. 쓰기의 근거가 된 사용자 승인을 기록하려고 넘기는 참조이며, 기록만 할 뿐 검증하지는 않습니다.

## 프로젝트 설정

### Claude Code 설정 키

`moai claude-settings-plan <project>`는 관리 대상 키(`outputStyle`, `statusLine`, `permissions`, `env`, `model`)를 프로젝트의 `.claude/settings.json`에 3-way 머지로 반영하는 내용을 미리 보여 줍니다. 다른 키를 지정한 요청은 거부됩니다. `--scope local`을 주면 같은 키를 `.claude/settings.local.json`에 대신 계획합니다. 연결된 워크트리의 세션을 위해 Claude Code가 함께 읽는 파일입니다. `--keep-owned`는 요청에 이름이 없는 MoAI 소유 키를 원래 소유한 값 그대로 두므로, 키 하나를 설정해도 다른 키가 사라지지 않습니다. `moai claude-settings-apply`가 미리 본 내용을 씁니다. 충돌이 있는 plan은 확인 토큰을 내놓습니다. 여러분이 확인하면 기존 파일을 설정 백업 폴더에 보관한 뒤 충돌하는 키를 교체합니다.

### 키 파일의 Read 거부 규칙

`moai secret-deny-plan <project>`는 Claude Code가 프로젝트의 키 파일에 접근하지 못하게 하는 `Read` 거부 규칙(일치하는 파일에 대한 Read 도구를 거부하는 권한 규칙)을 나열하고, `.claudeignore`의 항목도 규칙으로 보여 줍니다. 각 규칙에는 일치하는 파일과 들어갈 설정 파일이 함께 나옵니다. 파일은 이름으로만 일치시키고 열지 않습니다. 규칙은 `--pick <rule>`로 고르고(반복 가능), `--retire-claudeignore`를 주면 apply의 마지막 단계로 `.claudeignore`도 설정 백업 폴더로 옮깁니다. 지우지는 않습니다. `moai secret-deny-apply`는 고른 규칙만 `permissions.deny`에 추가합니다. 다른 키와 권한 항목은 그대로 두고, 원래 파일은 백업 폴더에 보관합니다.

### MoAI 훅 집합

`moai hooks-plan --host claude <project>`는 Claude Code용 MoAI 훅 집합을 미리 보고, `moai hooks-apply`는 미리보기의 다이제스트와 함께 그것을 씁니다. 이 집합은 호스트의 훅 이벤트를 MoAI 러너에 연결하며, 연결 대상은 도구 호출을 실행 전에 검사하는 **PreToolUse** 가드(금지 경로 검사가 그 일부입니다. [프로젝트 설정](/ko/workflow/project-setup/) 참고), 세션 시작 검사, observe와 검증 이벤트입니다. 설치된 설정이 호출하는 일은 내부 명령어 둘이 맡습니다. `moai hook-receipt`는 호스트의 훅 입력에서 receipt 한 줄을 기록하고, `moai hook-dispatch`는 MoAI 훅 업무 하나를 실행해 호스트의 네이티브 응답을 출력합니다. 직접 실행할 일은 거의 없습니다. `moai hooks-revert --receipt <id>`는 확인된 업데이트 하나가 적용한 훅 계층을 그 receipt로 되돌립니다.

알아 둘 업데이트 규칙이 하나 있습니다. `moai update`는 설치된 훅 집합을 다시 쓰지만, 훅이 없는 곳에는 설치하지 않습니다. 훅 집합을 이미 설치한 프로젝트는 `hooks-plan`과 `hooks-apply`(또는 `moai update`)를 다시 실행해 새 훅 집합을 받습니다.

### Git 훅

`moai git-hooks-plan <project>`는 MoAI가 `.git/hooks/`에서 관리하는 git 훅을 미리 봅니다. 해시 파일과 헤더로 식별한 Go 세대 훅은 은퇴시키고, 배포된 Rust 훅 텍스트는 비어 있는 이름에 설치하며, MoAI 표시가 없는 훅은 바이트 단위로 그대로 둡니다. `moai git-hooks-apply --confirm-git-hooks <token>`은 그 미리보기 내용을 그대로 수행합니다. 은퇴한 훅은 `.git/hooks/moai-retired-<stamp>/`로 옮기고 지우지 않습니다. `moai git-hooks-revert <stamp>`는 그 훅을 되돌리되, 덮어쓰는 것은 이 기능이 설치했거나 원래 없던 훅뿐입니다.

### Go 세대 정리

Go 세대 조각이 남아 있는 프로젝트를 정리하는 명령어 쌍이 둘 있습니다. `moai go-hooks-plan`과 `go-hooks-apply`는 `.claude/hooks/moai/*` 스크립트를 실행하는 훅 항목을 교체합니다(스크립트는 보관하고 지우지 않으며, 다른 도구의 항목이 있으면 plan이 막힙니다). `moai go-settings-plan`과 `go-settings-apply`는 `.claude/settings.json`에서 Go의 `.moai/` 참조를 정리합니다. Go 스크립트를 정확히 가리키는 상태 줄이나 plans 디렉터리는 정리하고, 한 글자라도 다른 값은 여러분의 것이므로 이름만 알려 줍니다. 각각 `revert`가 있습니다. 이 정리는 Go 세대에서 옮겨 가는 작업의 일부입니다. [Go 세대에서 옮기기](/ko/start/migrate-from-go/)를 참고하세요.

### AGENTS.local.md 머지

`moai agents-merge-plan`은 프로젝트의 `AGENTS.local.md` 텍스트를 `CLAUDE.local.md`에 머지하는 것을 미리 봅니다. `CLAUDE.local.md`는 Claude Code가 읽는 개인 파일로 git 밖에 둡니다. plan은 git이 그 파일을 무시하는지 보고하고, 무시하지 않으면 무시 줄을 제안합니다. 텍스트는 `CLAUDE.local.md`의 끝에 붙고 파일이 없으면 만들어지며, 자격 증명처럼 생긴 줄이 있으면 plan이 막힙니다. `moai agents-merge-apply`가 머지를 수행하고 `moai agents-merge-revert`가 되돌립니다. `AGENTS.md`나 `AGENTS.local.md`가 있는 프로젝트에서는 `--pick move`, `--pick leave`, `--pick remove-originals`가 대신 그 선택을 미리 보여 줍니다. 쓰는 모든 파일, 복사하는 텍스트, 거부되는 이유가 나옵니다. CLAUDE 파일이 둘 중 하나를 import하면 `move`의 미리보기는 지우는 파일과 줄도 나열합니다(`import-lines`). Go 세대 `CLAUDE.md`가 있으면 `remove-originals`나 `move`만 ready가 될 수 있고, 다른 선택은 모두 `blocked`로 나옵니다.

## HOME 설정

### 기본 에이전트

`moai agents-home-plan <home> <package> <agents>`는 MoAI 기본 에이전트 다섯 개(plan, research, impl, audit, docs. 워크플로가 단계를 맡기는 보조 세션)를 HOME의 호스트 에이전트 폴더(`~/.claude/agents`)에 설치하는 것을 미리 봅니다. 미리보기는 파일마다 create, update, unchanged, preserved(여러분이 고친 파일), conflict, remove_blocked 중 하나로 답합니다. `moai agents-home-apply`가 미리 본 집합을 설치하고 `moai agents-home-revert`가 설치 하나를 되돌립니다.

### 라우팅 규칙

`moai home-routing-plan <home> <package>`는 `~/.claude`에 있는 MoAI 라우팅 파일을 미리 봅니다. `~/.claude`는 런처가 이 파일을 두는 유일한 자리입니다. `rules/moai.md`와 흐름 규칙 `rules/moai-flow.md`(모든 세션이 moai 스킬을 가리키게 하는 두 규칙)는 함께 계획되며, 결과는 create, merge, unchanged, conflict 중 하나입니다. `CLAUDE.md`에 남은 이전 라우팅 블록은 `--remove-old-block`을 줄 때만 제거 대상으로 제안하고, 쓰지 않는 호스트 폴더는 이유와 함께 나열합니다. `moai home-routing-apply`가 미리 본 내용을 쓰고 `moai home-routing-revert`가 apply 하나를 되돌립니다.

### 출력 스타일

`moai home-style-plan <home> <package>`는 MoAI-Style **출력 스타일**(Claude Code가 답변에 적용하는 형식 규칙)을 미리 봅니다. Claude Code의 스타일 파일과 기본 `outputStyle`이 대상이며, 각각 create, merge, set, unchanged, conflict, skipped, blocked 중 하나로 나옵니다. `moai home-style-apply`가 쓰고 `moai home-style-revert`가 apply 하나를 되돌립니다.

## 상태 줄

`moai statusline`은 표준 입력의 세션 JSON으로 Claude Code 상태 줄을 그립니다. Claude Code가 이 명령어의 stdout을 그대로 보여 주기 때문에, JSON 봉투 대신 일반 텍스트를 출력하는 유일한 MoAI 명령어입니다. 항상 exit 0으로 끝납니다. 상태 줄에는 MoAI 버전 항목이 있고, `moai_version` 옵션으로 끌 수 있습니다. 모든 항목은 [상태 줄](/ko/reference/statusline/)에서 설명합니다.

## 훅 거부가 설정을 가리킬 때

훅 거부가 설정을 언급하면 HOME 상태 폴더의 훅 설정 파일 `~/.moai/hook-config.toml`을 가리킵니다. 이 머신에 예전 `~/.moai/config` 파일만 있으면, 거부 메시지가 그 파일에 설정을 쓰라고 안내합니다. 이 파일로 켜는 규칙(프로젝트 밖 쓰기, 공유 체크아웃 보호 등)은 [프로젝트 설정](/ko/workflow/project-setup/)에 나와 있습니다.

## 다음으로 볼 곳

[업데이트와 복구](/ko/setup/update/)는 이 조각들을 새로 고치는 방법을, [프로젝트 설정](/ko/workflow/project-setup/)은 훅 집합이 읽는 프로젝트 프로파일을 설명합니다.
