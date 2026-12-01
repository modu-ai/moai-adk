---
title: 파일과 폴더
description: MoAI가 상태를 두는 곳 — 프로젝트와 HOME 상태 폴더, 생성하는 파일, 그리고 출시하는 스킬 패키지.
sidebar:
  order: 3
source_blob: "e4dcf50c0dc6b0243f1b0f30282846970d6610c4"
---

MoAI의 쓰기는 세 종류의 자리에 안착하고, 어느 것이 어느인지 아는 것이 나머지 대부분을 설명해 줍니다. **상태 폴더**(MoAI가 기록과 설정을 두는 폴더들), **생성 파일**(MoAI의 apply 단계가 프로젝트에 쓰는 파일들로, 각각 자기 plan → apply 쌍을 가집니다), 그리고 **스킬 패키지**(모든 세션이 읽어 들이는 지침 패키지로, 이 저장소의 `skills/moai/`에서 개발되고 `moai update`가 호스트에 복사합니다).

## 상태 폴더

일반 `moai` 명령어는 프로젝트 상태를 프로젝트의 `.moai/` 폴더에, 사용자 상태를 홈의 `.moai/` 폴더(`~/.moai/`)에 둡니다. 배치는 이렇습니다:

```mermaid
flowchart TB
    proj["여러분의 프로젝트 체크아웃"] --> pm["<project>/.moai/<br/>project.yaml, specs/, 프로젝트별 저장소"]
    proj --> legacy["<project>/.moai-cli/<br/>이전 세대의 폴더.<br/>존재하는 곳에서는 읽고,<br/>만들거나 지우지는 않음"]
    home["여러분의 홈 폴더"] --> hm["~/.moai/<br/>vault, projects/, reports/, versions"]
```

프로젝트의 `.moai/` 안에는:

- `project.yaml` — 프로젝트 프로파일([프로젝트 설정](/ko/workflow/project-setup/) 참고).
- `specs/<SPEC-ID>/spec.md` — SPEC들([SPEC과 TDD](/ko/workflow/spec-and-tdd/) 참고).
- 프로젝트별 저장소 — 프로젝트가 일하면서 쌓아 두는 기록들. 리시트, 포지로 보낼 영속 메시지의 아웃박스, 클레임 저널([Go 세대에서 옮기기](/ko/start/migrate-from-go/) 참고. `layout-plan`과 `layout-apply`가 이들을 홈 레이아웃으로 옮길 수 있습니다).
- `backups/` — `go-residue-apply`가 고른 잔여물을 옮겨 두는 곳.

`~/.moai/` 안에는:

- `projects/<project>/ledger.db` — 카드 레저 데이터베이스(`moai card`가 읽고 쓰는 것. `moai ledger-status`가 정확한 경로를 출력합니다).
- `reports/<project>/` — 보고서로, 항상 저장소 밖에 둡니다. 프로젝트 안에 쌓인 보고서는 `reports-move-plan`과 `reports-move-apply`로 이곳으로 옮겨집니다([정리](/ko/help/cleanup/) 참고).
- `vault/` — 암호화된 프로바이더 키 저장소([키와 모델](/ko/setup/keys-and-models/) 참고).
- `versions/<version>/bin/moai`와 `path/` — 릴리스 설치는 모든 버전을 나란히 두고 `path/`에서 `moai` 명령어를 링크합니다([설치](/ko/start/install/) 참고).
- `archive/` — home-archive가 옮겨 두고 `tidy-apply`가 보관하는 것을 포장하는 곳. `cleanup-revert`와 `tidy-restore`가 여기서 되읽습니다.
- `holding/<UTC date>/` — `hygiene-apply`가 레인 작업의 잔여물을 지우는 대신 옮겨 두는 곳([정리](/ko/help/cleanup/) 참고).
- `hook-config.toml` — 기본이 꺼져 있는 규칙을 켜야 할 때 거부가 이름 대는 훅 설정 파일([Claude Code와 git 설정](/ko/setup/host-settings/) 참고).

이들 옆에 오래된 폴더 하나가 남아 있을 수 있습니다. 이전 RC 세대에서 시작한 프로젝트는 자기 `.moai-cli/` 폴더를 유지하고, 일반 명령어는 존재하는 곳에서 읽습니다 — `check-tree`는 그 추적 내용에 경고하고 `reports-move-plan`은 그 추적되지 않는 보고서를 옮기지만, 만들지도 지우지도 않습니다.

## 생성 파일

MoAI가 프로젝트에 생성하는 파일은 각각 **plan → apply** 쌍에서 옵니다. plan이 미리보기를 출력하고 아무것도 쓰지 않고, apply는 정확히 미리 본 집합을 미리보기의 다이제스트와 함께만 쓰며, 쌍에 세 번째 명령어가 있으면 revert가 하나의 apply를 되돌립니다. 생성되는 조각들:

