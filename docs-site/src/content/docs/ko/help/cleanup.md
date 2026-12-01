---
title: 정리
description: 공간을 확보하고 남은 파일을 보관합니다 — 모든 단계가 먼저 미리 보고, 미리보기에서 적용하고, 바이트를 남겨 되돌릴 수 있습니다.
sidebar:
  order: 2
source_blob: "3ab38b44c77a85c78a7ff6f22acfdb4ba2aae613"
---

MoAI는 바이트를 남깁니다. 이동은 백업으로 가고, apply는 리시트를 쓰고, revert는 그 리시트를 다시 읽습니다. 그래서 이 페이지의 정리는 삭제가 아닙니다. 모든 가족이 하나의 경험칙을 따릅니다. **언제나 plan을 먼저 실행하고, 이름을 대는 모든 경로를 읽은 다음에 apply한다** — 그리고 보관함은 모든 바이트를 남기므로 revert가 되돌려 놓을 수 있습니다.

```mermaid
flowchart LR
    plan["Plan<br/>모든 항목을 미리 보고,<br/>아무것도 쓰지 않음"] --> read["여러분이 미리보기를<br/>항목별로 읽음"]
    read --> apply["Apply<br/>미리 본 집합에만 행동,<br/>다이제스트나 토큰에 묶임"]
    apply --> revert["Revert<br/>리시트나 보관함에서<br/>바이트를 되돌림"]
```

## HOME 잔여물

`moai cleanup-plan <HOME> <STAGE>`는 HOME의 남은 MoAI 파일 보관을 미리 봅니다. 스테이지된 패키지가 더 이상 실지 않는 호스트 `moai` 스킬 폴더의 파일, Go 시대의 `moai-*` 스킬과 에이전트, 그리고 Go의 `~/.moai` 잔여물입니다. 항목은 바뀌지 않았음이 증명될 때만 `archive`입니다 — 호스트 리시트나 Go 사용자 자산 매니페스트로 증명합니다. 아니면 이유와 함께 `keep`입니다. 비밀은 절대 읽지 않고 링크는 절대 따라가지 않으며, 미리보기는 아무것도 쓰지 않습니다. `<STAGE>` 인자는 **스테이지된 패키지**(`SKILL.md`를 실은, `update-plan`이 읽는 것과 같은 폴더입니다. [업데이트와 복구](/ko/setup/update/) 참고)입니다.

`moai cleanup-apply`는 그 plan을 다시 계산하고, 그 `confirm_token`이 여러분이 넘긴 것과 일치할 때만 모든 archive 항목을 상태 폴더 아래의 새 폴더로 옮깁니다. `<state>/cleanup/<UTC>` — 옆에 `manifest.tsv`와 `receipt.json`이 함께 갑니다. 항목이 다른 파일 시스템 위에 앉아 있으면 무엇도 옮기기 전에 거부하고, 지우는 일은 없습니다.

하나의 정리를 되돌리는 명령어가 둘 있습니다. `moai cleanup-revert-plan --stamp <STAMP> <HOME>`은 보관 폴더 이름이 가리키는 정리의 리시트를 읽고 각 항목을 `restore`(보관됨, 바뀌지 않음, 원본 자리가 비어 있음), `done`(이미 돌아옴), `conflict`(원본 경로에 무언가가 있음), `missing`(보관된 사본이 사라졌거나 바뀜)으로 나열합니다. `moai cleanup-revert --stamp <STAMP> <HOME>`이 그다음 모든 보관 항목을 되돌려 놓습니다. `conflict`나 `missing` 항목이 하나라도 있으면 무엇도 옮기기 전에 전체 revert를 거부하고, 이미 돌아온 항목은 건너뛰므로 다시 실행해도 안전합니다.

## 홈 폴더, 항목별로

**tidy** 가족은 `~/.moai/`(HOME 상태 폴더) 안을 항목별로 봅니다:

