---
title: 프로젝트 설정
description: moai cc와 /moai project로 시작합니다 — MoAI는 모든 쓰기를 미리 보여 주고, 본 미리보기만 적용합니다.
sidebar:
  order: 1
source_blob: "90967d74724b93e561cc9c4fbc50b7c9a0e44e9c"
---

MoAI는 Claude Code 안에서 계획 → 구현 → 진짜 검증 → 독립 리뷰(위험한 변경) → 랜딩을 한 흐름으로 묶습니다. 프로젝트를 설정하면 그 흐름이 내 프로젝트에서 어떻게 도는지가 기록됩니다: **프로젝트 프로파일**(`.moai/project.yaml`, 프로젝트 루트의 파일) 하나와, 여기서 만들어지는 생성 파일들 — `CLAUDE.md`의 관리 섹션, 프로젝트 에이전트와 스킬 파일 — 이 쓰입니다. 프로젝트를 평소 쓰는 말로 설명하면 MoAI가 프로파일을 제안하고, 정확히 무엇이 쓰일지 확인하기 전에는 아무것도 쓰지 않습니다. 시작은 프로젝트 폴더에서 `moai cc`(또는 `moai glm`)를 실행하고 `/moai project`를 입력하는 것입니다.

## plan → apply: 써 보기 전에 읽기

쓰기 명령은 모두 plan/apply 쌍으로 옵니다. **plan**은 프로젝트를 읽고 미리보기를 출력할 뿐 아무것도 쓰지 않습니다. **apply**는 정확히 그 미리보기만 쓰고, `--plan-digest`(적용을 허용할 미리보기의 digest)가 없으면 실행을 거부합니다 — 쓰이는 것은 본 것 그대로입니다. 쌍에 세 번째 명령이 있으면 **revert**가 apply를 되돌립니다. 프로파일 기준으로는: `moai project-detect <project>`가 사실을 읽고 아무것도 쓰지 않고, `moai project-plan <project>`가 제안할 프로파일을 미리보고, 그 사이 인터뷰에 답하면, `moai project-apply`가 plan의 digest와 함께 쓰기만 합니다.

## 프로파일이 기록하는 것

프로파일은 YAML 파일 하나이고, 감지와 인터뷰가 확인한 것을 기록합니다:

- `tools` — 인터뷰가 확인한 언어와 도구 사실.
- `work_flow` — 프로젝트가 도는 작업 흐름. **통합 브랜치**(끝난 변경이 모두 합류하는 로컬 브랜치, 기본값 `NeXT`)를 포함합니다.
- `shared_files` — 카드 둘 이상이 쓰고 싶어 할 수 있는 파일. 카드 write scope에 넣지 않고 **라인 리스**(파일의 특정 줄에 대한 짧은 임차, `moai card line-lease`)로만 씁니다([Cards](/ko/workflow/cards/) 참고).
- `forbidden_paths` — 세션 도구가 만지면 안 되는 경로 패턴(다음 절).

## forbidden_paths

`forbidden_paths`는 `patterns`와 `mode`를 가지는 선택적 최상위 키입니다:

```yaml
forbidden_paths:
  patterns: ["website-handoff*", "target/migration-reports"]
  mode: enforce
```

패턴은 경로 세그먼트 글로브입니다: `/`가 없으면 어느 깊이에서든 세그먼트 하나에, `/`가 있으면 그 연속 세그먼트들에 맞고, `*`와 `?`는 한 세그먼트 안에서만 움직입니다. Claude Code의 PreToolUse 훅이 도구가 실행되기 전에 이 목록을 읽습니다. `Read`, `Grep`, `Glob` 호출은 경로 필드로, 셸 명령은 나뉜 모든 명령의 모든 단어와 리다이렉션 대상으로 — `sh -c`, `eval`, 치환 뒤의 명령까지 — 잡고, `find`, `du`, 재귀 `ls` 같은 탐색 명령은 시작 경로로 판단합니다. 이 키를 가진 프로파일을 읽는 옛 moai는 이를 무시합니다.

