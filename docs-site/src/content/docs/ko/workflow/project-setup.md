---
title: 프로젝트 설정
description: /moai project로 프로젝트를 설정하고, 쓰여진 프로파일을 읽고, 최신으로 유지합니다.
sidebar:
  order: 1
source_blob: "3c2e85f94e12504e1460f59a413e1a088c316193"
---

프로젝트를 MoAI에 맞춰 설정한다는 것은 **프로젝트 프로파일**(`.moai/project.yaml`, 프로젝트가 무엇이고 MoAI가 그 안에서 어떻게 동작하는지 기록하는 프로젝트 루트의 파일) 하나와, 그 프로파일에서 만들어지는 생성 파일들(`CLAUDE.md`의 관리 절, 프로젝트 에이전트와 스킬 파일 등)을 쓰는 일입니다. 프로젝트는 여러분의 말로 설명하고, MoAI가 프로파일을 제안하며, 정확히 무엇이 쓰일지 확인하기 전에는 아무것도 쓰이지 않습니다.

## plan → apply 형태

이 페이지의 쓰기 명령어는 모두 plan/apply 쌍으로 제공되고, 모든 쌍은 하나의 형태를 따릅니다. **plan** 명령어는 프로젝트를 읽고 미리보기를 출력하며, 아무것도 쓰지 않습니다. **apply** 명령어는 정확히 그 미리보기만 쓰고, 미리보기 없이는 실행을 거부합니다. `--plan-digest`(적용이 허용된 미리보기의 다이제스트)를 인자로 받기 때문에, 쓰이는 내용은 여러분이 본 내용과 같습니다. 쌍에 세 번째 명령어가 있으면 **revert**가 apply를 되돌립니다.

```mermaid
flowchart TD
    det["project-detect<br/>사실을 읽고, 아무것도 쓰지 않음"] --> plan["project-plan<br/>프로파일 전체를 미리 봄"]
    plan --> apply["project-apply<br/>미리 본 프로파일을 씀,<br/>plan 다이제스트가 있을 때만"]
    apply --> upd["project-update-plan<br/>갱신 전체를 한 화면에서 미리 봄"]
    upd --> run["/moai update<br/>설치된 패키지에서 갱신을 적용"]
```

프로젝트 폴더에서 `moai cc`(또는 `moai glm`)로 세션을 시작하고 `/moai project`를 입력하면 그림의 앞 절반을 진행합니다. `moai project-detect <project>`는 프로젝트의 사실을 읽고 아무것도 쓰지 않습니다. `moai project-plan <project>`는 제안하는 프로파일을 미리 보여 줍니다. plan과 apply 사이에 인터뷰 질문에 답하고, `moai project-apply`는 여러분이 본 plan의 다이제스트를 받았을 때만 프로파일을 씁니다.

## 프로파일이 기록하는 것

프로파일은 YAML 파일 하나이고, 감지와 인터뷰가 확인한 내용을 기록합니다.

- `tools`: 인터뷰가 확인한 언어와 도구 정보.
- `work_flow`: 프로젝트가 따르는 작업 흐름. 그 **통합 브랜치**(끝난 모든 변경이 합류하는 유일한 로컬 브랜치. 기본 이름은 `NeXT`이고, 프로젝트마다 이 파일에서 이름을 정합니다)를 포함합니다.
- `shared_files`: 카드 둘 이상이 써야 할 수 있는 파일. 카드는 이 파일을 자기 범위에 넣지 않고, **라인 리스**(파일의 특정 줄에 대한 짧은 리스, `moai card line-lease`. [카드](/ko/workflow/cards/) 참고)로만 씁니다.
- `forbidden_paths`: 세션 자신의 도구가 건드릴 수 없는 경로 패턴(다음 절).

## 금지 경로

`forbidden_paths`는 선택적인 최상위 키이고, `patterns` 목록과 `mode`를 가집니다.

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

패턴은 경로 세그먼트 글롭입니다. `/`가 없는 패턴은 어떤 깊이의 세그먼트 하나와 일치하고, `/`가 있는 패턴은 그 연속된 세그먼트 구간과 일치하며, `*`와 `?`는 한 세그먼트 안에서만 동작합니다. Claude Code PreToolUse 훅이 도구가 실행되기 전에 이 목록을 읽습니다. `Read`, `Grep`, `Glob` 호출은 호출이 담은 경로 필드로 잡고, 셸 명령어는 그것이 나뉘는 모든 명령어의 모든 단어와 리다이렉션 대상으로 잡습니다. `sh -c`, `eval`, 치환 뒤에 있는 명령어도 포함합니다. `find`, `du`, 재귀 `ls` 같은 탐색 명령어는 시작 경로로도 판정합니다. 세션 체크아웃 밖에서 시작하는 탐색이나 패턴의 상위 폴더에서 시작하는 탐색은 잡힙니다. 이 키가 들어 있는 프로파일을 읽은 이전 버전의 moai는 그 키를 무시합니다.

![forbidden_paths 글롭 패턴이 경로 세그먼트에 맞는 방식과 observe·enforce 두 갈래](../../../../assets/c-forbidden-paths.png)

*패턴이 맞는 자리와 두 모드.*

