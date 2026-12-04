---
title: 프로젝트 설정
description: /moai project로 프로젝트를 설정하고, 쓰여진 프로파일을 읽고, 최신으로 유지합니다.
sidebar:
  order: 1
source_blob: "bf3806489ad83d75871a9cde8e4421c4d832b86a"
---

프로젝트를 MoAI에 맞춰 설정한다는 것은 **프로젝트 프로파일**(`.moai/project.yaml`, 프로젝트가 무엇이고 MoAI가 그 안에서 어떻게 동작하는지 기록하는 프로젝트 루트의 파일) 하나와 그것에 매달린 생성 파일들(`CLAUDE.md`의 관리 절, 프로젝트 에이전트와 스킬 파일 등)을 쓰는 일입니다. 프로젝트는 여러분의 말로 설명하고, MoAI가 프로파일을 제안하며, 정확히 무엇이 쓰일지 보기 전까지는 아무것도 쓰이지 않습니다.

## plan → apply 형태

이 페이지의 쓰는 명령어는 모두 plan/apply 쌍으로 오고, 쌍들은 하나의 형태를 따릅니다. **plan** 명령어는 프로젝트를 읽고 미리보기를 출력하며, 아무것도 쓰지 않습니다. **apply** 명령어는 정확히 그 미리보기를 씁니다. 그리고 그것 없이는 실행을 거부합니다. `--plan-digest`(적용을 허용된 미리보기의 다이제스트)를 인자로 받기 때문에, 쓰이는 것은 여러분이 본 것입니다. 쌍에 세 번째 명령어가 있으면 **revert**가 apply 하나를 되돌립니다.

```mermaid
flowchart TD
    det["project-detect<br/>사실을 읽고, 아무것도 쓰지 않음"] --> plan["project-plan<br/>프로파일 전체를 미리 봄"]
    plan --> apply["project-apply<br/>미리 본 프로파일을 씀,<br/>plan 다이제스트가 있을 때만"]
    apply --> upd["project-update-plan<br/>갱신 전체를 한 보기로 미리 봄"]
    upd --> run["/moai update<br/>설치된 패키지에서 갱신을 적용"]
```

`/moai project`가 그림의 앞 절반을 걸어 줍니다. `moai project-detect <project>`가 프로젝트의 사실을 읽고 아무것도 쓰지 않습니다. `moai project-plan <project>`가 제안하는 프로파일을 미리 봅니다. plan과 apply 사이의 인터뷰에 답하고, `moai project-apply`는 여러분이 본 plan의 다이제스트를 받았을 때만 프로파일을 씁니다.

## 프로파일이 기록하는 것

프로파일은 YAML 파일 하나이고, 감지와 인터뷰가 확인한 것을 기록합니다:

- `tools`: 인터뷰가 확인한 언어와 도구 사실.
- `work_flow`: 프로젝트가 돌리는 작업 흐름. 그 **통합 브랜치**(끝난 모든 변경이 합류하는 유일한 브랜치. NeXT-Flow 프로젝트는 이름을 `NeXT`로 짓습니다)를 포함합니다.
- `shared_files`: 두 카드 이상이 쓰고 싶어 할 수 있는 파일. 카드는 절대 자기 범위에 넣지 않고, **라인 리스**(파일의 특정 줄에 대한 짧은 리스, `moai card line-lease`. [카드](/ko/workflow/cards/) 참고)로만 씁니다.
- `forbidden_paths`: 세션 자신의 도구가 만지지 못하는 경로 패턴(다음 절).

## 금지 경로

`forbidden_paths`는 선택적인 최상위 키로 `patterns` 목록과 `mode`를 가집니다:

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

패턴은 경로 세그먼트 글롭입니다. `/` 없는 패턴은 어떤 깊이에서든 세그먼트 하나와 일치하고, `/` 있는 패턴은 그 연속 세그먼트 구간과 일치하며, `*`와 `?`는 한 세그먼트 안에 머뭅니다. Claude Code PreToolUse 훅이 도구가 실행되기 전에 이 목록을 읽습니다. `Read`, `Grep`, `Glob` 호출은 그들이 실은 경로 필드로 잡고, 셸 명령어는 그들이 나뉘는 모든 명령어의 모든 단어와 리다이렉션 대상으로 잡습니다. `sh -c`, `eval`, 치환 뒤의 명령어까지 포함입니다. `find`, `du`, 재귀 `ls` 같은 탐색 명령어는 시작 경로로도 판정합니다. 세션 체크아웃 밖에서 시작하거나, 패턴의 조상 폴더에서 시작하는 탐색은 잡힙니다. 이 키를 실은 프로파일을 읽는 오래된 moai는 그것을 무시합니다.

![forbidden_paths 글롭 패턴이 경로 세그먼트에 맞는 방식과 observe·enforce 두 갈래](../../../../assets/c-forbidden-paths.png)

*패턴이 맞는 자리와 두 모드.*