![forbidden_paths 글로브 패턴이 경로 세그먼트에 맞는 방식과 observe·enforce 두 분기](../../../../assets/c-forbidden-paths.png)

*패턴이 맞는 위치와 두 모드.*

`mode`가 잡힌 호출의 운명을 정합니다. **observe**(모드를 쓰지 않았을 때의 값이기도 합니다)는 호출을 통과시키고 훅의 observe 로그에 `would_block` 한 줄을 남겨, 막기 전에 소음을 측정하게 해 줍니다. **enforce**는 발견 클래스만 이름으로 밝히고 명령·경로·패턴의 한 바이트도 싣지 않은 고정된 이유로 호출을 거부합니다.

- 훅 세트의 첫 설치는 `hooks-plan` → `hooks-apply` 쌍입니다 — plan이 세트를 미리보고 apply가 씁니다. `moai update`는 설치된 세트를 갱신할 뿐, 없는 곳에 훅을 설치하지 않습니다. 이 키보다 먼저 설치된 세트를 가진 프로젝트는, 훅이 `Read`, `Grep`, `Glob`까지 보려면 같은 방법으로 설정을 다시 써야 합니다.

## 프로젝트 업데이트

MoAI는 움직이고, 프로젝트에 적용된 파일은 업데이트를 적용해야 함께 움직입니다. `moai project-update-plan`이 업데이트 전체를 한 화면으로 미리봅니다 — 모든 파일, 모든 선택. 지금 답기 싫은 선택은 `moai project-update-decline`으로 미뤘다가 나중에 다시 물을 수 있고, `moai project-update-keep`은 보류한 단계의 파일을 유지하고 표시를 지웁니다. `moai project-update-leftovers-apply`는 이전 세대가 남긴 잔여물을 백업으로 옮기고 `moai project-update-leftovers-revert`는 되돌려 놓습니다. apply는 **generation manifest**(MoAI의 apply 단계가 소유하는 파일의 기록)도 정리합니다: 파일이 더 이상 없고 어느 plan도 만지지 않는 관리 항목은 manifest에서 내려오고, 파일 자체는 만들거나 지우지 않습니다.

manifest는 프로젝트를 마지막으로 적용한 빌드도 기록합니다. 그 빌드가 지금 설치된 moai보다 오래됐다면 두 곳이 알려 줍니다: 세션 시작 문장이 사용자에게 `/moai update`를 실행해 달라고 부탁하고, 상태 줄의 MoAI 항목이 실행 중인 빌드 뒤에 `(🙏 /moai update)`를 붙입니다. 업데이트를 다시 적용하면 현재 빌드가 기록되고 두 알림은 사라집니다.

## 언어와 생성 파일

- `moai language-setup`이 항목별로 쓰기 언어를 고르고, `moai language-set`이 대화 언어를 HOME에 기록합니다. 이후 카드·노트·대화는 고른 언어를 따르고 명령·경로·코드는 그대로입니다.
- `moai agents-plan`이 CLAUDE.md 관리 섹션을 미리보고 `moai agents-apply`가 씁니다 — 프로파일에서 다시 만들어지는, 프로젝트 `CLAUDE.md` 끝의 팀 규칙 섹션입니다.
- `moai generation-plan`이 프로젝트의 생성 에이전트·스킬 파일을 미리보고 `moai generation-apply`가 미리본 것을 씁니다.
- `moai work-flow-plan`은 읽기 전용입니다: 통합 브랜치 질문의 근거를 출력해, 답이 추측이 아니라 저장소에서 나오게 합니다.

## 다음은

일상 사용은 다른 workflow 페이지에 있습니다: 로컬 카드 장부는 [Cards](/ko/workflow/cards/), 변경 검증은 [Checks](/ko/workflow/verify/), SPEC이 프로젝트 문서에 갚아야 하는 것은 [Documentation](/ko/workflow/docs/)입니다.
