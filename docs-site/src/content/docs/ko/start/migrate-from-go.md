---
title: v3.x에서 v4.x로 마이그레이션
description: 프로젝트와 홈 상태를 MoAI v3.x(Go 세대)에서 v4.x(Rust 세대)로 옮깁니다.
sidebar:
  order: 3
source_blob: "4ca4fc0a35e29fb4a786eda23bf7f466a1eac8c6"
---

MoAI에는 두 세대가 있습니다. **Go 세대**(Go로 작성한 v3.x, 공개된 최신 릴리스는 `v3.1.2`)와 **Rust 세대**(Rust로 작성한 v4.x, 첫 v4 릴리스 전까지는 소스에서 빌드하며, [설치](/ko/start/install/) 참고)는 둘 다 `moai`라는 이름의 명령어를 설치합니다. `moai --version`으로 둘을 구별할 수 있습니다. v4.x 세대의 버전 줄은 `(rust)`로 끝납니다. 두 세대는 서로를 갱신하지 않으므로, 한 세대에서 다른 세대로 옮기는 머신은 이 페이지의 무버 명령어로 상태를 옮깁니다.

## 상태 폴더 규칙

일반 Rust 세대 명령어는 프로젝트 상태를 프로젝트의 `.moai/` 폴더에, 사용자 상태를 홈의 `.moai/` 폴더(`~/.moai/`)에 둡니다. `.moai/` 안에서 무언가를 바꾸기 전에 **마커**(어느 세대가 그 폴더를 소유하는지 기록해 둔 폴더 안의 작은 파일)를 읽고, Rust라고 적혀 있을 때만 씁니다. Go 세대 파일이 들어 있는 폴더, 중단된 이동이 반쯤 하다 만 채로 남긴 폴더, 사용할 수 없는 폴더에 쓰려는 일반 명령어는 거부하고 아무것도 쓰지 않으므로, 아직 Go 상태가 있는 머신에서 Rust 세대 명령어를 실행해도 아무것도 바뀌지 않습니다. **무버**(아래의 마이그레이션 명령어로, Go 세대 상태를 의도적으로 변환합니다)는 그 경계를 넘어 쓰며, 검사를 모두 통과한 뒤에만 씁니다.

## plan, apply, revert: 모든 무버가 따르는 패턴

```mermaid
flowchart TD
    plan["Plan<br/>미리보기와 다이제스트를 출력하고<br/>아무것도 쓰지 않음"] --> read["미리보기를<br/>경로별로 읽음"]
    read --> apply["Apply<br/>다이제스트를 받아<br/>바이트를 옮김"]
    apply --> receipt["Receipt(이동 기록)<br/>무엇이 옮겨졌는지 기록"]
    receipt --> revert["Revert<br/>이동 기록을 보고<br/>모든 바이트를 되돌림"]
```

모든 무버는 **plan → apply** 쌍입니다. plan 단계는 미리보기(읽거나 옮기거나 다시 쓰는 모든 파일과 각각이 어디로 가는지)와 **다이제스트**(그 미리보기에 대한 체크섬)를 출력합니다. apply 단계는 plan의 다이제스트 없이는 실행을 거부하므로, 적용되는 것은 언제나 미리 본 것과 정확히 같습니다. apply는 **이동 기록**(receipt, 실제로 무엇이 옮겨졌는지의 기록으로 백업 옆에 둡니다)을 쓰고, revert 단계(대부분의 무버가 가지고 있으며, 이동이 있는 경우 자체 plan이 먼저 옵니다)는 그 기록을 읽어 모든 바이트를 되돌립니다. 무버는 아무것도 지우지 않습니다. 옮겨진 원본은 백업 폴더로 가서 그 자리에 남습니다.

## 무버, 그룹별

### 프로젝트 상태