`mode`가 잡힌 호출의 처우를 정합니다. **observe**(모드를 쓰지 않았을 때의 값이기도 합니다)는 호출을 통과시키고 훅의 observe 로그에 `would_block` 줄을 하나 덧붙입니다. 프로젝트가 누군가를 막기 전에 그 소음을 측정해 볼 수 있게 해 줍니다. **enforce**는 발견 클래스를 이름 대는 고정된 이유로 호출을 거부하고, 여러분의 명령어나 경로, 패턴의 한 바이트도 실지 않습니다.

훅 설정에 관한 관련 사실이 둘 있습니다:

- 훅 거부가 설정을 가리킬 때는 **HOME 상태 폴더**(`~/.moai`, MoAI가 사용자 상태를 두는 사용자별 폴더)의 훅 설정 파일을 가리킵니다. `~/.moai/hook-config.toml`. 오래된 `~/.moai/config` 파일만 존재하는 동안에는 그 파일에 대한 안내가 붙습니다. 기본이 꺼져 있는 규칙들(프로젝트 밖 쓰기, 공유 기본 체크아웃 보호, 보호 브랜치 커밋, 커밋 신원 가드)은 그곳에서 켭니다.
- MoAI 훅 집합을 이미 설치한 프로젝트는 훅이 `Read`, `Grep`, `Glob`까지 지켜 보기 전에 설정을 다시 써야 합니다. `moai update`로, 또는 `hooks-plan` 뒤에 `hooks-apply`로. `moai update`는 설치된 집합을 새로 고치고, 훅이 없는 곳에 설치하지는 않습니다.

## 프로젝트 갱신

MoAI는 앞으로 나아가고, 프로젝트의 적용 파일은 갱신이 적용될 때만 함께 움직입니다. `moai project-update-plan`은 갱신 전체를 하나의 보기로 미리 봅니다: 모든 파일, 모든 선택, 하나의 plan. 미리보기가 지금 답하고 싶지 않은 선택을 내놓으면 `moai project-update-decline`이 그 선택 단계를 사양합니다(나중에 다시 물을 수 있습니다). 이전 세대가 남긴 것을 다루는 명령어가 둘 있습니다. `moai project-update-leftovers-apply`가 이전 세대의 잔여물을 백업으로 보관하고, `moai project-update-leftovers-revert`가 되돌려 놓습니다.

갱신은 생성 매니페스트(MoAI의 apply 단계가 소유한 파일이 무엇인지의 기록)도 정돈합니다. 관리 항목이 더 이상 존재하지 않고 어떤 plan도 만지지 않는 파일(버려진 `AGENTS.md` 같은)을 이름 대면, 미리보기가 그 파일을 이름 대는 경고를 실고 apply가 그 항목을 매니페스트에서 뺍니다. 파일 자체는 만들어지지도 지워지지도 않습니다. 파일이 아직 존재하는 항목, plan이 아직 쓰는 항목(`CLAUDE.md`, `REVIEW.md`, `.gitignore`), plan이 지웠음을 기억하는 파일의 항목은 모두 남습니다.

### 프로젝트가 뒤처졌을 때

MoAI는 프로젝트의 생성 매니페스트에 마지막으로 적용한 빌드를 기록합니다. 그 기록이 지금 설치된 moai보다 오래되면 두 곳이 알려 줍니다. 세션 시작 텍스트가 사용자에게 `/moai update`를 실행해 달라고 세션에 부탁하는 한 문장을 실고, 상태 줄의 MoAI 항목이 실행 중인 빌드 뒤에 `(🙏 update)`를 보여 줍니다. 갱신을 다시 적용하면 현재 빌드를 다시 기록하고 두 알림이 사라집니다. 이 세대가 한 번도 적용한 적 없는 프로젝트는 어느 알림도 가지지 않습니다.

## 언어와 생성 파일

- `moai language-setup`은 쓰기 언어를 항목별로 고르고, `moai language-set`이 대화 언어를 HOME에 기록합니다. 그 뒤로 카드와 노트, 채팅이 고른 언어를 따르고, 명령어와 경로, 코드는 그대로입니다.
- `moai agents-plan`은 CLAUDE.md 관리 절을 미리 보고 `moai agents-apply`가 씁니다. 그 절은 프로젝트 `CLAUDE.md` 끝의 생성된 팀 규칙 절로, 프로파일에서 다시 만들어집니다.
- `moai generation-plan`은 프로젝트의 생성 에이전트와 스킬 파일을 미리 보고, `moai generation-apply`가 미리 본 것을 씁니다.
- `moai work-flow-plan`은 읽기만 합니다. 통합 브랜치 질문 뒤에 있는 증거를 출력해, 답이 추측이 아니라 저장소에서 오게 합니다.

## 다음으로 볼 곳

생성된 워크플로의 일상 사용은 다른 워크플로 페이지에 있습니다. 프로파일이 가리키는 작업 레저는 [카드](/ko/workflow/cards/), 변경 검증은 [검사](/ko/workflow/verify/), 모든 SPEC이 프로젝트 문서에 갚아야 하는 것은 [문서](/ko/workflow/docs/)에 있습니다.