- `moai tidy-inventory <HOME>`는 모든 최상위 항목을 그 클래스 — `owned_live`, `owned_stale`, `retired_tool`, `other_product`, `unknown`, `protected` — 와 함께 나열합니다. 크기와 가장 최근 변경, 이유가 붙고, 자라는 폴더 종류(보고서, 로그, 증거, 워크트리, 빌드, 리시트)마다 한 행이 개수와 크기, 통과한 임계치와 함께 붙습니다. 키나 자격 증명, 링크는 자기 디렉터리 데이터로만 나열되고 절대 열지 않습니다.
- `moai tidy-plan <HOME>`은 정리를 미리 봅니다. 후보마다 행동(`archive`, `delete`, `keep`)과 그것을 후보로 만든 규칙, 유지되는 이유가 붙습니다. git 증거가 필요한 것은 `proof_pending`으로 유지되고, 다른 제품의 항목과 모르는 항목, 보호된 항목은 절대 제안되지 않습니다. 이것이 `delete`로 제안하는 유일한 것은 은퇴한 도구의 빈 폴더입니다. 답에는 후보 목록의 `digest`가 붙습니다.
- `moai tidy-apply <HOME> --confirm <DIGEST> --pick <PATH> …`는 고른 항목에만, 그리고 plan의 다이제스트가 아직 일치할 때만 행동합니다. archive 항목은 `~/.moai/archive/<UTC>`로 압축되어 포장되고 `list.json`과 함께 가며, 되읽어지고, 어떤 파일도 지워지기 전에 목록과 원본과 비교됩니다 — 폴더는 빈 폴더만, 재귀는 절대 아닙니다. 비밀 모양의 이름, 링크, 특수하거나 읽을 수 없는 부분을 가진 항목은 통째로 건너뛰고, Go 세션이 살아 있을 수 있는 동안에는 은퇴 도구 항목도 건너뜁니다. `~/.moai/` 밖은 아무것도 바뀌지 않습니다.
- `moai tidy-restore <HOME> --archive <NAME> --pick <PATH> …`는 tidy 보관함의 파일을 되돌려 놓습니다. 항목마다 그 파일 중 하나라도 쓰이기 전에 `list.json`과 통째로 검사되고, 모든 파일은 아무것도 존재하지 않는 곳에만, 목록된 모드와 시각으로 만들어집니다. 존재하는 것을 덮어쓰거나 지우지 않고 보관함을 유지합니다.

## 저장소 밖의 보고서

보고서는 `~/.moai/reports/<project>/` 아래, 저장소 밖에 살아야 합니다([파일과 폴더](/ko/reference/files/) 참고). 자기 안에 보고서를 쌓아 둔 프로젝트는 두 단계로 그것을 밖으로 옮깁니다. `moai reports-move-plan <PROJECT>`가 git이 추적하지 않는 파일을 프로젝트의 `.moai-cli/reports`와 `.moai/reports` 폴더 아래에서 홈 폴더로, 같은 상대 경로로 옮기는 것을 미리 봅니다. git이 추적하는 파일은 제자리에 남고 세어지기만 하며, 이미 존재하는 목적지 이름은 유지되고 건너뛴 것으로 셉니다. `moai reports-move-apply`는 여러분이 확인한 뒤 plan이 나열한 것을 옮깁니다. plan이 먼저 다시 만들어지므로, 미리보기 뒤에 더해지거나 옮겨지거나 추적된 파일은 plan을 낡게 만들고 아무것도 옮기지 않습니다. 만드는 폴더는 소유자 전용이고, 다시 실행해도 옮기는 것은 없습니다.

## 비울 수 있는 공간

`moai optimize-plan <PROJECT> --integration-ref <REF>`는 읽기 전용 첫 단계입니다. 비울 수 있는 공간을 미리 봅니다. 헤드가 이미 통합 레퍼로 머지된 링크 워크트리들(스쿼시 머지 포함), 이름 댄 루트 아래의 cargo 빌드 폴더, 그리고 보고서 — 각각 크기와 마지막 변경, 보존, 유지되는 이유, 되살리는 방법이 붙습니다. 워크트리는 그 정확한 헤드에 대한 독립 감사 PASS가 있을 때만 `remove` 후보입니다. 살아 있는 클레임, HOLD, plan이 관찰할 수 없는 부분은 그것을 유지시킵니다. 이 명령어는 아무것도 지우지 않습니다. 제거 자체는 여러분이 확인한 뒤 `moai worktree-gc-apply`에 있습니다([워크트리](/ko/setup/worktrees/) 참고).

**hygiene** 쌍은 레인 작업의 잔여물을 지우는 대신 임시 보관 폴더로 옮깁니다. `moai hygiene-plan <PROJECT> --integration-ref <REF>`는 `~/.moai/holding/<UTC date>/`로 옮겨질 수 있는 것을 나열합니다. `worktree-gc-plan`이 지우려는 링크 워크트리들(머지됨, 깨끗함, 쓰이지 않음, 한가함)과 임시 폴더 바로 아래에 앉아 있는 cargo 빌드 출력 — 항목마다 이유와 함께 `hold` 또는 `keep`이고, 읽을 수 없는 사실은 항목을 유지시킵니다. `moai hygiene-apply`는 plan을 다시 계산하고 다이제스트가 일치하지 않으면 거부하며, 옮기기 직전에 각 `hold` 항목의 사용을 다시 검사합니다(작업 중인 폴더, 명령줄, 열린 파일)하고, 매니페스트 줄을 쓴 다음, 같은 파일 시스템의 rename 한 번으로 옮깁니다 — 복사는 절대 아닙니다. 사용 중이거나 rename할 수 없는 항목은 건너뛰어지고 보고되며, 옮겨진 워크트리는 git의 목록에서 가지치기됩니다.

## 다음으로 볼 곳

[파일과 폴더](/ko/reference/files/)는 이 명령어들이 정돈하는 배치이고, [업데이트와 복구](/ko/setup/update/)는 반쯤 끝난 갱신의 복구와 수리 쌍이며, [Go 세대에서 옮기기](/ko/start/migrate-from-go/)는 이 정리들이 그 뒤에서 도는 이전 세대의 무버들입니다.