`mode`가 잡힌 호출의 처리를 정합니다. **observe**(mode를 쓰지 않았을 때의 값이기도 합니다)는 호출을 통과시키고 훅의 observe 로그에 `would_block` 줄을 하나 덧붙입니다. 프로젝트가 누군가를 막기 전에 그 노이즈를 측정할 수 있습니다. **enforce**는 발견 유형을 밝히는 고정된 이유로 호출을 거부하며, 여러분의 명령어, 경로, 패턴은 한 바이트도 담지 않습니다.

훅 설정에 관한 사실이 둘 더 있습니다.

- 훅 거부가 설정을 가리킬 때는 **HOME 상태 폴더**(`~/.moai`, MoAI가 사용자별 상태를 두는 폴더)의 훅 설정 파일 `~/.moai/hook-config.toml`을 가리킵니다(이전 `~/.moai/config` 파일만 있는 동안에는 그 파일에 대한 안내가 붙습니다). 기본값이 꺼져 있는 규칙(프로젝트 밖 쓰기, 공유 기본 체크아웃 보호, 보호 브랜치 커밋, 커밋 신원 가드)은 그곳에서 켭니다.
- MoAI 훅 집합을 이미 설치한 프로젝트는 훅이 `Read`, `Grep`, `Glob`까지 감시하기 전에 설정을 다시 써야 합니다. `moai update`로 하거나, `hooks-plan` 뒤에 `hooks-apply`로 합니다. `moai update`는 설치된 집합을 새로 고칠 뿐, 훅이 없는 곳에 설치하지는 않습니다.

## 프로젝트 갱신

MoAI는 계속 바뀌고, 프로젝트에 적용된 파일은 갱신을 적용할 때만 함께 바뀝니다. `moai project-update-plan`은 갱신 전체를 한 화면에서 미리 보여 줍니다. 모든 파일, 모든 선택이 하나의 plan에 들어 있습니다. 미리보기가 내놓은 선택 중 지금 답하고 싶지 않은 것이 있으면 `moai project-update-decline`이 그 선택 단계를 거절합니다(나중에 다시 물을 수 있습니다). 이전 세대가 남긴 것을 다루는 명령어가 둘 있습니다. `moai project-update-leftovers-apply`는 이전 세대의 잔여물을 백업으로 보관하고, `moai project-update-leftovers-revert`는 그것을 되돌려 놓습니다.

갱신은 생성 매니페스트(MoAI의 apply 단계가 소유한 파일의 기록)도 정돈합니다. 관리 항목이 이미 존재하지 않고 어떤 plan도 더 이상 건드리지 않는 파일을 가리키면, 미리보기가 그 파일을 밝히는 경고를 담고 apply가 그 항목을 매니페스트에서 뺍니다. 파일 자체는 만들어지지도 지워지지도 않습니다. 파일이 아직 있는 항목, plan이 아직 쓰는 항목(`CLAUDE.md`, `REVIEW.md`, `.gitignore`), plan이 지웠다고 기억하는 파일을 기록한 항목은 모두 남습니다.

### 프로젝트가 뒤처졌을 때

MoAI는 프로젝트의 생성 매니페스트에 마지막으로 적용한 빌드를 기록합니다. 그 기록이 지금 설치된 moai보다 오래되면 두 곳에서 알려 줍니다. 세션 시작 텍스트에 사용자에게 `/moai update` 실행을 요청해 달라는 문장이 하나 들어가고, 상태 줄의 MoAI 항목이 실행 중인 빌드 뒤에 `(🙏 /moai update)`를 보여 줍니다. 갱신을 다시 적용하면 현재 빌드가 기록되고 두 알림이 모두 사라집니다. 이 세대가 한 번도 적용한 적 없는 프로젝트에는 어느 알림도 나타나지 않습니다.

## 언어와 생성 파일

- `moai language-setup`은 쓰기 언어를 항목별로 고르고, `moai language-set`은 대화 언어를 HOME에 기록합니다. 그 뒤로 카드, 노트, 채팅이 고른 언어를 따르고, 명령어, 경로, 코드는 그대로입니다.
- `moai agents-plan`은 CLAUDE.md 관리 절을 미리 보여 주고 `moai agents-apply`가 씁니다. 그 절은 프로젝트 `CLAUDE.md` 끝에 있는 생성된 팀 규칙 절로, 프로파일에서 다시 만들어집니다.
- `moai generation-plan`은 프로젝트의 생성된 에이전트와 스킬 파일을 미리 보여 주고, `moai generation-apply`가 미리 본 파일을 씁니다.
- `moai work-flow-plan`은 읽기만 합니다. 통합 브랜치 질문의 근거가 되는 증거를 출력해, 답이 추측이 아니라 저장소에서 나오게 합니다.

## 다음으로 볼 곳

생성된 워크플로의 일상 사용은 다른 워크플로 페이지에 있습니다. 로컬 카드 장부(GitHub는 카드 장부가 아닙니다)는 [카드](/ko/workflow/cards/), 변경 검증은 [검사](/ko/workflow/verify/), 모든 SPEC이 프로젝트 문서에 남겨야 하는 것은 [문서](/ko/workflow/docs/)에 있습니다.
