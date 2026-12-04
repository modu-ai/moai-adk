---
title: Claude Code와 git 설정
description: MoAI가 Claude Code 설정과 git 훅, HOME에 쓰는 관리 조각들. 각각 plan으로 미리 보고, plan에서 적용하고, 되돌릴 수 있습니다.
sidebar:
  order: 3
source_blob: "6a9841f8d920d69ae54a4253021d094ca7e9d55e"
---

MoAI는 여러분의 호스트 설정을 조용히 고치지 않습니다. 프로젝트나 HOME에 설치하는 모든 것(설정 키, **훅**(호스트가 정해진 시점에 실행하는 작은 명령어), git 훅, `~/.claude` 안의 라우팅 규칙과 출력 스타일)은 관리 조각이고, 모든 관리 조각은 같은 형태를 따릅니다. **plan**이 쓰기를 미리 보고 아무것도 쓰지 않습니다. **apply**는 정확히 미리 본 집합을, 미리보기의 다이제스트나 토큰과 함께만 씁니다. **revert**는 하나의 apply를, 그 **리시트**(apply가 무엇을 발행했는지 쓰는 기록)에서 되돌립니다.

```mermaid
flowchart TD
    plan["plan 명령어<br/>모든 쓰기를 미리 보고,<br/>아무것도 쓰지 않음"] --> apply["apply 명령어<br/>미리 본 집합만 씀,<br/>plan 다이제스트나 토큰과 함께"]
    apply --> revert["revert 명령어<br/>하나의 apply를,<br/>리시트에서 되돌림"]
```

조각은 어디에 쓰는지로 나뉩니다. 프로젝트 조각은 프로젝트의 `.claude/settings.json`과 `.git/hooks/`로, HOME 조각은 `~/.claude/`로 갑니다. 대부분의 apply는 `--permission-reference`를 받습니다. 여러분이 공급하는, 그 쓰기 뒤의 사용자 승인을 기록하는 참조입니다. 기록될 뿐 검증되지는 않습니다.

## 프로젝트 설정

### Claude Code 설정 키

`moai claude-settings-plan <project>`는 관리 키들(`outputStyle`, `statusLine`, `permissions`, `env`, `model`)의 3방향 머지를 프로젝트의 `.claude/settings.json`에 미리 봅니다. 다른 키를 이름 대는 요청은 거부됩니다. `--scope local`은 같은 키들을 대신 `.claude/settings.local.json`에 계획합니다(링크된 워크트리의 세션을 위해 Claude Code가 함께 읽는 파일). `--keep-owned`은 이름 대지 않은 MoAI 소유 키를 소유 값을 유지하게 해, 키 하나를 설정하는 것이 다른 키를 떨어뜨리지 않습니다. `moai claude-settings-apply`가 미리 본 것을 씁니다. 충돌 plan은 확인 토큰을 내놓는데, 그것이 기존 파일을 설정 백업 폴더에 보관하고 여러분이 확인한 뒤 충돌 키들을 교체하게 합니다.

### 키 파일의 Read 거부 규칙

`moai secret-deny-plan <project>`는 Claude Code를 프로젝트의 키 파일에서 멀어지게 할 `Read` 거부 규칙(일치하는 파일에 Read 도구를 거부하는 권한 규칙)을 나열하고, `.claudeignore`의 항목도 규칙으로 들입니다. 각각 어떤 파일과 일치하는지, 어느 설정 파일로 갈지와 함께. 파일은 이름으로만 일치시키고 절대 열지 않습니다. 규칙은 `--pick <rule>`로 고릅니다(반복 가능). `--retire-claudeignore`는 apply의 마지막 단계로 `.claudeignore`까지 설정 백업 폴더로 옮깁니다. 지우는 일은 없습니다. `moai secret-deny-apply`는 고른 규칙만 `permissions.deny`에 더합니다. 다른 모든 키와 권한 항목은 남고, 원본 파일은 백업 폴더에 보관됩니다.

### MoAI 훅 집합

