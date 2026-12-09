---
title: 파일과 폴더
description: MoAI가 상태를 두는 곳. 프로젝트와 HOME 상태 폴더, 생성하는 파일, 그리고 함께 제공하는 스킬 패키지.
sidebar:
  order: 3
source_blob: "86afe9a0100f916f85ef0f74f8ea372310399d8c"
---

MoAI가 파일을 쓰는 곳은 세 종류로 나뉩니다. 이 구분을 알면 나머지 대부분이 설명됩니다. **상태 폴더**(MoAI가 기록과 설정을 두는 폴더), **생성 파일**(MoAI의 apply 단계가 프로젝트에 쓰는 파일로, 각각 자기 plan → apply 쌍을 가집니다), **스킬 패키지**(모든 세션이 읽어 들이는 지침 패키지로, 이 저장소의 `skills/moai/`에서 개발되고 `moai update`가 호스트에 복사합니다)입니다.

## 상태 폴더

일반 `moai` 명령어는 프로젝트 상태를 프로젝트의 `.moai/` 폴더에, 사용자 상태를 홈의 `.moai/` 폴더(`~/.moai/`)에 둡니다. 배치는 다음과 같습니다.

```mermaid
flowchart TB
    proj["여러분의 프로젝트 체크아웃"] --> pm["<project>/.moai/<br/>project.yaml, specs/, 프로젝트별 저장소"]
    home["여러분의 홈 폴더"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

프로젝트의 `.moai/` 안에는 다음이 있습니다.

- `project.yaml`: 프로젝트 프로파일([프로젝트 설정](/ko/workflow/project-setup/) 참고).
- `specs/<SPEC-ID>/spec.md`: SPEC([SPEC과 TDD](/ko/workflow/spec-and-tdd/) 참고).
- 프로젝트별 저장소: 프로젝트가 일하면서 쌓는 기록으로, receipt, forge로 보낼 영속 메시지의 아웃박스, claim 저널 등이 있습니다([v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/) 참고. `layout-plan`과 `layout-apply`가 이들을 홈 레이아웃으로 옮길 수 있습니다).
- `backups/`: `go-residue-apply`가 고른 잔여물을 옮겨 두는 곳.

`~/.moai/` 안에는 다음이 있습니다.

- `projects/<project>/ledger.db`: 카드 장부 데이터베이스로, `moai card`가 읽고 씁니다. `moai ledger-status`는 카드 장부가 있는지, 스키마 버전, 상태별 카드 수를 보고합니다.
- `reports/<project>/`: 보고서로, 항상 저장소 밖에 둡니다. 프로젝트 안에 모인 보고서는 `reports-move-plan`과 `reports-move-apply`로 이곳에 옮깁니다([정리](/ko/help/cleanup/) 참고).
- `vault/`: 암호화된 프로바이더 키 저장소([키와 모델](/ko/setup/keys-and-models/) 참고).
- `config/participation.yaml`: 개선 참여 질문에 대한 답. `moai participation`으로 보고 바꿉니다([업데이트와 복구](/ko/setup/update/#설치나-업데이트가-끝날-때) 참고).
- `versions/<version>/bin/moai`와 `path/`: 설치는 모든 버전을 나란히 두고 `path/`에서 `moai` 명령어를 링크합니다([설치](/ko/start/install/) 참고).
- `archive/`: `tidy-apply`가 보관할 항목을 묶어 두는 곳으로, `tidy-restore`가 여기서 다시 읽습니다.
- `holding/<UTC date>/`: `hygiene-apply`가 레인 작업의 잔여물을 지우는 대신 옮겨 두는 곳([정리](/ko/help/cleanup/) 참고).
- `hook-config.toml`: 기본이 꺼져 있는 규칙을 켜야 할 때 거부 메시지가 이름을 알려 주는 훅 설정 파일([Claude Code와 git 설정](/ko/setup/host-settings/) 참고).

이전 빌드로 시작한 프로젝트에는 `<project>/.moai-cli/` 폴더가 남아 있을 수 있습니다. MoAI는 그 폴더가 있을 때만 읽습니다. `check-tree`는 그 폴더의 추적 내용에 경고하고 `reports-move-plan`은 추적되지 않는 보고서를 옮기지만, 폴더를 만들거나 지우지는 않습니다.

## 생성 파일

MoAI가 프로젝트에 생성하는 파일은 각각 **plan → apply** 쌍에서 나옵니다. plan은 미리보기를 출력하고 아무것도 쓰지 않습니다. apply는 미리 본 집합만, 미리보기의 다이제스트가 있을 때만 씁니다. 쌍에 세 번째 명령어(되돌리기)가 있으면 그 명령어가 apply 하나를 되돌립니다. 생성되는 것은 다음과 같습니다.

- 프로젝트 `CLAUDE.md` 끝의 관리 절: `moai agents-plan`이 미리 보여 주고 `moai agents-apply`가 쓰며, 프로파일에서 다시 만들어집니다([프로젝트 설정](/ko/workflow/project-setup/)).
- 프로젝트의 생성 에이전트와 스킬 파일: `moai generation-plan`이 미리 보여 주고 `moai generation-apply`가 씁니다. 이 apply 단계들이 소유한 파일의 기록이 **생성 매니페스트**(MoAI의 apply 단계가 소유한 파일과 마지막으로 적용한 빌드를 적어 둔 프로젝트의 기록)입니다. 프로젝트 업데이트가 이것을 읽고 정돈합니다.
- 프로젝트의 `.claude/settings.json`에 들어가는 훅 집합: `moai hooks-plan --host claude`가 미리 보여 주고 `moai hooks-apply`가 쓰며, `moai hooks-revert`가 적용된 집합 하나를 되돌립니다([Claude Code와 git 설정](/ko/setup/host-settings/)).

## 스킬 패키지

**스킬 패키지**는 `moai` 스킬입니다. 이 저장소의 `skills/moai/` 폴더(`SKILL.md`와 그 references, templates, scripts)이며, `moai update`가 찾은 호스트에 복사합니다. 정책상 세 사본이 있고 서로 같게 유지됩니다. 저장소의 원본, 호스트 스킬 폴더 아래의 사용자 사본(Claude Code라면 `~/.claude/skills/moai/`), 프로젝트가 선택한 경우의 프로젝트 로컬 사본입니다.

주변 명령어는 다음과 같습니다.

- `moai package-inspect <PACKAGE>`는 스킬 패키지의 다이제스트를 보여 줍니다. 다이제스트는 패키지가 무엇을 담는지 바이트 단위로 알려 주는 파일별 해시입니다.
- `moai package-resolve <PROJECT>`는 프로젝트가 어느 스킬 패키지를 쓰는지 찾습니다. 프로파일이 저장소 패키지를 고정할 수 있고, 그렇지 않으면 사용자 패키지로 넘어가며, 답이 어느 쪽이 적용되는지 알려 줍니다.
- `moai project-skill-plan <PROJECT>`는 moai 스킬의 프로젝트 사본을 미리 보여 줍니다(표준 입력으로 받는 타입이 정해진 요청이며 아무것도 쓰지 않습니다). `moai project-skill-apply`는 스테이징된 스킬을 프로젝트의 호스트 폴더에 복사하며, 요청에 `opt_in`이 있을 때만 합니다. `--plan-digest`와 `--permission-reference`를 주면 이 프로젝트와 패키지에 대해 출력된 plan만 적용합니다. `moai project-skill-revert`는 롤백 receipt로 적용된 사본 하나를 되돌립니다.
- `moai skill-manifest check`는 `skills/moai/references/source-manifest.json`이 아직 `write`가 만들어 낼 텍스트와 같은지 답합니다. 이 **소스 매니페스트**는 `skills/moai/` 아래 모든 파일을 sha256과 손으로 쓴 `origin`에 짝지은 표입니다. `moai skill-manifest write`는 모든 해시를 다시 계산하고, `origin` 항목을 유지하며, 항목을 정렬된 키 순서로 두고, 사라진 파일의 항목만 뺍니다. 사람이 하는 선택은 명령어가 하지 않습니다. 머지 양쪽 사이에서 달라진 `origin`, 항목이 없는 파일, 두 번 쓴 키는 해당 항목을 이름으로 짚어 주는 오류를 내고 아무것도 쓰지 않습니다.
- `moai manifest-merge-driver`는 그 매니페스트의 git 머지 드라이버입니다. 머지 중에 git이 실행하며, 사람이 직접 실행하지 않습니다. 매니페스트의 양쪽을 3방향으로 머지하고, 양쪽이 모두 바꾼 파일의 해시는 그 파일에 대한 git 자신의 머지에서 가져옵니다. 결정할 수 없으면 git의 텍스트 머지를 그대로 두고 이유를 알린 뒤 종료 코드 1로 끝납니다. 클론마다 한 번 등록합니다.

## 다음으로 볼 곳

[프로젝트 설정](/ko/workflow/project-setup/)은 상태 폴더가 담는 프로파일을, [업데이트와 복구](/ko/setup/update/)는 호스트 사본을 최신으로 유지하는 방법을, [문서](/ko/workflow/docs/)는 이 사이트의 번역을 맞춰 두는 방법을, [명령어](/ko/reference/commands/)는 이 페이지가 언급한 모든 명령어를 안내합니다.
