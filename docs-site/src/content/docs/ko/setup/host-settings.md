---
title: Claude Code와 git 설정
description: MoAI가 Claude Code 설정, git 훅, HOME에 쓰는 관리 대상 조각입니다. 각 조각은 plan으로 미리 보고, plan에서 적용하며, 되돌릴 수 있습니다.
sidebar:
  order: 3
source_blob: "5dc64ce219e19c09ce7798057736e5d3e0546522"
---

MoAI는 호스트 설정을 조용히 고치지 않습니다. 프로젝트나 HOME에 설치하는 모든 것(설정 키, **훅**(호스트가 정해진 시점에 실행하는 작은 명령어), git 훅, `~/.claude`의 라우팅 규칙과 출력 스타일)은 관리 대상 조각이며, 모든 관리 대상 조각은 같은 방식으로 움직입니다. **plan**은 쓰기를 미리 보여 주고 아무것도 쓰지 않고, **apply**는 미리 본 집합만을 미리보기의 다이제스트나 토큰과 함께 쓰며, **revert**는 apply 한 번을 그 **receipt**(apply가 무엇을 게시했는지 남기는 기록)로 되돌립니다. 프로젝트 조각은 프로젝트의 `.claude/settings.json`과 `.git/hooks/`에, HOME 조각은 `~/.claude/`에 들어갑니다. 대부분의 apply는 `--permission-reference`를 받습니다. 쓰기의 근거가 된 사용자 승인을 기록하려고 여러분이 넘기는 참조이며, 기록만 할 뿐 검증하지는 않습니다.

```mermaid
flowchart TD
    plan["plan 명령어<br/>모든 쓰기를 미리 보고<br/>아무것도 쓰지 않음"] --> apply["apply 명령어<br/>미리 본 집합만 씀<br/>plan 다이제스트나 토큰과 함께"]
    apply --> revert["revert 명령어<br/>apply 하나를 되돌림<br/>receipt로"]
```

## 프로젝트 설정

### Claude Code 설정 키와 거부 규칙

`moai claude-settings-plan <project>`는 관리 대상 키(`outputStyle`, `statusLine`, `permissions`, `env`, `model`)를 프로젝트의 `.claude/settings.json`에 3-way 머지하는 내용을 미리 보여 줍니다. 다른 키를 지정한 요청은 거부됩니다. `--scope local`은 같은 키를 대신 `.claude/settings.local.json`에 계획합니다(연결된 워크트리의 세션을 위해 Claude Code가 함께 읽는 파일). `--keep-owned`는 이름 없는 MoAI 소유 키를 소유한 값 그대로 두므로 키 하나를 설정해도 다른 키가 사라지지 않습니다. `moai claude-settings-apply`가 미리보기를 씁니다. 충돌이 있는 plan은 확인 토큰을 제안하며, 확인하면 기존 파일을 설정 백업 폴더에 보관한 뒤 충돌하는 키를 교체합니다.

`moai secret-deny-plan <project>`는 Claude Code가 프로젝트의 키 파일에 접근하지 못하게 하는 `Read` 거부 규칙과, `.claudeignore` 항목을 규칙으로 바꾼 목록을 보여 줍니다. 각 규칙에는 일치하는 파일과 들어갈 설정 파일이 함께 나오고, 파일은 이름으로만 일치시키며 열지는 않습니다. 규칙은 `--pick <rule>`로 고르고(반복 가능), `--retire-claudeignore`를 주면 apply의 마지막 단계로 `.claudeignore`도 설정 백업 폴더로 옮깁니다. 지우지는 않습니다. `moai secret-deny-apply`는 고른 규칙만 `permissions.deny`에 추가합니다. 다른 키와 권한 항목은 그대로이고, 원래 파일은 백업 폴더에 남습니다.

### MoAI 훅 집합

`moai hooks-plan --host claude <project>`는 Claude Code용 MoAI 훅 집합을 미리 보고, `moai hooks-apply`가 미리보기의 다이제스트와 함께 씁니다. 이 집합은 호스트의 훅 이벤트를 MoAI 러너에 연결합니다. 도구 호출을 실행 전에 검사하는 **PreToolUse** 가드(금지 경로 검사가 여기에 속합니다. [프로젝트 설정](/ko/workflow/project-setup/) 참고), 세션 시작 검사, observe와 검증 이벤트입니다. 설치된 설정이 호출하는 일은 내부 명령어 둘이 맡습니다. `moai hook-receipt`는 receipt 한 줄을 기록하고 `moai hook-dispatch`는 훅 업무 하나를 실행합니다. 직접 실행할 일은 거의 없습니다.

업데이트 규칙이 하나 있습니다. `moai update`는 설치된 훅 집합을 다시 쓰지만 훅이 없는 곳에는 설치하지 않으므로, 집합을 설치한 프로젝트는 더 새 집합을 받으려면 `hooks-plan`과 `hooks-apply`(또는 `moai update`)를 다시 실행합니다. 설정을 가리키는 훅 거부는 HOME 상태 폴더의 훅 설정 파일 `~/.moai/hook-config.toml`을 가리킵니다(머신에 예전 `~/.moai/config` 파일만 있으면 그 파일). 이 파일로 켜지는 규칙은 [프로젝트 설정](/ko/workflow/project-setup/)에 나와 있습니다.