`moai hooks-plan --host claude <project>`가 Claude Code용 MoAI 훅 집합을 미리 보고, `moai hooks-apply`가 미리보기의 다이제스트와 함께 씁니다. 그 집합은 호스트의 훅 이벤트를 MoAI 러너에 연결합니다. 도구 호출을 실행 전에 검사하는 **PreToolUse** 가드(금지 경로 검사가 그 일부입니다. [프로젝트 설정](/ko/workflow/project-setup/) 참고), 세션 시작 검사, 그리고 observe와 검증 이벤트입니다. 설치된 설정이 부르는 내부 작업을 하는 명령어가 둘 있습니다. `moai hook-receipt`는 호스트의 훅 입력에서 리시트 줄 하나를 기록하고, `moai hook-dispatch`는 MoAI 훅 의무 하나를 돌려 호스트의 네이티브 답을 출력합니다. 둘 다 손으로 직접 돌릴 일은 거의 없습니다. `moai hooks-revert --receipt <id>`는 확인된 갱신 하나가 적용한 훅 층을 그 리시트에서 되돌립니다.

알아 둘 갱신 규칙 하나. `moai update`는 설치된 훅 집합을 다시 쓰지만, 훅이 없는 곳에 설치하지는 않습니다. 집합을 일찍 설치한 프로젝트가 더 새로운 커버리지를 받으려면 `hooks-plan`과 `hooks-apply`(또는 `moai update`)를 다시 돌립니다. 그 다시 쓰기가 없으면 훅은 `Read`, `Grep`, `Glob` 호출을 지켜 보지 않습니다.

### Git 훅

`moai git-hooks-plan <project>`는 MoAI가 `.git/hooks/`에서 관리하는 git 훅을 미리 봅니다. 해시 파일과 헤더로 알아보는 Go 세대 훅은 은퇴하고, 출시된 Rust 훅 텍스트가 빈 이름에 설치되며, MoAI 표시가 없는 모든 훅은 바이트 단위로 유지됩니다. `moai git-hooks-apply --confirm-git-hooks <token>`이 정확히 그 미리보기를 수행합니다. 은퇴한 훅은 `.git/hooks/moai-retired-<stamp>/`로 옮겨지고, 지워지지는 않습니다. `moai git-hooks-revert <stamp>`가 되돌려 놓습니다(이 기능이 설치했거나 원래 없던 훅에만 적용합니다).

### Go 시대의 정리

아직 Go 세대 조각을 실은 프로젝트를 치우는 쌍이 둘 있습니다. `moai go-hooks-plan`과 `go-hooks-apply`는 `.claude/hooks/moai/*` 스크립트를 실행하는 훅 항목을 교체하고(스크립트는 보관되고 지워지지 않습니다. 다른 도구의 항목은 plan을 막습니다), `moai go-settings-plan`과 `go-settings-apply`는 Go의 `.moai/` 참조를 `.claude/settings.json`에서 치웁니다. Go 스크립트를 정확히 가리키는 상태 줄이나 plans 디렉터리는 카고, 한 글자라도 다른 값은 여러분의 것이므로 이름만 대고 넘어갑니다. 각각의 `revert`가 있습니다. 이것들은 Go 세대에서 옮겨 오는 일에 속합니다. [Go 세대에서 옮기기](/ko/start/migrate-from-go/) 참고.

### AGENTS.local.md 머지

`moai agents-merge-plan`은 프로젝트 `AGENTS.local.md`의 텍스트를 `CLAUDE.local.md`(Claude Code가 읽는 개인 파일로, git 밖에 둡니다. plan은 git이 그것을 무시하는지 보고하고, 무시하지 않으면 무시 줄을 제안합니다)로 머지하는 것을 미리 봅니다. 텍스트는 `CLAUDE.local.md`의 끝에 안착하고, 없으면 만들어지며, 자격 증명 모양의 줄은 plan을 막습니다. `moai agents-merge-apply`가 머지를 수행하고 `moai agents-merge-revert`가 되돌립니다. `AGENTS.md`나 `AGENTS.local.md`를 가진 프로젝트에는 `--pick move`, `--pick leave`, `--pick remove-originals`가 그 대신 그 선택을 미리 봅니다: 쓰는 모든 파일, 복사하는 텍스트, 거부되는 이유들. 어느 CLAUDE 파일이 그들 중 하나를 임포트하면 `move`의 미리보기는 지우는 파일과 줄까지 나열합니다(`import-lines`). Go 세대 `CLAUDE.md` 옆에서는 `remove-originals`나 `move`만 ready가 될 수 있고 나머지 선택은 모두 `blocked`로 읽힙니다.