- 프로젝트 `CLAUDE.md` 끝의 관리 절 — `moai agents-plan`이 미리 보고 `moai agents-apply`가 쓰며, 프로파일에서 다시 만들어집니다([프로젝트 설정](/ko/workflow/project-setup/)).
- 프로젝트의 생성 에이전트와 스킬 파일 — `moai generation-plan`이 미리 보고 `moai generation-apply`가 씁니다. 이 apply 단계들이 소유한 파일의 기록이 **생성 매니페스트**(MoAI의 apply 단계가 소유한 파일과 마지막으로 적용한 빌드를 기록하는 프로젝트의 기록)이고, 프로젝트 갱신이 그것을 읽고 정돈합니다.
- 프로젝트의 `.claude/settings.json` 안의 훅 집합 — `moai hooks-plan`이 미리 보고 `moai hooks-apply`가 쓰며, `moai hooks-revert`가 적용된 집합 하나를 되돌립니다([Claude Code와 git 설정](/ko/setup/host-settings/)).

## 스킬 패키지

**스킬 패키지**는 `moai` 스킬입니다. 이 저장소의 `skills/moai/` 폴더 — `SKILL.md`와 그 references, templates, scripts — 이며, `moai update`가 발견한 호스트들에 복사합니다. 정책상 세 사본이 존재하고 동일하게 유지됩니다. 저장소의 원본, 호스트 스킬 폴더 아래의 사용자 사본(Claude Code라면 `~/.claude/skills/moai/`), 그리고 프로젝트가 옵트인하면 프로젝트 로컬 사본입니다.

그 주변의 명령어들:

- `moai package-inspect <PACKAGE>`는 스킬 패키지의 다이제스트를 들여다봅니다. 패키지가 무엇을 담는지 바이트 단위로 말해 주는 파일별 해시입니다.
- `moai package-resolve <PROJECT>`는 프로젝트가 어느 스킬 패키지를 쓰는지 찾아냅니다. 프로파일은 저장소 패키지를 고정하거나 사용자 패키지로 떨어질 수 있고, 답이 어느 것이 적용되는지 말해 줍니다.
- `moai project-skill-plan <PROJECT>`는 moai 스킬의 프로젝트 사본을 미리 봅니다(표준 입력의 타입이 정해진 요청이고, 아무것도 쓰지 않습니다). `moai project-skill-apply`는 스테이지된 스킬을 프로젝트의 호스트 폴더에 복사합니다 — 요청에 `opt_in`이 있을 때만이고, `--plan-digest`와 `--permission-reference`와 함께면 이 프로젝트와 패키지를 위해 출력된 plan만입니다. `moai project-skill-revert`는 롤백 리시트에서 적용된 사본 하나를 되돌립니다.
- `moai skill-manifest check`는 `skills/moai/references/source-manifest.json` — **소스 매니페스트**, `skills/moai/` 아래 모든 파일을 그 sha256과 손으로 쓴 origin과 짝지어 둔 표 — 가 패키지 파일들과 아직 일치하는지 답합니다. `moai skill-manifest write`는 모든 해시를 다시 계산하고, `origin` 항목과 키 순서를 유지하며, 사라진 파일의 항목만 뺍니다. 사람의 `origin`은 명령어가 고르지 않습니다. 머지 양쪽 사이에서 origin이 다르거나, 항목이 없는 파일이 있거나, 키가 중복되면 그것을 이름 대는 오류이고 아무것도 쓰지 않습니다.
- `moai manifest-merge-driver`는 그 매니페스트의 git 머지 드라이버입니다. 머지 중에 git이 실행하지, 사람이 실행하지 않습니다. 매니페스트의 양쪽을 3방향으로 합치고, 양쪽이 모두 바꾼 파일의 해시는 git 자신의 그 파일 머지에서 가져오며, 결정할 수 없을 때만 git의 텍스트 머지로 넘기고 0이 아닌 값으로 끝납니다. 저장소의 `docs/agents-md-maintenance.md`가 실은 머지 드라이버 줄로 클론마다 한 번 등록됩니다.

## 다음으로 볼 곳

[프로젝트 설정](/ko/workflow/project-setup/)은 상태 폴더들이 담는 프로파일이고, [업데이트와 복구](/ko/setup/update/)는 호스트 사본을 최신으로 유지하며, [문서](/ko/workflow/docs/)는 이 사이트의 번역을 맞춰 두고, [명령어](/ko/reference/commands/)는 이 페이지가 이름 댄 모든 명령어를 나열합니다.