- `moai go-state-plan`, `moai go-state-apply`: 프로젝트의 Go 세대 `.moai/` 폴더를 옆의 백업(`.moai-backup`, 이름이 이미 있으면 `.moai-backup-<UTC>`)으로 미리 보고, 그다음 옮깁니다. `moai go-state-revert-plan`과 `moai go-state-revert`는 폴더 이동을 미리 보고 되돌립니다.
- `moai go-residue-apply`, `moai go-residue-revert`: 고른 Go 세대 잔여물(`go-state-plan` 미리보기가 찾은, 두 세대가 모두 쓸 수 있는 파일)을 `.moai/backups/` 아래 백업으로 옮기고 다시 되돌립니다. 고른 집합 밖의 것은 옮기지 않습니다.
- `moai go-hooks-plan`, `moai go-hooks-apply`, `moai go-hooks-revert`: Go 세대 프로젝트 **훅**(이전 설정이 호스트 설정에 써 둔 작은 스크립트로, 호스트가 정해진 시점에 실행합니다)을 이 세대의 훅 집합으로 교체하고, 그 교체를 되돌립니다.
- `moai go-settings-plan`, `moai go-settings-apply`, `moai go-settings-revert`: Go 세대 설정 키(Go 세대가 쓴, Rust 세대가 읽지 않는 설정 항목)를 프로젝트 설정에서 정리하고, 그 정리를 되돌립니다.

### 홈 상태

- `moai home-state-plan`, `moai home-state-apply`, `moai home-state-revert`: 홈의 Go 세대 `~/.moai/` 폴더 이동을 미리 보고, 옮기고, 되돌립니다.
- `moai home-retire-plan`, `moai home-retire-apply`, `moai home-retire-revert`: `~/.moai`의 Go 항목을 은퇴시키고(Go 세대가 남긴 것을 따로 치워 둡니다), 은퇴를 되돌립니다.
- `moai home-archive-plan`, `moai home-archive-apply`, `moai home-archive-revert`: 홈의 이전 상태 폴더를 `~/.moai/archive` 아래에 보관하고, 보관을 되돌립니다.
- `moai layout-plan`, `moai layout-apply`: 프로젝트별 저장소(프로젝트가 쌓는 기록: receipt, 아웃박스, 클레임 저널)를 홈 레이아웃으로 옮깁니다. 복사하고, 복사본을 검증한 다음 전환합니다. 원본은 지우지 않으므로, 이 옵트인을 실행하기 전까지 기본은 프로젝트 쪽입니다.

### 데이터

- `moai migrate-plan`, `moai migrate-apply`: **테스트 HOME**(리허설 픽스처로 표시된, 직접 지정한 임시 홈 디렉터리)에서 Go MoAI 데이터를 마이그레이션합니다. 이 명령어는 실제 홈을 거부하므로 마이그레이션 리허설이 실제 데이터를 건드릴 수 없고, 실제 홈에 대한 실행은 별도로 확인하는 단계입니다.
- `moai migrate-recovery-plan`, `moai migrate-recover`: 마이그레이션 apply 한 번이 만든 임포트를 미리 보고 제거합니다.
- `moai skills-legacy`: 머신에서 발견한 레거시 `moai-*` 스킬 폴더를 나열합니다. 오래된 스킬 사본을 직접 정리할 수 있게 해 줍니다.

### 지침 파일

**지침 파일**은 호스트가 세션 시작 때 불러오는 파일입니다. `CLAUDE.md`, `AGENTS.md`와 그 로컬 짝이 여기에 속합니다.

- `moai agents-merge-plan`, `moai agents-merge-apply`, `moai agents-merge-revert`: `AGENTS.local.md`를 `CLAUDE.local.md`로 머지하고, 그 머지를 되돌립니다.
- `moai claude-md-plan`, `moai claude-md-apply`, `moai claude-md-revert`: 오래된 지침 파일과 그 안의 프로젝트 줄을 미리 보고, 새 파일로 교체하고, 교체를 되돌립니다.

## 안전 수칙

- plan을 먼저 실행하고, 이름이 나오는 모든 경로를 읽은 다음 apply합니다. apply는 plan의 다이제스트에 묶여 있으므로, 대충 읽은 미리보기라도 적용되는 것은 그 미리보기입니다.
- 무버는 상태가 Go 세대 폴더일 때, 이전 이동이 중단된 채 남아 있을 때, 폴더에 쓸 수 없을 때 쓰기를 거부합니다. 손대려는 경로가 링크일 때도 거부하고, 첫 번째 쓰기 실패에서 멈추며 그 뒤로 계속 진행하지 않습니다.
- 모든 바이트를 보관합니다. 이동은 백업으로 가고, apply는 이동 기록을 남기고, revert는 그 기록에서 복원하며, 무버 자체는 아무것도 지우지 않습니다.
- 데이터 마이그레이션은 실제 홈을 무조건 거부합니다. 직접 지정한 테스트 HOME에서 리허설합니다.