### Git 훅과 Go 시절 정리

`moai git-hooks-plan <project>`는 MoAI가 `.git/hooks/`에서 관리하는 git 훅을 미리 봅니다. 해시 파일과 헤더로 식별한 Go 세대 훅은 은퇴하고, 배포되는 Rust 훅 텍스트는 비어 있는 이름에 설치되며, MoAI 표시가 없는 훅은 바이트 단위로 그대로입니다. `moai git-hooks-apply --confirm-git-hooks <token>`은 그 미리보기를 정확히 수행합니다. 은퇴한 훅은 `.git/hooks/moai-retired-<stamp>/`로 옮겨지고 지워지지 않습니다. `moai git-hooks-revert <stamp>`가 되돌립니다(이 기능이 설치했거나 없던 훅만 덮어씁니다).

Go 세대 조각이 남은 프로젝트를 정리하는 쌍이 둘 있습니다. `moai go-hooks-plan`과 `go-hooks-apply`는 `.claude/hooks/moai/*` 스크립트를 실행하는 훅 항목을 교체하고(스크립트는 보관되며 지워지지 않고, 다른 도구의 항목이 있으면 plan이 막힙니다), `moai go-settings-plan`과 `go-settings-apply`는 Go의 `.moai/` 참조를 `.claude/settings.json`에서 정리합니다. Go 스크립트를 정확히 가리키는 상태 줄이나 plans 디렉터리는 정리되고, 한 글자라도 다른 값은 여러분의 것이므로 이름만 알려 줍니다. 각 쌍에는 `revert`가 있습니다. 이 작업은 [v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/)에 속합니다.

### 가드 모드

`git-hooks-apply`가 설치하는 `reference-transaction` 훅은 통합 브랜치, 곧 끝난 모든 변경이 합류하는 로컬 브랜치를 지킵니다. 다른 도구나 사람도 그 브랜치에 커밋하는 저장소라면 프로젝트가 가드를 느슨하게 할 수 있습니다.

| 모드 | 랜딩 명령어가 알리지 않은 통합 브랜치 변경 |
| --- | --- |
| `enforce` (기본) | 거부합니다. 모드를 정한 적이 없는 프로젝트는 이 상태 그대로입니다 |
| `warn` | 통과시키고, `enforce`였다면 거부했을 이유를 훅이 stderr에 적습니다 |
| `allow` | `CLAUDECODE`가 설정되지 않은 세션에서, 새 커밋의 커밋터 이메일이 모두 목록에 있는 fast-forward만 통과시키고 나머지는 거부합니다 |

모드는 프로젝트 프로파일 `.moai/project.yaml`의 `work_flow.guard` 키가 선언합니다. 이 파일의 내용은 JSON입니다. 이미 있는 `work_flow` 객체에 `guard` 객체를 더하고 다른 키는 그대로 두세요.

```json
{
  "work_flow": {
    "flow": "next-flow",
    "integration_branch": "NeXT",
    "guard": {
      "mode": "allow",
      "committers": ["dev@example.com"]
    }
  }
}
```

`mode`는 `enforce`, `warn`, `allow` 중 하나이고, `allow`에는 커밋터가 하나 이상 필요합니다(최대 64). 목록은 커밋이 담은 커밋터 이메일과 정확히 일치해야 합니다. 이 목록은 인증이 아닙니다. 커밋터 이메일은 누구나 원하는 값으로 정할 수 있고, 같은 이메일을 쓰는 도구는 모두 통과합니다.

선언만으로는 아무것도 바뀌지 않습니다. 가드를 설치한 상태에서 주 체크아웃에서 모드를 켭니다.

```sh
moai card guard-mode
moai card guard-mode --apply --plan-digest <plan_digest> --permission-reference <ref>
```

첫 명령어는 미리보기입니다. 아무것도 쓰지 않고 활성 모드와 선언한 모드를 보여 주며, apply가 바꿀 것이 있으면 `plan_digest`를 함께 줍니다. 둘째 명령어는 활성 모드를 저장소의 공용 git 폴더에 있는 `moai/guard-mode`에 씁니다. 훅은 모드를 이 한 곳에서만 읽습니다. `<ref>`는 이 변경의 근거가 된 승인을 가리키는 여러분의 참조이며, 기록만 할 뿐 검증하지는 않습니다. 읽을 수 없는 기록이나 지키는 브랜치와 다른 브랜치를 적은 기록은 `enforce`로 취급합니다. 선언한 모드와 활성 모드가 다른 동안에는 `moai update` 미리보기가 이를 알려 줍니다.

어느 모드에서도 거부하는 것이 있습니다. 통합 브랜치와 대소문자만 다른 브랜치 이름, 그 브랜치의 별칭이나 그 자리의 심볼릭 ref, 다른 브랜치를 그 이름으로 바꾸는 것입니다. (`git branch -C`와 `-c`는 어느 모드에서도 훅을 부르지 않습니다.) Claude Code 세션에서 MoAI 훅 집합이 거부하는 것 같은 다른 검사는 모드를 따르지 않습니다.