## HOME 설정

### 기본 에이전트

`moai agents-home-plan <home> <package> <agents>`는 다섯 기본 MoAI 에이전트(plan, research, impl, audit, docs. 워크플로가 단계를 넘겨주는 보조 세션)를 HOME의 호스트 에이전트 폴더(`~/.claude/agents`)에 설치하는 것을 미리 봅니다. 미리보기는 파일마다 답합니다. create, update, unchanged, preserved(여러분의 편집), conflict, remove_blocked. `moai agents-home-apply`가 미리 본 집합을 설치하고 `moai agents-home-revert`가 하나의 설치를 되돌립니다.

### 라우팅 규칙

`moai home-routing-plan <home> <package>`는 `~/.claude` 안의 MoAI 라우팅 파일을 미리 봅니다. 런처가 그들을 두는 유일한 자리입니다. `rules/moai.md`와 흐름 규칙 `rules/moai-flow.md`(모든 세션을 moai 스킬로 가리키는 두 규칙)는 함께 계획됩니다: create, merge, unchanged, conflict. `CLAUDE.md` 안에 남아 있는 이전 라우팅 블록은 `--remove-old-block`과 함께일 때만 제거로 제안되고, 쓰지 않는 호스트 폴더마다 이유가 나열됩니다. `moai home-routing-apply`가 미리 본 것을 쓰고, `moai home-routing-revert`가 하나의 apply를 되돌립니다.

### 출력 스타일

`moai home-style-plan <home> <package>`는 MoAI-Style **출력 스타일**(Claude Code가 답에 적용하는 포매팅 규칙)을 미리 봅니다. Claude Code의 스타일 파일과 그 기본 `outputStyle`로, 각각 create, merge, set, unchanged, conflict, skipped, blocked입니다. `moai home-style-apply`가 쓰고, `moai home-style-revert`가 하나의 apply를 되돌립니다.

## 상태 줄

`moai statusline`은 표준 입력의 세션 JSON에서 Claude Code 상태 줄을 그립니다. JSON 봉투 대신 날 텍스트를 출력하는 유일한 MoAI 명령어입니다. Claude Code가 그 stdout을 있는 그대로 보여 주기 때문입니다. 항상 exit 0으로 끝납니다. 두 번째 줄이 MoAI 항목을 보여 주고, 프로젝트의 적용 세대가 설치된 빌드보다 오래되면 그 항목은 `🗿 <build> (🔄 need update!)`로 읽힙니다. `moai update`를 적용하면 빌드를 다시 기록하고 표시가 사라집니다. 줄이 폭을 넘기면 표시는 MoAI 버전과 함께 떨어지고, `statusline.yaml`의 `moai_version` 옵션이 꺼져 있으면 둘 다 사라집니다. 이 세대가 한 번도 적용한 적 없는 프로젝트와 Go 세대 프로젝트는 이전 표시를 유지합니다. 세 줄의 기호와 숫자 하나하나의 뜻은 [상태 줄](/ko/reference/statusline/)에 있습니다.

## 훅 거부가 설정을 청할 때

설정을 이름 대는 훅 거부는 HOME 상태 폴더의 훅 설정 파일을 가리킵니다. `~/.moai/hook-config.toml`. 머신에 오래된 `~/.moai/config` 파일만 있으면 거부는 대신 그곳에 설정을 쓰라고 말합니다. 이 파일이 켜는 규칙들(프로젝트 밖 쓰기, 공유 체크아웃 보호와 그 친구들)은 [프로젝트 설정](/ko/workflow/project-setup/)에 나열되어 있습니다.

## 다음으로 볼 곳

[업데이트와 복구](/ko/setup/update/)는 이 조각들을 새로 고치는 갱신이고, [프로젝트 설정](/ko/workflow/project-setup/)은 훅 집합이 읽는 프로젝트 프로파일입니다.
