---
title: 정리
description: 공간을 확보하고 남은 파일을 보관합니다. 모든 단계가 먼저 미리 보고, 미리보기에서만 적용하며, 가능한 곳에서는 바이트를 남깁니다.
sidebar:
  order: 2
source_blob: "83c74c7b06c6470f0e9b75c88a1b8a874a45d679"
---

정리 명령어는 하나의 규칙을 따릅니다. **plan을 먼저 실행하고, plan이 이름을 대는 모든 경로를 읽은 다음에 apply합니다.** plan은 아무것도 쓰지 않습니다. apply는 미리 본 집합에만 적용하고, 넘긴 다이제스트나 토큰이 더 이상 일치하지 않으면 거부합니다. 대부분의 apply는 파일을 지우지 않고 보관 폴더나 holding 폴더로 옮기며, 되돌리는 명령어가 있는 계열은 그 명령어로 바이트를 원래대로 되돌립니다.

```mermaid
flowchart TD
    plan["Plan<br/>모든 항목을 미리 보고,<br/>아무것도 쓰지 않음"] --> read["여러분이 미리보기를<br/>항목별로 읽음"]
    read --> apply["Apply<br/>미리 본 집합에만 행동,<br/>다이제스트나 토큰에 묶임"]
    apply --> revert["되돌리기<br/>있는 가족에서는<br/>바이트를 되돌림"]
```

## HOME 잔여물

`moai cleanup-plan <HOME> <STAGE>`는 HOME에 남은 MoAI 파일의 보관을 미리 보여 줍니다. 대상은 스테이징된 패키지가 더 이상 담지 않는 호스트 `moai` 스킬 폴더의 파일, Go 시대의 `moai-*` 스킬과 에이전트, 그리고 Go의 `~/.moai` 잔여물입니다. 호스트 receipt나 Go 사용자 자산 매니페스트로 바뀌지 않았음이 증명된 항목만 `archive`이고, 나머지는 이유와 함께 `keep`입니다. 비밀은 읽지 않고 링크는 따라가지 않습니다. `<STAGE>` 인자는 스테이징된 패키지입니다. `SKILL.md`를 담은 패키지 폴더이며 `update-plan`이 읽는 것과 같은 폴더입니다([업데이트와 복구](/ko/setup/update/) 참고).

`moai cleanup-apply`는 그 plan을 다시 계산합니다. `confirm_token`이 넘긴 값과 같을 때만 모든 `archive` 항목을 새 폴더 `<state>/cleanup/<UTC>`로 옮기고, 그 옆에 `manifest.tsv`와 `receipt.json`도 만듭니다. 항목이 다른 파일 시스템에 있으면 아무것도 옮기기 전에 거부하고, 아무것도 지우지 않습니다.

하나의 정리를 되돌리는 명령어는 둘입니다. `moai cleanup-revert-plan --stamp <STAMP> <HOME>`은 보관 폴더 이름이 가리키는 정리의 receipt를 읽고 각 항목을 `restore`(보관됨, 바뀌지 않음, 원래 자리가 비어 있음), `done`(이미 돌아옴), `conflict`(원래 경로에 무언가가 있음), `missing`(보관된 사본이 사라졌거나 바뀜)으로 나열합니다. 그다음 `moai cleanup-revert --stamp <STAMP> <HOME>`이 모든 보관 항목을 되돌려 놓습니다. `conflict`나 `missing` 항목이 하나라도 있으면 아무것도 옮기기 전에 전체 되돌리기를 거부합니다. 이미 돌아온 항목은 건너뛰므로 다시 실행해도 안전합니다.

## 홈 폴더, 항목별로

**tidy** 계열은 `~/.moai/`(HOME 상태 폴더) 안을 항목별로 봅니다.

- `moai tidy-inventory <HOME>`은 모든 최상위 항목을 클래스(`owned_live`, `owned_stale`, `retired_tool`, `other_product`, `unknown`, `protected`), 크기, 가장 최근 변경, 이유와 함께 나열합니다. 자라는 폴더 종류(보고서, 로그, 증거, 워크트리, 빌드, receipt)마다 한 행이 추가되고, 개수와 크기, 넘은 임계치가 함께 나옵니다. 키, 자격 증명, 링크, 특수 파일은 자기 디렉터리 데이터로만 나열하고 열거나 따라가지 않습니다.
- `moai tidy-plan <HOME>`은 정리를 미리 보여 줍니다. 후보마다 행동(`archive`, `delete`, `keep`)과 후보가 된 규칙, 유지되는 이유가 붙습니다. git 증거가 필요한 것은 `proof_pending`으로 유지됩니다. 다른 제품의 항목, 모르는 항목, 보호된 항목은 제안하지 않습니다. `delete`로 제안하는 것은 은퇴한 도구의 빈 폴더뿐입니다. 답에는 후보 목록의 `digest`가 붙습니다.
- `moai tidy-apply <HOME> --confirm <DIGEST> --pick <PATH> …`는 고른 항목에만, 그리고 plan의 다이제스트가 아직 `--confirm`과 같을 때만 적용합니다. `archive` 항목은 `list.json`과 함께 압축된 아카이브로 `~/.moai/archive/<UTC>`에 묶입니다. 아카이브를 다시 읽어 목록 및 원본과 비교한 뒤에야 파일을 하나씩 지웁니다. 폴더는 비어 있을 때만 지우고 재귀로 지우지는 않습니다. 비밀 정보처럼 보이는 이름, 링크, 특수하거나 읽을 수 없는 부분이 있는 항목은 통째로 건너뛰고, Go 세션이 살아 있을 수 있는 동안에는 은퇴한 도구의 항목도 건너뜁니다. `~/.moai/` 밖은 아무것도 바뀌지 않습니다.
- `moai tidy-restore <HOME> --archive <NAME> --pick <PATH> …`는 tidy 아카이브의 파일을 되돌려 놓습니다. 항목마다 파일을 쓰기 전에 `list.json`과 통째로 검사하고, 모든 파일은 아무것도 없는 자리에만 목록에 적힌 모드와 시각으로 만듭니다. 이미 있는 것을 덮어쓰거나 지우지 않고, 아카이브는 그대로 둡니다.