랜딩 명령어도 활성 모드를 따릅니다. `warn`에서는 마지막으로 랜딩한 커밋을 담은 팁이면 `moai card land`, `land-batch`, `land-sync`가 진행하고, `allow`에서는 그 뒤의 커밋도 모두 목록의 커밋터가 만든 것이어야 합니다. 마지막으로 랜딩한 커밋이 빠진 팁은 어느 모드에서나 drift입니다. 이렇게 들어온 커밋은 MoAI의 리뷰를 거치지 않습니다.

되돌리려면 `enforce`를 선언하고(또는 `guard` 키를 지우고) 미리보기를 본 뒤 apply합니다. 미리보기는 랜딩이 가져오지 않은 커밋을 보여 주고(최신 20개), apply는 그 팁 하나를 받아들여 다음 랜딩이 이어지게 합니다.

가드 모드를 모르는 `moai`는 `work_flow.guard`가 든 프로파일을 거부하며 계속 enforce로 동작합니다. 그러므로 키를 넣기 전에 그 저장소를 쓰는 모든 머신의 `moai`를 먼저 업데이트하세요.

### AGENTS.local.md 머지

`moai agents-merge-plan`은 프로젝트의 `AGENTS.local.md` 텍스트를 `CLAUDE.local.md`로 머지하는 것을 미리 봅니다. `CLAUDE.local.md`는 Claude Code가 읽는 개인 파일로 git 밖에 둡니다(plan은 git이 이 파일을 무시하는지 보고하고, 무시하지 않으면 무시 줄을 제안합니다). 텍스트는 `CLAUDE.local.md`의 끝에 붙고 없으면 만들어지며, 자격 증명처럼 생긴 줄이 있으면 plan이 막힙니다. `moai agents-merge-apply`가 머지를 수행하고 `moai agents-merge-revert`가 되돌립니다. `AGENTS.md`나 `AGENTS.local.md`가 있는 프로젝트에서는 `--pick move`, `--pick leave`, `--pick remove-originals`가 대신 그 선택을 미리 보여 줍니다. 쓰는 모든 파일, 복사하는 텍스트, 거부되는 이유가 나오고, CLAUDE 파일이 둘 중 하나를 import하면 `move`의 미리보기는 지우는 파일과 줄도 나열합니다.

## HOME 설정

### 기본 에이전트

`moai agents-home-plan <home> <package> <agents>`는 MoAI 기본 에이전트 다섯 개(plan, research, impl, audit, docs. 워크플로가 단계를 맡기는 보조 세션)를 `~/.claude/agents`에 설치하는 것을 미리 봅니다. 파일마다 create, update, unchanged, preserved(여러분이 고친 파일), conflict, remove_blocked 중 하나로 답합니다. `moai agents-home-apply`가 미리 본 집합을 설치하고 `moai agents-home-revert`가 설치 하나를 되돌립니다.

### 라우팅 규칙

`moai home-routing-plan <home> <package>`는 `~/.claude`에 있는 MoAI 라우팅 파일을 미리 봅니다. 런처가 이 파일들을 두는 유일한 자리입니다. `rules/moai.md`와 흐름 규칙 `rules/moai-flow.md`(모든 세션을 moai 스킬로 가리키는 두 규칙)는 함께 계획되며 결과는 create, merge, unchanged, conflict 중 하나입니다. `CLAUDE.md` 안의 이전 라우팅 블록은 `--remove-old-block`을 줄 때만 제거 대상으로 제안됩니다. `moai home-routing-apply`가 미리보기를 쓰고 `moai home-routing-revert`가 apply 하나를 되돌립니다.

### 출력 스타일

`moai home-style-plan <home> <package>`는 MoAI-Style **출력 스타일**(Claude Code가 답변에 적용하는 형식 규칙)을 미리 봅니다. Claude Code의 스타일 파일과 기본 `outputStyle`이 대상이며 각각 create, merge, set, unchanged, conflict, skipped, blocked 중 하나로 나옵니다. `moai home-style-apply`가 쓰고 `moai home-style-revert`가 apply 하나를 되돌립니다.

## 상태 줄

`moai statusline`은 표준 입력의 세션 JSON으로 Claude Code 상태 줄을 그립니다. Claude Code가 stdout을 그대로 보여 주므로 JSON 봉투 대신 일반 텍스트를 출력하는 유일한 MoAI 명령어이고, 항상 exit 0으로 끝납니다. 상태 줄에는 MoAI 버전 항목이 있고 `moai_version` 옵션으로 끌 수 있습니다. 모든 항목은 [상태 줄](/ko/reference/statusline/)에 설명되어 있습니다.

## 다음으로 갈 곳

[업데이트와 복구](/ko/setup/update/)는 이 조각들을 새로 고치는 업데이트이고, [프로젝트 설정](/ko/workflow/project-setup/)은 훅 집합이 읽는 프로젝트 프로파일입니다.
