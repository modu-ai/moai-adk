---
title: v3.x에서 v4.x로 마이그레이션
description: 프로젝트와 홈 상태를 MoAI v3.x(Go 세대)에서 v4.x(Rust 세대)로 옮깁니다.
sidebar:
  order: 3
source_blob: "080c8e001e2b50c62d88a5003dcd77fec94295f7"
---

MoAI에는 두 세대가 있습니다. **Go 세대**(Go로 작성한 v3.x, 공개된 최신 릴리스는 `v3.1.2`)와 **Rust 세대**(Rust로 작성한 v4.x, 첫 v4 릴리스 전까지는 소스에서 빌드하며, [설치](/ko/start/install/) 참고)는 둘 다 `moai`라는 이름의 명령어를 설치합니다. `moai --version`으로 둘을 구별할 수 있습니다. v4.x 세대의 버전 줄은 `(rust)`로 끝납니다. 두 세대는 서로를 갱신하지 않으므로, 한 세대에서 다른 세대로 옮기는 머신은 이 페이지의 무버 명령어로 상태를 옮깁니다.

## v3가 있는 머신에 v4 설치하기

PATH의 `moai` 명령이 아직 v3라면, v4를 새로 설치할 때 v3가 v4를 가리지 않도록 처리합니다. 설치 스크립트(`install.sh`, Windows는 `install.ps1`)가 v4를 설치하고 링크한 다음 셸이 가장 먼저 찾는 `moai`를 확인합니다. 그것이 v3이면 질문을 **한 번만** 하고, 그 예 한 번으로 하게 될 일을 모두 보여 줍니다. v3 파일(링크이면 그 뒤의 실제 파일도), 그 파일로 아직 돌고 있는 v3 프로세스의 pid, Go 세대 `~/.moai`를 옮길 백업 폴더입니다. 예라고 답하면(터미널에서 `y` 또는 `yes`, 또는 `--yes` 옵션) 다음 순서로 진행합니다.

1. **v3를 종료합니다.** 각 v3 프로세스에 종료 신호(SIGTERM)를 한 번 보내고 최대 10초 기다리며, SIGKILL은 보내지 않습니다. 그 뒤에도 남은 프로세스는 이름만 알려 줍니다. 다른 `moai` 프로그램(v4, 다른 폴더의 v3, 이름만 같은 도구)과 설치 스크립트 자신은 건드리지 않습니다.
2. **`~/.moai`를 백업합니다.** 홈의 Go 세대 상태가 `moai update --confirm-home <token>`과 같은 단계를 거쳐 백업 폴더로 옮겨집니다. 지우는 것은 없습니다.
3. **스킬과 에이전트를 설치합니다.** `moai update`와 같은 단계입니다.
4. **v3 파일 이름을 바꿉니다.** 그 파일이 있는 폴더 안에서 `moai.v3-backup-<UTC>`로 바꿉니다(Windows는 `moai.v3-backup-<UTC>.exe`). 링크이면 링크만 옮기고 가리키던 파일은 그대로 둡니다. 설치 스크립트는 이름 바꾸기를 되돌리는 한 줄 명령을 출력합니다.

아니요라고 답했거나, 물어볼 터미널도 `--yes`도 없거나, v3 파일의 폴더에 쓸 수 없으면 아무것도 바꾸지 않고 직접 실행할 수 있도록 정확한 명령만 출력합니다. `sudo`는 쓰지 않으며 이미 있는 백업 이름을 덮어쓰지도 않습니다. Windows에는 SIGTERM에 해당하는 신호가 없어서 `install.ps1`은 프로세스를 종료하지 않고 pid와 `Stop-Process` 명령만 보여 주며, 예라고 답하면 파일 이름은 바꿉니다. Windows 스크립트는 아직 Windows에서 실행해 보지 않았습니다(`not_verified`).

끝나면 설치 스크립트가 v4 `moai`가 이제 PATH에서 가장 먼저 잡히는지 알려 주고, 아니라면 그렇게 되도록 더할 줄을 정확히 출력합니다. 프로젝트 폴더는 설치 스크립트가 알지 못하므로 건드리지 않습니다. 프로젝트마다 `moai update`를 실행해 v3 `.moai/`를 옮기세요(계획 단계가 먼저 나오고 아무것도 쓰지 않습니다).

v3 안에서 업데이트하는 경우에는, v4를 받아 오는 v3 `moai update`가 끝나면 v4 바이너리와 패키지가 `~/.moai/versions/<버전>/`에 생깁니다. v4는 거기서 스스로 준비하고, 처음 쓰던 경로는 그 설치로 이어지는 링크가 됩니다. v3가 만든 백업(`moai.backup.<unix>`)은 지우지 않으며, 출력이 그 경로와 v3로 되돌리는 명령을 알려 줍니다. 그렇게 할 수 없는 곳(경로가 링크이거나, 쓸 수 없거나, 디스크 오류)에서는 아무것도 바꾸지 않고 설치 명령 `curl -fsSL https://adk.mo.ai.kr/install.sh | sh`를 보여 줍니다.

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