## 저장소 밖의 보고서

보고서는 저장소 밖의 `~/.moai/reports/<project>/` 아래에 둡니다([파일과 폴더](/ko/reference/files/) 참고). 프로젝트 안에 보고서를 모아 둔 경우 두 단계로 밖으로 옮깁니다. `moai reports-move-plan <PROJECT>`는 프로젝트의 `.moai/reports` 폴더 아래(이전 상태 폴더가 있으면 그 보고서 폴더 아래 포함)에서 git이 추적하지 않는 파일을 같은 상대 경로로 `~/.moai/reports/<project>`에 옮기는 내용을 미리 보여 줍니다. git이 추적하는 파일은 제자리에 남고 개수만 셉니다. 이미 있는 목적지 이름은 유지하고 건너뛴 것으로 셉니다. 프로젝트가 git 저장소가 아니면 plan은 `blocked`이고 아무 이동도 계획하지 않습니다. `moai reports-move-apply`는 여러분이 확인한 뒤 plan이 나열한 것을 옮깁니다. plan을 먼저 다시 만들기 때문에, 미리보기 뒤에 추가되거나 옮겨지거나 추적된 파일이 있으면 plan이 낡은 것이 되므로 아무것도 옮기지 않습니다. 만드는 폴더는 소유자 전용이고, 옮긴 파일은 그룹과 기타 권한 비트를 잃습니다. 다시 실행해도 옮기는 것은 없습니다.

## 비울 수 있는 공간

`moai optimize-plan <PROJECT> --integration-ref <REF>`는 읽기 전용의 첫 단계입니다. 비울 수 있는 공간을 미리 보여 줍니다. 대상은 머지된 뒤의 링크 워크트리(스쿼시 머지 포함), `--build-root`로 지정한 루트 아래의 cargo 빌드 폴더, 그리고 보고서입니다. 행마다 크기, 마지막 변경, 보존 기간, 유지되는 이유, 되살리는 방법이 붙습니다. 워크트리는 정확히 그 head에 대한 독립 리뷰 PASS가 있을 때만 `remove` 후보입니다. 살아 있는 claim, HOLD, plan이 관찰할 수 없는 부분이 있으면 유지됩니다. 이 명령어는 아무것도 지우지 않습니다. 제거 자체는 여러분이 확인한 뒤 `moai worktree-gc-apply`로 합니다([워크트리](/ko/setup/worktrees/) 참고).

**hygiene** 쌍은 레인 작업의 잔여물을 지우는 대신 holding 폴더로 옮깁니다. `moai hygiene-plan <PROJECT> --integration-ref <REF>`는 `~/.moai/holding/<UTC date>/`로 옮겨질 수 있는 것을 나열합니다. `worktree-gc-plan`이 제거할 링크 워크트리(머지됨, 깨끗함, 쓰이지 않음, 유휴 상태)와 임시 폴더 바로 아래에 있는 cargo 빌드 출력(최상위 `CACHEDIR.TAG`가 있고, 2일 동안 손대지 않았으며, 그 안에서 일하거나 그것을 이름으로 부르는 프로세스가 없는 것)입니다. 항목마다 이유와 함께 `hold` 또는 `keep`이 붙고, 읽을 수 없는 사실이 있으면 항목은 유지됩니다. 답에는 `plan_digest`가 붙습니다. `moai hygiene-apply`는 plan을 다시 계산하고 다이제스트가 맞지 않으면 거부합니다. 옮기기 직전에 각 `hold` 항목의 사용 여부(작업 중인 폴더, 명령줄, 열린 파일)를 다시 검사하고, 항목의 manifest 줄을 쓴 다음, 같은 파일 시스템에서 rename 한 번으로 옮깁니다. 복사하지 않습니다. 사용 중이거나 rename할 수 없는 항목은 건너뛰고 보고합니다. 옮겨진 워크트리는 git의 목록에서 정리됩니다.

## 다음으로 볼 곳

[파일과 폴더](/ko/reference/files/)는 이 명령어들이 정돈하는 배치를, [업데이트와 복구](/ko/setup/update/)는 중간에 멈춘 업데이트의 복구와 수리 쌍을, [v3.x에서 v4.x로 마이그레이션](/ko/start/migrate-from-go/)은 Go 세대 프로젝트를 옮기는 방법을 설명합니다.
